"""The parts of the interleaved job, its round counts, and collecting its files."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import benchenv as E
import collect_paired
import compare as C
import compare_extra
import compare_rivals
import interleaved
import paired_run
import publish_matrix
from test_paired import CASE, evidence, times

USUAL = {"floor", "edit", "config", "find", "outline", "symbol", "json", "missing", "set_each", "sql", "replace",
         "diff", "run", "run_similar", "port", "serve", "wait", "browser"}
AGENTS = {"search", "outline", "json", "diff", "run", *compare_rivals.PARTS["runners"], *compare_rivals.PARTS["browser"]}


def covered(platform, harness):
    """Every (task, scale) that the parts of a platform measure with one harness."""
    found = []
    for name, calls in interleaved.PARTS.items():
        for item in calls:
            if name.startswith(platform) and item["harness"] == harness:
                for task in item["only"].split(","):
                    tasks = compare_rivals.PARTS.get(task, (task,)) if harness == "agents" else (task,)
                    scales = [item["scale"]] if item["scale"] else ["small", "large"]
                    found += [(t, s if t == "replace" else "") for t in tasks for s in (scales if t == "replace" else [""])]
    return found


class Parts(unittest.TestCase):
    def test_every_task_is_measured_once_per_platform(self):
        for platform in ("linux", "macos", "windows"):
            for harness, tasks in (("usual", USUAL), ("agents", AGENTS)):
                with self.subTest(platform=platform, harness=harness):
                    wanted = {(t, "") for t in tasks - {"replace"}}
                    if harness == "usual":
                        wanted |= {("replace", "small"), ("replace", "large")}
                    self.assertEqual(sorted(covered(platform, harness)), sorted(wanted))
        workloads = [w for calls in interleaved.PARTS.values() for i in calls if i["extra"] == ("playwright",)
                     for w in i["only"].split(",")]
        self.assertEqual(sorted(workloads), sorted(compare_extra.PLAYWRIGHT))

    def test_no_two_calls_write_the_same_file(self):
        names = []
        for part, calls in interleaved.PARTS.items():
            for run in interleaved.RUNS:
                for item in calls:
                    for peak in (False, True) if part.startswith("linux-") else (False,):
                        cmd, _ = interleaved.command(item, part, run, {"v1": "old"}, "v2", "new", "out", [], peak)
                        names.append(Path(cmd[cmd.index("--output") + 1]).name)
        self.assertEqual(len(names), len(set(names)))

    def test_the_workflow_runs_every_part(self):
        text = (interleaved.ROOT / ".github/workflows/refresh-benchmarks.yml").read_text(encoding="utf-8")
        for name in interleaved.plan("all"):
            self.assertIn("fromJSON(needs.plan.outputs.%s)" % name, text)
            self.assertIn("%s: ${{ steps.plan.outputs.%s }}" % (name, name), text)
        parts = interleaved.plan("all")["parts"]
        self.assertEqual(sorted([*parts, *interleaved.LOCAL]), sorted(interleaved.PARTS))

    def test_a_part_that_leaves_out_a_release_exists(self):
        self.assertLessEqual(set(interleaved.UNUSED), set(interleaved.PARTS))

    def test_a_plan_for_one_platform(self):
        plan = interleaved.plan("windows")
        self.assertEqual(plan["builds"], [{"platform": "windows", "os": "windows-latest"}])
        self.assertEqual(plan["reports"], [])
        self.assertTrue(plan["parts"] and all(part.startswith("windows-") for part in plan["parts"]))
        self.assertEqual([len(interleaved.plan(name)["reports"]) for name in ("all", "linux", "macos")], [2, 1, 1])

    def test_parts_measured_again_need_no_build_and_get_new_names(self):
        plan = interleaved.plan("all", "macos-agents-cli", again=True, reports=True)
        self.assertEqual((plan["builds"], [r["platform"] for r in plan["reports"]]), ([], ["linux", "macos"]))
        plan = interleaved.plan("windows", "fixtures|shot", again=True)
        self.assertEqual((plan["builds"], plan["reports"]), ([], []))
        self.assertEqual(plan["parts"], ["windows-fixtures", "windows-shot"])
        self.assertFalse(set(plan["runs"]) & set(interleaved.plan("windows")["runs"]))
        with self.assertRaises(SystemExit):
            interleaved.plan("linux", "fixtures")

    def test_parts_named_on_the_spot_take_full_rounds(self):
        text = "macos-probe=agents:probe,network:small windows-log=log"
        parts = interleaved.custom(text)
        self.assertEqual(interleaved.plan("all", text, again=True)["parts"], ["macos-probe", "windows-log"])
        self.assertEqual(interleaved.plan("macos", text, again=True)["parts"], ["macos-probe"])
        item = parts["macos-probe"][0]
        self.assertEqual((item["only"], item["scale"], item["full"]), ("probe,network", "small", True))
        cmd, _ = interleaved.command(parts["windows-log"][0], "windows-log", 3, {"v1": "old"}, "v2", "new", "out", [])
        self.assertNotIn("--runs", cmd)
        for wrong in ("macos-browser=usual", "plan9-x=usual", "macos-x=rm"):
            with self.assertRaises(SystemExit):
                interleaved.custom(wrong)

    def test_the_fixtures_with_half_of_the_rounds_reach_a_p95(self):
        runs = interleaved.PARTS["windows-fixtures"][0]["runs"]
        self.assertGreaterEqual(4 * (runs // 2), paired_run.guard.PAIRED["p95Ms"][1])

    def test_full_rounds_and_the_peak_pass(self):
        item = interleaved.usual("port", "small", True)
        _, env = interleaved.command(item, "linux-x", 1, {"v1": "old"}, "v2", "new", "out", ["--only", "port"])
        self.assertEqual(env, {"BYKIT_BENCH_SECONDS": "120", "BYKIT_BENCH_ROUNDS": "100"})
        cmd, env = interleaved.command(item, "linux-x", 1, {"v1": "old"}, "v2", "new", "out", [], True)
        self.assertEqual((env["BYKIT_BENCH_ROUNDS"], cmd[cmd.index("--runs") + 1]), ("12", "12"))
        self.assertIn("BENCH_MAXRSS_WRAPPER", env)


class Rounds(unittest.TestCase):
    def measure(self, env, runs, clock=None):
        arms = [C.Arm("bykit", 1, ["new", "find"])]
        saved = E.REFERENCES, E._candidate
        E.REFERENCES, E._candidate = {"v1": "old"}, "new"

        def once(arm, _):
            E._with_build(arm.steps)
            return 0.001, "out", 0

        try:
            with mock.patch.dict(os.environ, env), mock.patch.object(C.time, "monotonic", clock or (lambda: 0)):
                C.measure(arms, {}, runs, 1, once)
        finally:
            E.REFERENCES, E._candidate = saved
        return len(arms[0].times), len(arms[0].builds["v1"][0])

    def test_asked_rounds_beat_the_task_count_and_the_time(self):
        ticks = iter(range(0, 10**9, 1000))
        clock = lambda: next(ticks)
        self.assertEqual(self.measure({"BYKIT_BENCH_SECONDS": "1"}, 100, clock), (12, 12))
        self.assertEqual(self.measure({"BYKIT_BENCH_SECONDS": "1", "BYKIT_BENCH_ROUNDS": "100"}, 25, clock), (100, 100))
        self.assertEqual(self.measure({}, 25), (25, 25))


class Warm(unittest.TestCase):
    def test_each_build_gets_a_session_name_bykit_accepts(self):
        cmd = ["bk", "page", "--session", "benchwarm"]
        self.assertEqual(compare_rivals.own_session(cmd, None), cmd)
        self.assertRegex(compare_rivals.own_session(cmd, "v0.4.34")[-1], r"^[A-Za-z0-9_-]{1,32}$")


class Kept(unittest.TestCase):
    def test_a_task_that_raises_leaves_the_others(self):
        rep = C.Report("")
        rep.p("before")

        def broken():
            rep.p("#### half a table")
            raise KeyError("v1")

        results = {}
        with mock.patch.object(C, "FAILED", []), mock.patch.object(C.traceback, "print_exc"):
            C.keep(results, "serve", C.attempt(rep, "serve", broken))
            C.keep(results, "wait", C.attempt(rep, "wait", lambda: [1]))
            self.assertEqual((C.FAILED, results, rep.lines[-1]), (["serve"], {"wait": [1]}, "before"))

    def test_a_failed_harness_still_gives_its_samples(self):
        def run(command, check, env):
            report = {"benchmarks": [{"name": "find", "passed": True, "timesMs": [1.0]},
                                     {"name": "bad", "passed": False, "timesMs": [1.0]}]}
            Path(command[command.index("--json") + 1]).write_text(json.dumps(report), encoding="utf8")
            return mock.Mock(returncode=1, args=command)

        failed = []
        found = paired_run.interleaved("fixtures", "new", {"v1": "old"}, 1, 2, [], run, failed)
        self.assertEqual((sorted(found["v1"][1]), len(failed)), (["perf | find"], 2))

    def test_a_block_without_a_report_is_measured_once_more(self):
        calls = []

        def run(command, check, env, broken):
            calls.append((command[command.index("--bykit") + 1], check))
            if len(calls) in broken:
                if check:
                    raise subprocess.CalledProcessError(1, command)
                return mock.Mock(returncode=1)
            report = {"benchmarks": [{"name": "find", "passed": True, "timesMs": [1.0]}]}
            Path(command[command.index("--json") + 1]).write_text(json.dumps(report), encoding="utf8")
            return mock.Mock(returncode=0)

        def measure(*broken):
            calls.clear()
            with mock.patch("builtins.print"):
                return paired_run.interleaved("fixtures", "new", {"v1": "old"}, 1, 2, [],
                                              lambda *a, **k: run(*a, **k, broken=broken))

        order, cases = measure(2)["v1"]
        self.assertEqual(calls, [("new", False), ("old", False), ("old", True), ("old", False), ("new", False)])
        self.assertEqual((order, len(cases["perf | find"]["reference"]["ms"])),
                         (["candidate", "reference", "reference", "candidate"], 2))
        with self.assertRaises(subprocess.CalledProcessError):
            measure(2, 3)

    def test_the_process_startup_row_gets_its_samples(self):
        with tempfile.TemporaryDirectory() as tmp:
            raw, report = Path(tmp, "r.json"), Path(tmp, "r.md")
            raw.write_text(json.dumps({"environment": {}, "floorRaw": {"bykit --version": {"ms": [2.0]}}}), encoding="utf8")
            report.write_text("#### Floor: process startup alone\n\n| process | median ms | min ms |\n|---|---:|---:|\n"
                              "| bykit --version | 2.0 | 2.0 |\n", encoding="utf8")
            rows, _ = publish_matrix.from_report("Usual tools", raw, report)
        self.assertEqual(rows[0]["raw"], {"ms": [2.0]})


class Collect(unittest.TestCase):
    def test_each_open_target_gets_one_word(self):
        item = {"case": CASE, "metric": "medianMs", "since": "v0.4.32", "target": 10.0}
        previous = {"nextRelease": [item]}
        slow = [evidence(run, times(10.0), times(20.0)) for run in ("a", "b")]
        same = [evidence(run, times(10.0), times(10.0)) for run in ("a", "b")]
        self.assertEqual(collect_paired.standing(previous, slow)[0][1], "confirmed")
        self.assertEqual(collect_paired.standing(previous, same)[0][1], "notReproduced")
        self.assertEqual(collect_paired.standing(previous, slow[:1])[0][1], "undecided")
        self.assertEqual(collect_paired.standing(previous, [], {"rows": {CASE: {"medianMs": 9.0}}})[0][1], "met")

    def test_files_move_to_the_tag_folder_and_none_is_replaced(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp, "in", "artifact")
            source.mkdir(parents=True)
            (source / "a.json").write_text('{"tag": "v1"}', encoding="utf8")
            folder = collect_paired.gather(source.parent, Path(tmp, "paired"))
            self.assertEqual((folder.name, (folder / "a.json").exists()), ("v1", True))
            (source / "a.json").write_text('{"tag": "v1", "other": 1}', encoding="utf8")
            with self.assertRaises(ValueError):
                collect_paired.gather(source.parent, Path(tmp, "paired"))


if __name__ == "__main__":
    unittest.main()
