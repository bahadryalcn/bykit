"""Offline tests of the Claude Code runner. A fake `claude` replays a synthetic
stream shaped like Claude Code 2.1.354 output. No model, login or network."""

import contextlib
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ai_claude
import ai_long

MODEL = "claude-haiku-5-5"
FIELDS = ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")

# Replays FAKE_DIR/stream.jsonl and records what it was given.
FAKE = r'''
import json, os, subprocess, sys, time
from pathlib import Path
here = Path(os.environ["FAKE_DIR"])
state = Path(os.environ["XDG_STATE_HOME"])
(here / "seen.json").write_text(json.dumps(
    {"argv": sys.argv[1:], "env": dict(os.environ), "stdin": sys.stdin.read(), "cwd": os.getcwd()}))
scenario = json.loads((here / "scenario.json").read_text())
for row in scenario.get("stats", []):
    (state / "bykit").mkdir(exist_ok=True)
    with open(state / "bykit/stats.jsonl", "a") as out:
        out.write(json.dumps(row) + "\n")
if scenario.get("edit"):
    Path("work.txt").write_text(scenario["edit"])
if scenario.get("hang"):
    child = "import time,pathlib; time.sleep(4); pathlib.Path(%r).write_text('alive')" % str(here / "survivor")
    subprocess.Popen([sys.executable, "-c", child])
    (here / "started").write_text("")
sys.stdout.write((here / "stream.jsonl").read_text())
sys.stdout.flush()
if scenario.get("hang"):
    time.sleep(60)
sys.exit(scenario.get("exit", 0))
'''


def usage(*values):
    return dict(zip(FIELDS, values))


def init(**changes):
    return {
        "type": "system", "subtype": "init", "model": MODEL, "cwd": "C:\\tax-0\\lab",
        "tools": ["Bash", "Edit", "Glob", "Grep", "PowerShell", "Read", "Write"],
        "mcp_servers": [], "slash_commands": [], "skills": [], "agents": ["Explore"],
        "plugins": [{"name": "cc-plugin-flag", "path": "builtin", "source": "cc-plugin-flag@builtin"}],
        "claude_code_version": "2.1.354", "permissionMode": "acceptEdits", **changes,
    }


def message(number, start, output, tools=(), model=MODEL):
    """One API message. Claude Code repeats its id for every content block, and
    the usage on those events still has the output count from message_start."""
    ident = f"msg_{number}"
    early = dict(start, output_tokens=1)
    stream = lambda event: {"type": "stream_event", "event": event, "parent_tool_use_id": None}
    events = [stream({"type": "message_start", "message": {"id": ident, "model": model, "usage": early}})]
    blocks = [{"type": "text", "text": "ok"}] + [
        {"type": "tool_use", "id": use, "name": name, "input": value} for use, name, value in tools]
    events += [{"type": "assistant", "parent_tool_use_id": None,
                "message": {"id": ident, "model": model, "content": [block], "usage": early}}
               for block in blocks]
    events.append(stream({"type": "message_delta", "usage": {"output_tokens": output}}))
    return events


def tool_result(use, content="", error=False):
    block = {"type": "tool_result", "tool_use_id": use, "content": content, "is_error": error}
    return {"type": "user", "message": {"role": "user", "content": [block]}}


def result(main, answer='{"done":true}', side=None, **changes):
    per_model = {MODEL: dict(main)}
    for model, extra in (side or {}).items():
        row = per_model.setdefault(model, usage(0, 0, 0, 0))
        for key in FIELDS:
            row[key] += extra[key]
    keys = ("inputTokens", "cacheCreationInputTokens", "cacheReadInputTokens", "outputTokens")
    return {
        "type": "result", "subtype": "success", "is_error": False, "result": answer,
        "usage": dict(main, service_tier="standard"), "total_cost_usd": 0.01,
        "duration_ms": 9, "duration_api_ms": 7, "num_turns": 2, "permission_denials": [],
        "modelUsage": {m: dict({k: row[f] for k, f in zip(keys, FIELDS)}, costUSD=0.01)
                       for m, row in per_model.items()},
        **changes,
    }


def stream(answer='{"done":true}', first=None, side=None, main=None):
    tools = [("t1", "Bash", {"command": "node --test"}), ("t2", "PowerShell", {"command": "Get-ChildItem"}),
             ("t3", "Read", {"file_path": "a"}), ("t4", "Grep", {"pattern": "x"}),
             ("t5", "Grep", {"pattern": "y"}), ("t6", "Edit", {"file_path": "a"})]
    return [
        first or init(),
        *message(1, usage(10, 100, 1000, 0), 50, tools),
        tool_result("t1", "Exit code 3\nboom", True), tool_result("t2", "a.js"),
        tool_result("t3", "text"), tool_result("t4"), tool_result("t5"), tool_result("t6"),
        *message(2, usage(2, 20, 1100, 0), 30),
        result(main or usage(12, 120, 2100, 80), answer, side),
    ]


class Suite:
    PROMPTS = {"echo": "Run one command and reply with JSON."}
    TIMEOUT = 60
    ENV = {"GIT_CONFIG_COUNT": "0"}

    def prepare(self, root, task):
        root.mkdir()
        (root / "work.txt").write_text("before")

    def grade(self, task, answer, root, before):
        return answer == '{"done":true}', []

    def extra(self, events):
        return {"suite": "stub", "calls": 0, "gradeReason": "stub"}


class ClaudeTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(temp.cleanup)
        self.tmp = Path(temp.name)
        (self.tmp / "fake.py").write_text(FAKE)
        self.binary = self.tmp / "bykit.exe"
        self.binary.write_bytes(b"not a real executable")
        self.number = 0

    def trial(self, events=None, enabled=False, suite=None, task="echo", installed=False,
              mcp='{"mcpServers": {}}', **scenario):
        self.number += 1
        (self.tmp / "scenario.json").write_text(json.dumps(scenario))
        (self.tmp / "stream.jsonl").write_text(
            "".join(json.dumps(e) + "\n" for e in (stream() if events is None else events)))
        output = self.tmp / f"{self.number}.json"
        args = SimpleNamespace(task=task, model=MODEL, effort="low", live=True, output=output,
                               binary=self.binary if enabled else None, codex=None, installed=installed)
        real_output = subprocess.check_output

        def check_output(command, *a, **kw):
            if "--print-instructions" in command:
                return b'{"owner": "Use bykit."}'
            return real_output(command, *a, **kw)

        with (
            patch.object(ai_claude, "claude_command", return_value=[sys.executable, str(self.tmp / "fake.py")]),
            patch.object(subprocess, "check_output", side_effect=check_output),
            patch.object(ai_claude, "install_files", return_value=("Bykit first.", '{"hooks": {}}', mcp)),
            patch.dict(os.environ, {"FAKE_DIR": str(self.tmp), "CLAUDE_CODE_SESSION_ID": "parent",
                                    "ANTHROPIC_MODEL": "other", "ANTHROPIC_API_KEY": "k",
                                    "BYKIT_STATS": "off"}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            ai_claude.run(args, suite or Suite())
        return json.loads(output.read_text(encoding="utf8"))

    def seen(self):
        return json.loads((self.tmp / "seen.json").read_text())

    def test_usage_counts_each_message_once_and_maps_the_cache_fields(self):
        record = self.trial()
        self.assertEqual(record["cached_input_tokens"], 2100)
        self.assertEqual(record["cache_creation_input_tokens"], 120)
        self.assertEqual(record["uncachedInput"], 132)
        self.assertEqual(record["input_tokens"], 2232)
        self.assertEqual(record["output_tokens"], 80)
        self.assertEqual(record["total"], 2312)
        self.assertEqual(sum(record["sideUsage"].values()), 0)
        self.assertEqual(record["reportedModel"], MODEL)
        self.assertTrue(record["cleanContext"])

    def test_usage_that_disagrees_with_the_result_event_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "usage"):
            self.trial(stream(main=usage(12, 120, 2100, 81)))
        self.assertFalse((self.tmp / "1.json").exists())
        self.assertTrue((self.tmp / "1.stream.jsonl").is_file(), "paid output is kept")
        self.number = 0
        with self.assertRaises(FileExistsError):
            self.trial()

    def test_side_model_usage_is_counted_and_recorded(self):
        side = {"claude-side-1": usage(5, 0, 0, 7), MODEL: usage(1, 2, 3, 4)}
        record = self.trial(stream(side=side))
        self.assertEqual(record["sideUsage"], usage(6, 2, 3, 11))
        self.assertEqual(record["total"], 2312 + 22)
        self.assertEqual(record["output_tokens"], 91)
        self.assertIn("claude-side-1", record["modelUsage"])

    def test_model_usage_below_the_main_loop_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "usage"):
            self.trial(stream(side={MODEL: usage(-1, 0, 0, 0)}))

    def test_leaking_init_event_is_rejected(self):
        plugin = {"name": "mine", "path": "C:\\p", "source": "mine@market"}
        leaks = {
            "mcp": init(mcp_servers=[{"name": "x", "status": "connected"}]),
            "plugin": init(plugins=[plugin]),
            "skill": init(skills=["deploy"]),
            "command": init(slash_commands=["x"]),
            "memory": init(memory_paths={"auto": "C:\\m"}),
            "tool": init(tools=["Bash", "WebFetch"]),
            "agent tool": init(tools=["Bash", "Agent"]),
            "bykit": init(agents=["bykit-helper"]),
        }
        for label, first in leaks.items():
            with self.subTest(label), self.assertRaisesRegex(RuntimeError, "Context"):
                self.trial(stream(first=first))
        self.assertEqual(list(self.tmp.glob("[0-9].json")), [])

    def test_control_with_bykit_on_path_is_rejected_before_spending(self):
        tools = self.tmp / "installed"
        tools.mkdir()
        (tools / "bykit").write_text("#!/bin/sh\n")
        path = str(tools) + os.pathsep + os.environ["PATH"]
        with patch.dict(os.environ, {"PATH": path}):
            with patch.object(ai_claude, "without_bykit", side_effect=lambda value: value):
                with self.assertRaisesRegex(RuntimeError, "baseline"):
                    self.trial()
            self.assertFalse((self.tmp / "seen.json").exists())
            self.assertNotIn(str(tools), ai_claude.without_bykit(path).split(os.pathsep))

    def test_control_that_mentions_bykit_in_a_tool_call_is_rejected(self):
        events = [init(), *message(1, usage(12, 120, 2100, 0), 80,
                                   [("t1", "Bash", {"command": "bykit find x"})]),
                  result(usage(12, 120, 2100, 80))]
        with self.assertRaisesRegex(RuntimeError, "control"):
            self.trial(events)

    def test_tools_and_commands_are_counted(self):
        record = self.trial()
        self.assertEqual(record["tools"], {"Bash": 1, "PowerShell": 1, "Read": 1, "Grep": 2, "Edit": 1})
        self.assertEqual((record["calls"], record["toolCalls"]), (6, 6))
        self.assertEqual(record["commands"], ["node --test", "Get-ChildItem"])
        self.assertEqual(record["exitCodes"], [3, 0])

    def test_arms_differ_only_by_the_binary_and_its_guidance(self):
        control, first = self.trial(), self.seen()
        enabled = self.trial(enabled=True, stats=[{"cmd": "find", "ms": 2}])
        second = self.seen()
        self.assertEqual(control["bykitCalls"], [])
        self.assertEqual((enabled["bykitCalls"], enabled["bykitCallMs"]), (["find"], [2]))
        self.assertIsNone(control["binary"])
        self.assertEqual(len(enabled["binary"]), 64)
        self.assertEqual(enabled["guidance"], control["guidance"] + "\nUse bykit.")

        def neutral(seen, guidance):
            work = str(Path(seen["cwd"]).parent)
            argv = [a.replace(work, "W") for a in seen["argv"] if a != guidance]
            env = {k: v.replace(work, "W") for k, v in seen["env"].items() if k.upper() != "PATH"}
            path = seen["env"]["PATH"].replace(work, "W").split(os.pathsep)
            return argv, env, path

        argv, env, path = neutral(first, control["guidance"])
        other_argv, other_env, other_path = neutral(second, enabled["guidance"])
        self.assertEqual((argv, env), (other_argv, other_env))
        self.assertEqual(other_path[1:], path)
        self.assertTrue(other_path[0].endswith("bin"))
        for flag in ("--safe-mode", "--restricted", "--strict-mcp-config", "--no-session-persistence",
                     "--disable-slash-commands", "--include-partial-messages"):
            self.assertIn(flag, argv)
        self.assertEqual(first["stdin"], Suite.PROMPTS["echo"])
        self.assertNotIn("CLAUDE_CODE_SESSION_ID", env)
        self.assertNotIn("ANTHROPIC_MODEL", env)
        self.assertEqual(env["ANTHROPIC_API_KEY"], "k", "the existing login is left alone")
        self.assertEqual(env["CLAUDE_CODE_DISABLE_AUTO_MEMORY"], "1")
        self.assertEqual(env["BYKIT_STATS"], "on")

    def test_an_installed_trial_gives_bykit_as_setup_does(self):
        tools = [*init()["tools"], "ToolSearch"]
        control = self.trial(stream(first=init(tools=tools)), installed=True)
        raw = self.seen()
        first = init(tools=[*tools, "mcp__bykit__bykit_read"],
                     mcp_servers=[{"name": "bykit", "status": "connected"}])
        enabled = self.trial(stream(first=first), enabled=True, installed=True, stats=[
            {"cmd": "hook", "ms": 1, "hookOutcome": "rewrite"}, {"cmd": "read", "ms": 2},
            {"cmd": "hook", "ms": 1, "hookOutcome": "pass_compound"}])
        new = self.seen()
        self.assertEqual((enabled["bykitCalls"], enabled["bykitCallMs"]), (["read"], [2]))
        self.assertEqual(enabled["hookOutcomes"], {"rewrite": 1, "pass_compound": 1})
        self.assertEqual((control["bykitCalls"], control["setup"]), ([], None))
        self.assertEqual(control["guidance"], enabled["guidance"], "the block is in CLAUDE.md, not here")
        self.assertIn('{"hooks": {}}', new["argv"])
        self.assertIn('{"mcpServers": {}}', new["argv"])
        self.assertNotIn("bykit", json.dumps(raw["argv"]).lower())
        for seen in (raw, new):
            self.assertNotIn("--safe-mode", seen["argv"])
            self.assertIn("--restricted", seen["argv"])
        # A control with the server, or an install without it, is not what it claims to be.
        with self.assertRaisesRegex(RuntimeError, "Context"):
            self.trial(stream(first=first), installed=True)
        with self.assertRaisesRegex(RuntimeError, "Bykit MCP server"):
            self.trial(stream(first=init(tools=tools)), enabled=True, installed=True)

    def test_an_install_without_an_mcp_config_has_no_server(self):
        tools = [*init()["tools"], "ToolSearch"]
        record = self.trial(stream(first=init(tools=tools)), enabled=True, installed=True, mcp=None)
        argv = self.seen()["argv"]
        self.assertIsNone(record["setup"][2])
        self.assertIn('{"hooks": {}}', argv)
        self.assertNotIn("--mcp-config", argv)
        self.assertNotIn("mcp__bykit", " ".join(argv))
        server = init(tools=tools, mcp_servers=[{"name": "bykit", "status": "connected"}])
        with self.assertRaisesRegex(RuntimeError, "Context"):
            self.trial(stream(first=server), enabled=True, installed=True, mcp=None)

    def test_wrong_answer_is_kept_as_incorrect(self):
        record = self.trial(stream(answer="I fixed it."), edit="changed")
        self.assertFalse(record["correct"])
        self.assertEqual(record["answer"], "I fixed it.")

    def test_failed_result_and_model_fallback_are_rejected(self):
        events = stream()
        events[-1].update(subtype="error_during_execution", is_error=True)
        with self.assertRaisesRegex(RuntimeError, "error_during_execution"):
            self.trial(events)
        events = [init(), *message(1, usage(12, 120, 2100, 0), 80, model="claude-sonnet-5-6"),
                  result(usage(12, 120, 2100, 80))]
        with self.assertRaisesRegex(ValueError, "model"):
            self.trial(events)

    def test_timeout_kills_the_process_tree_and_raises(self):
        suite = Suite()
        suite.TIMEOUT = 2
        with self.assertRaises(subprocess.TimeoutExpired):
            self.trial(suite=suite, hang=True)
        self.assertTrue((self.tmp / "started").exists())
        time.sleep(4)
        self.assertFalse((self.tmp / "survivor").exists())


class LongSuiteTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which("node") and shutil.which("git"), "Node and Git required")
    def test_a_long_suite_trial_passes_the_report_checks(self):
        case = ClaudeTests()
        case.setUp()
        self.addCleanup(case.doCleanups)
        plan = {"suite": ai_long.fixture.VERSION, "effort": "low",
                "binary": hashlib.sha256(case.binary.read_bytes()).hexdigest()}
        fixtures = {}
        for arm in ai_long.ARMS:
            slot = {"model": MODEL, "round": 1, "task": "triage", "arm": arm}
            record = case.trial(enabled=arm == "new", suite=ai_long.Suite(), task="triage")
            self.assertEqual((record["calls"], record["total"]), (6, 2312))
            self.assertFalse(record["correct"], record["gradeReason"])
            ai_long.check_record(record, slot, plan, fixtures)

    def test_claude_models_go_to_the_claude_runner(self):
        slot = {"model": MODEL, "round": 1, "task": "triage", "arm": "raw"}
        with patch.object(ai_claude, "run") as run:
            ai_long.trial(slot, {"effort": "low"}, Path("b"), None, Path("o"))
        args, suite = run.call_args.args
        self.assertEqual((args.model, args.binary), (MODEL, None))
        self.assertIsInstance(suite, ai_long.Suite)

    def test_claude_models_need_claude_and_not_codex(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = Path(tmp) / "bykit.exe"
            binary.write_bytes(b"x")
            argv = ["--output", str(Path(tmp) / "out"), "--live", "--model", MODEL,
                    "--rounds", "1", "--binary", str(binary)]
            with patch.object(ai_long.shutil, "which", return_value=None), patch.object(ai_long, "live") as paid:
                errors = io.StringIO()
                with contextlib.redirect_stderr(errors), self.assertRaises(SystemExit):
                    ai_long.main(argv)
                self.assertIn("claude", errors.getvalue())
                paid.assert_not_called()
            with (
                patch.object(ai_long.shutil, "which", return_value="claude"),
                patch.object(ai_long, "live") as paid,
                patch.object(ai_long, "report", return_value={}),
                patch.object(ai_long, "summary", return_value=""),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                self.assertEqual(ai_long.main(argv), 0)
                paid.assert_called_once()


if __name__ == "__main__":
    unittest.main()
