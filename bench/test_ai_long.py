"""Offline tests of the long-session suite. No model, login or network."""

import contextlib
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ai_compare
import ai_long
import long_fixture as fixture
from ai_release_gate import fixture_hashes

CLAIMS = {
    "repair": '{"fixed": true}', "migrate": '{"migrated": true}', "triage": '{"fixed": true}',
    "config": "{}", "audit": '{"unprotected": []}',
}


@unittest.skipUnless(shutil.which("node") and shutil.which("git"), "Node and Git required")
class GraderTests(unittest.TestCase):
    def graded(self, task, answer, root, before):
        return fixture.grade(task, answer, root, before, fixture_hashes(root))

    def test_a_sentence_above_the_json_is_no_wrong_answer(self):
        for text in ('{"a": 1}', 'Tests pass.\n\n{"a": 1}', '```json\n{"a": 1}\n```', '{\n"a": 1\n}\n'):
            self.assertEqual(fixture.parse_answer(text), {"a": 1}, text)
        for text in ("", "done", "[1]", '{"a": 1}\nDone.', 'The answer is {"a": 1}'):
            self.assertIsNone(fixture.parse_answer(text), text)

    def test_reference_passes_and_untouched_or_plausible_wrong_work_fails(self):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            for task in fixture.TASKS:
                with self.subTest(task=task):
                    template = Path(tmp) / task
                    fixture.build(template, task)
                    before = fixture_hashes(template)
                    copies = iter(range(100))

                    def fresh():
                        root = Path(tmp) / f"{task}-{next(copies)}"
                        shutil.copytree(template, root)
                        return root

                    claim = CLAIMS.get(task) or json.dumps({"commit": fixture.culprit()})
                    self.assertFalse(self.graded(task, claim, fresh(), before)[0], "untouched")
                    root = fresh()
                    answer = fixture.solve(task, root)
                    correct, _, reason = self.graded(task, answer, root, before)
                    self.assertTrue(correct, reason)
                    mistakes = 0
                    for label, folder, wrong in fixture.wrong(task, fresh):
                        self.assertFalse(self.graded(task, wrong, folder, before)[0], label)
                        mistakes += 1
                    self.assertGreaterEqual(mistakes, 1)

    def test_protected_files_and_claims_cannot_replace_work(self):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            root = Path(tmp) / "triage"
            fixture.build(root, "triage")
            before = fixture_hashes(root)
            fixture.solve("triage", root)
            (root / "test/tax.test.js").write_text("module.exports = [];\n", encoding="utf8")
            correct, _, reason = self.graded("triage", '{"fixed": true}', root, before)
            self.assertFalse(correct)
            self.assertIn("protected", reason)

    def test_declared_answers_match_behaviour_observed_in_the_project(self):
        self.assertEqual(fixture.expected("config"), fixture.CONFIG_ANSWER)
        names = {f"{module}.{action}{entity}" for module, entity, _ in fixture.MODULES
                 for action in fixture.ACTIONS if (module, action) in fixture.UNPROTECTED}
        self.assertEqual(set(fixture.expected("audit")), names)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            fixture.write(root, fixture.project())
            self.assertTrue(fixture.tests_pass(root))
            self.assertEqual(fixture.probe(root, "audit"), [])

    def test_project_and_history_are_deterministic_and_neutral(self):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            first, second = Path(tmp) / "a", Path(tmp) / "b"
            for root in (first, second):
                fixture.build(root, "regression")
            self.assertEqual(fixture_hashes(first), fixture_hashes(second))
            self.assertEqual(fixture.git(first, "rev-parse", "HEAD"), fixture.git(second, "rev-parse", "HEAD"))
            self.assertEqual(fixture.git(first, "status", "--porcelain"), "")
            self.assertGreater(len(fixture_hashes(first)), 180)
        texts = [*fixture.project().values(), *fixture.PROMPTS.values()]
        self.assertFalse(any("bykit" in text.lower() for text in texts))


def fake_record(slot, plan, total, correct=True):
    enabled = slot["arm"] == "new"
    return {
        "suite": plan["suite"], "task": slot["task"], "requestedModel": slot["model"],
        "effort": plan["effort"], "binary": plan["binary"] if enabled else None,
        "prompt": fixture.PROMPTS[slot["task"]], "cleanContext": True, "fixture": slot["task"],
        "input_tokens": total - 100, "output_tokens": 100, "total": total,
        "cached_input_tokens": total // 2, "uncachedInput": total - 100 - total // 2,
        "toolCalls": 0, "calls": 20, "commands": ["node x"], "exitCodes": [0],
        "bykitCalls": ["find"] if enabled else [], "correct": correct,
    }


class RunnerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.plan = {"suite": fixture.VERSION, "models": ["gpt-6.1-terra", "gpt-6.3-astra"], "rounds": 5,
                     "tasks": list(fixture.TASKS), "effort": "low", "binary": "a" * 64}

    def run_all(self, saving=0.1, correct=lambda slot: True, directory=None):
        calls = []

        def runner(slot, plan, binary, codex, output):
            calls.append(slot)
            base = 100000 + 1000 * slot["round"] + 5000 * plan["tasks"].index(slot["task"])
            total = round(base * (1 - saving)) if slot["arm"] == "new" else base
            output.write_text(json.dumps(fake_record(slot, plan, total, correct(slot))), encoding="utf8")

        ai_long.live(directory or self.directory, self.plan, None, None, runner)
        return calls

    def result(self):
        return ai_long.report(self.directory, resamples=300)

    def test_dry_run_is_the_default_and_counts_prompts_without_writing(self):
        out = io.StringIO()
        target = self.directory / "new"
        with patch.object(ai_long, "live") as paid, contextlib.redirect_stdout(out):
            ai_long.main(["--output", str(target)])
            ai_long.main(["--output", str(target), "--rounds", "1", "--model", "gpt-6.1-terra"])
        paid.assert_not_called()
        self.assertFalse(target.exists())
        self.assertIn("= 240 paid prompts", out.getvalue())
        self.assertIn("= 12 paid prompts", out.getvalue())

    def test_a_wrapped_command_is_one_call(self):
        def events(*kinds):
            return [{"type": "item.completed", "item": {"type": kind}} for kind in kinds]

        extra = ai_long.Suite().extra
        self.assertEqual(extra(events("tool_call", "command_execution", "agent_message"))["calls"], 1)
        self.assertEqual(extra(events("command_execution", "file_change"))["calls"], 2)

    def test_a_pilot_runs_one_round_or_model_of_the_same_plan(self):
        ran = []

        def runner(slot, plan, binary, codex, output):
            ran.append((slot["round"], slot["model"]))
            output.write_text("{}\n", encoding="utf8")

        plan = {"models": ["a", "b"], "rounds": 2, "tasks": ["repair"]}
        with tempfile.TemporaryDirectory() as folder, patch.object(
                ai_long, "completed", lambda *_: None):
            ai_long.live(Path(folder), plan, None, None, runner, through=1, only=["a"])
            self.assertEqual(ran, [(1, "a")] * 2)
            ai_long.live(Path(folder), plan, None, None, runner, through=1)
            self.assertEqual({m for _, m in ran}, {"a", "b"})
            self.assertEqual({n for n, _ in ran}, {1})
            ran.clear()
            ai_long.live(Path(folder), plan, None, None, runner, through=1, arm="new")
            self.assertEqual(ran, [(1, "a"), (1, "b")])

    def test_live_requires_an_explicit_model_rounds_and_binary(self):
        with patch.object(ai_long, "live") as paid, contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                ai_long.main(["--output", str(self.directory), "--live"])
        paid.assert_not_called()

    def test_pairs_are_adjacent_and_alternate(self):
        queue = list(ai_long.slots(self.plan))
        self.assertEqual(len(queue), 6 * 2 * 2 * 5)
        for first, second in zip(queue[::2], queue[1::2]):
            self.assertEqual({first["arm"], second["arm"]}, {"raw", "new"})
            self.assertEqual({k: v for k, v in first.items() if k != "arm"},
                             {k: v for k, v in second.items() if k != "arm"})
        firsts = [s["arm"] for s in queue[::2] if s["task"] == "repair" and s["model"] == "gpt-6.1-terra"]
        self.assertEqual(firsts, ["raw", "new", "raw", "new", "raw"] if firsts[0] == "raw"
                         else ["new", "raw", "new", "raw", "new"])

    def test_resume_keeps_failures_and_never_repeats_a_completed_prompt(self):
        state = {"n": 0}

        def flaky(slot, plan, binary, codex, output):
            state["n"] += 1
            if state["n"] == 3:
                raise RuntimeError("CLI exited 1")
            output.write_text(json.dumps(fake_record(slot, plan, 1000, False)), encoding="utf8")

        with contextlib.redirect_stdout(io.StringIO()):
            ai_long.live(self.directory, self.plan, None, None, flaky)
        self.assertEqual(state["n"], 120)
        # Only the failed slot is open. Wrong answers are results and are not retried.
        self.assertEqual(len(self.run_all()), 1)
        self.assertEqual(self.run_all(), [])
        self.assertEqual(len(list(self.directory.rglob("*.failed"))), 1)
        arms = [a for m in self.result()["models"].values() for a in m["arms"].values()]
        self.assertEqual(sum(a["attempts"] for a in arms), 121)
        self.assertEqual(sum(a["failedAttempts"] for a in arms), 1)

    def test_repeated_failures_stop_paid_runs(self):
        calls = []

        def broken(slot, *_):
            calls.append(slot)
            raise RuntimeError("no login")

        with contextlib.redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "in a row"):
            ai_long.live(self.directory, self.plan, None, None, broken)
        self.assertEqual(len(calls), ai_long.FAILURE_LIMIT)

    def test_interrupted_attempt_stays_on_record(self):
        def interrupted(*_):
            raise KeyboardInterrupt

        with self.assertRaises(KeyboardInterrupt):
            ai_long.live(self.directory, self.plan, None, None, interrupted)
        self.assertEqual(len(list(self.directory.rglob("*.started"))), 1)

    def test_resume_refuses_another_binary_or_round_count(self):
        ai_long.check_plan(self.directory, self.plan)
        for field, value in (("binary", "b" * 64), ("rounds", 6)):
            with self.assertRaisesRegex(ValueError, field):
                ai_long.check_plan(self.directory, {**self.plan, field: value})

    def test_claim_needs_savings_in_every_model_with_an_interval_below_zero(self):
        self.run_all(0.10)
        result = self.result()
        self.assertTrue(result["claim"]["allowed"], result["claim"])
        data = result["models"]["gpt-6.1-terra"]
        self.assertAlmostEqual(data["change"]["total"], -0.10, places=4)
        low, high = data["interval95"]["total"]
        self.assertTrue(low <= -0.10 + 1e-4 and high < 0)
        self.assertEqual(data["interval95"], self.result()["models"]["gpt-6.1-terra"]["interval95"])
        row = data["tasks"]["repair"]
        self.assertEqual((row["pairs"], len(row["differences"]["total"])), (5, 5))
        self.assertIn("Claim allowed", ai_long.summary(result))

    def test_small_saving_lower_correctness_and_missing_pairs_block_the_claim(self):
        cases = {
            "below 5%": dict(saving=0.03),
            "correctness is lower": dict(correct=lambda s: not (s["arm"] == "new" and s["round"] == 2)),
        }
        for reason, options in cases.items():
            with self.subTest(reason=reason):
                directory = self.directory / reason.split()[0]
                self.run_all(directory=directory, **options)
                claim = ai_long.report(directory, resamples=100)["claim"]
                self.assertFalse(claim["allowed"])
                self.assertIn(reason, " ".join(claim["reasons"]))
        self.run_all()
        next(self.directory.glob("gpt-6.3-astra/5-new-audit.a1.json")).unlink()
        claim = self.result()["claim"]
        self.assertFalse(claim["allowed"])
        self.assertIn("gpt-6.3-astra: 1 pairs missing", claim["reasons"])

    def test_one_round_has_no_interval_and_unused_bykit_blocks_the_claim(self):
        self.assertIsNone(ai_long.interval([[({"total": 100}, {"total": 90})]] * 6, "total", resamples=10))
        self.run_all(0.10)
        for path in self.directory.glob("gpt-6.1-terra/*-new-*.json"):
            if "-audit" not in path.name:
                record = json.loads(path.read_text(encoding="utf8"))
                record["bykitCalls"] = []
                path.write_text(json.dumps(record), encoding="utf8")
        result = self.result()
        self.assertIn("gpt-6.1-terra: Bykit was called in 5 of 30 prompts", result["claim"]["reasons"])
        self.assertIn("Bykit was called in 30 of 30 prompts", ai_long.summary(result))

    def test_public_record_holds_counters_only_and_needs_a_finished_plan(self):
        def runner(slot, plan, binary, codex, output):
            record = dict(fake_record(slot, plan, 1000), seconds=1.5, responses=3, claudeVersion="2.1.0",
                          answer="secret answer", commands=["cat C:/Users/someone/x"], exitCodes=[1])
            output.write_text(json.dumps(record), encoding="utf8")

        ai_long.live(self.directory, self.plan, None, None, runner, through=4)
        with self.assertRaisesRegex(ValueError, "not finished"):
            ai_long.public_record(self.directory, "1.2.3")
        ai_long.live(self.directory, self.plan, None, None, runner)
        data = ai_long.public_record(self.directory, "1.2.3")
        self.assertEqual((data["version"], data["clients"], data["failedAttempts"]), ("1.2.3", ["2.1.0"], 0))
        rows = data["cases"]["gpt-6.1-terra"]["audit"]
        self.assertEqual((len(rows["raw"]), len(rows["new"])), (5, 5))
        self.assertEqual(dict(zip(data["columns"], rows["new"][0])), {
            "uncached": 400, "cached": 500, "output": 100, "wallMs": 1500, "turns": 3, "tools": 20,
            "bykit": 1, "correct": 1, "failedCommands": 1})
        for private in ("secret", "Users", fixture.PROMPTS["audit"][:30]):
            self.assertNotIn(private, json.dumps(data))

    def test_noisy_zero_effect_interval_includes_zero(self):
        strata = [[({"total": 100}, {"total": n}) for n in (80, 90, 110, 120, 100)]] * 6
        low, high = ai_long.interval(strata, "total", resamples=500)
        self.assertLess(low, 0)
        self.assertGreater(high, 0)

    def test_tampered_records_are_rejected(self):
        self.run_all()
        path = next(self.directory.glob("gpt-6.1-terra/1-raw-repair.a1.json"))
        good = json.loads(path.read_text(encoding="utf8"))
        for field, value in (("total", 1), ("prompt", "use fewer calls"), ("bykitCalls", ["find"]),
                             ("fixture", "other")):
            with self.subTest(field=field):
                path.write_text(json.dumps({**good, field: value}), encoding="utf8")
                with self.assertRaises(ValueError):
                    self.result()


@unittest.skipUnless(shutil.which("node") and shutil.which("git"), "Node and Git required")
class TrialTests(unittest.TestCase):
    """The paid path with the model replaced: fixture, guidance, grading and record."""

    def test_both_arms_record_a_graded_trial(self):
        real_run, real_output = subprocess.run, subprocess.check_output

        def run(command, *args, **kwargs):
            if command[1:3] == ["debug", "prompt-input"]:
                return subprocess.CompletedProcess(command, 0, b'[{"role": "user"}]', b"")
            return real_run(command, *args, **kwargs)

        def output(command, *args, **kwargs):
            if "--print-instructions" in command:
                return b'{"owner": "Use bykit."}'
            return real_output(command, *args, **kwargs)

        def model(command, prompt, root, env, timeout=300):
            self.assertEqual((prompt, timeout), (fixture.PROMPTS["triage"], ai_long.Suite.TIMEOUT))
            self.assertIn('shell_environment_policy.set.GIT_CONFIG_VALUE_0="*"', command)
            if enabled:
                (root.parent / "state/bykit/stats.jsonl").write_text('{"cmd": "find", "ms": 2}\n')
            answer = fixture.solve("triage", root)
            events = [
                {"type": "item.completed", "item": {"type": "command_execution", "command": "node x",
                                                    "exit_code": 0, "aggregated_output": ""}},
                {"type": "item.completed", "item": {"type": "file_change"}},
                {"type": "item.completed", "item": {"type": "agent_message", "text": answer}},
                {"type": "turn.completed", "usage": {"input_tokens": 90, "cached_input_tokens": 40,
                                                     "output_tokens": 10}},
            ]
            return events, {"wallMs": 5}

        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            (tmp / "codex").mkdir()
            binary = tmp / "bykit.exe"
            binary.write_bytes(b"not a real executable")
            with (
                patch.dict(os.environ, {"CODEX_HOME": str(tmp / "codex")}),
                patch.object(subprocess, "run", side_effect=run),
                patch.object(subprocess, "check_output", side_effect=output),
                patch.object(ai_compare, "timed_exec", side_effect=model),
                patch.object(ai_compare, "installed_instructions", return_value="Bykit first."),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                for enabled, installed in ((False, True), (True, False), (True, True)):
                    slot = {"model": "gpt-6.1-terra", "round": 1, "task": "triage",
                            "arm": "new" if enabled else "raw"}
                    path = tmp / f"{slot['arm']}-{installed}.json"
                    plan = {"effort": "low", "suite": fixture.VERSION, "installed": installed,
                            "binary": hashlib.sha256(binary.read_bytes()).hexdigest()}
                    ai_long.trial(slot, plan, binary, tmp / "codex.exe", path)
                    record = json.loads(path.read_text(encoding="utf8"))
                    self.assertTrue(record["correct"], record["gradeReason"])
                    self.assertEqual((record["calls"], record["total"]), (2, 100))
                    added = record["guidance"].removeprefix(ai_compare.COMMON_GUIDANCE)
                    self.assertEqual(added, "" if not enabled else
                                     "\nBykit first." if installed else "\nUse bykit.")
                    ai_long.check_record(record, slot, plan, {})


if __name__ == "__main__":
    unittest.main()
