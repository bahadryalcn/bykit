"""Unit and integration tests for bench/daemon_ab.py using a local fake worker."""

from __future__ import annotations

import io
import json
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import daemon_ab


FAKE_BYKIT_SOURCE = r'''
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time


def log_env(kind: str, memory_mib: int | None = None) -> None:
    log_path = os.environ.get("FAKE_ENV_LOG")
    if not log_path:
        return
    entry = {
        "kind": kind,
        "memory_mib": memory_mib,
        "BYKIT_STATS": os.environ.get("BYKIT_STATS"),
        "BYKIT_NO_CACHE": os.environ.get("BYKIT_NO_CACHE"),
        "BYKIT_EVENTS": os.environ.get("BYKIT_EVENTS"),
    }
    with open(log_path, "a", encoding="utf-8", newline="\n") as fh:
        fh.write(json.dumps(entry) + "\n")


def read_text(path_str: str, daemon_mode: bool, mode: str, cache: dict) -> tuple[str | None, str]:
    if daemon_mode and mode == "stale_rewrite" and path_str == "src/probe.ts" and path_str in cache:
        return cache[path_str], ""
    if daemon_mode and mode == "stale_delete" and path_str == "src/probe_delete.ts" and path_str in cache:
        return cache[path_str], ""
    try:
        text = Path(path_str).read_bytes().decode("utf-8")
    except OSError as exc:
        return None, f"error: {path_str}: {exc}\n"
    if daemon_mode and mode in ("stale_rewrite", "stale_delete"):
        cache.setdefault(path_str, text)
    return text, ""


def extract_function(text: str, name: str) -> str | None:
    lines = text.splitlines()
    target = f"function {name}("
    for idx, line in enumerate(lines):
        if target in line:
            out = []
            for j in range(idx, len(lines)):
                out.append(f"{j + 1}: {lines[j]}\n")
                if lines[j] == "}":
                    return "".join(out)
    return None


def dispatch(args: list[str], daemon_mode: bool, mode: str, cache: dict) -> tuple[int, str, str, bool]:
    if not args:
        return 2, "", "error: missing command\n", False
    cmd = args[0]
    if cmd == "--version":
        return 0, "bykit 0.0.0-fake\n", "", False

    if cmd == "read":
        if "--changes" in args:
            if daemon_mode:
                if mode == "no_reject":
                    return 0, "changes-not-rejected\n", "", False
                return 0, "", "", True
            return 0, "changes-oneshot\n", "", False
        if "--lines" in args:
            path_str = args[1]
            lo_s, hi_s = args[args.index("--lines") + 1].split(":", 1)
            lo, hi = int(lo_s), int(hi_s)
            text, err = read_text(path_str, daemon_mode, mode, cache)
            if text is None:
                return 1, "", err, False
            lines = text.splitlines()
            chunk = [f"{i}: {lines[i - 1]}\n" for i in range(max(1, lo), min(len(lines), hi) + 1)]
            return 0, "".join(chunk), "", False
        if "--symbol" in args:
            path_str = args[1]
            sym = args[args.index("--symbol") + 1]
            text, err = read_text(path_str, daemon_mode, mode, cache)
            if text is None:
                return 1, "", err, False
            body = extract_function(text, sym)
            if body is None:
                return 1, "", f"error: symbol {sym} not found\n", False
            return 0, body, "", False
        out_parts = []
        for spec in args[1:]:
            path_str, range_s = spec.rsplit(":", 1)
            lo_s, hi_s = range_s.split("-", 1)
            lo, hi = int(lo_s), int(hi_s)
            text, err = read_text(path_str, daemon_mode, mode, cache)
            if text is None:
                return 1, "", err, False
            lines = text.splitlines()
            out_parts.append(f"== {path_str} ==\n")
            for i in range(max(1, lo), min(len(lines), hi) + 1):
                out_parts.append(f"{i}: {lines[i - 1]}\n")
        return 0, "".join(out_parts), "", False

    if cmd == "json":
        path_str = args[1]
        query = args[2]
        text, err = read_text(path_str, daemon_mode, mode, cache)
        if text is None:
            return 1, "", err, False
        data = json.loads(text)
        for key in query.split("."):
            data = data[key]
        return 0, json.dumps(data, indent=2) + "\n", "", False

    if cmd == "find":
        pattern = args[1]
        target = Path(args[2])
        regex = re.compile(pattern)
        files = [target] if target.is_file() else sorted(p for p in target.rglob("*") if p.is_file())
        matches = []
        for path in files:
            text, _ = read_text(path.as_posix(), daemon_mode, mode, cache)
            if text is None:
                continue
            for idx, line in enumerate(text.splitlines(), 1):
                if regex.search(line):
                    matches.append(f"{path.as_posix()}:{idx}: {line}\n")
        if not matches:
            return 1, "", "error: no matches\n", False
        return 0, "".join(matches), "", False

    if cmd == "symbol":
        sym = args[1]
        target = Path(args[2])
        files = [target] if target.is_file() else sorted(p for p in target.rglob("*.ts") if p.is_file())
        for path in files:
            text, _ = read_text(path.as_posix(), daemon_mode, mode, cache)
            if text is None:
                continue
            body = extract_function(text, sym)
            if body is not None:
                return 0, f"{path.as_posix()} {sym}\n{body}", "", False
        return 1, "", f"error: symbol {sym} not found\n", False

    if cmd == "diff":
        if "--file" in args:
            file_arg = args[args.index("--file") + 1]
            git_cmd = ["git", "diff", "--", file_arg]
        else:
            git_cmd = ["git", "diff", "--stat"]
        proc = subprocess.run(
            git_cmd,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        return (
            int(proc.returncode),
            proc.stdout.decode("utf-8", "replace"),
            proc.stderr.decode("utf-8", "replace"),
            False,
        )

    return 2, "", f"error: unknown command {cmd}\n", False


def parse_daemon_args(argv: list[str]) -> tuple[int, int] | None:
    if len(argv) < 2 or argv[0] != "daemon" or argv[1] != "--stdio":
        return None
    idle = None
    memory = None
    idx = 2
    while idx < len(argv):
        if idx + 1 >= len(argv):
            return None
        flag, raw = argv[idx], argv[idx + 1]
        idx += 2
        try:
            value = int(raw)
        except ValueError:
            return None
        if flag == "--idle-seconds" and idle is None and 1 <= value <= 3600:
            idle = value
        elif flag == "--memory-mib" and memory is None and 1 <= value <= 65536:
            memory = value
        else:
            return None
    return (600 if idle is None else idle, 32 if memory is None else memory)


def run_daemon(mode: str, memory_mib: int) -> int:
    log_env("daemon", memory_mib=memory_mib)
    cache: dict[str, str] = {}
    req_count = 0
    for raw_line in sys.stdin.buffer:
        line = raw_line.strip()
        if not line:
            continue
        if mode == "hang":
            time.sleep(10.0)
        req_count += 1
        req = json.loads(line.decode("utf-8"))
        args = req["args"]
        code, out, err, rejected = dispatch(args, True, mode, cache)
        if not rejected:
            if mode == "bad_stdout":
                out = out + " "
            elif mode == "bad_stderr":
                err = err + "mismatch\n"
            elif mode == "bad_code":
                code = 77
        should_recycle = False
        if not rejected:
            if mode == "warm_recycle" and req_count == 9:
                should_recycle = True
            elif mode != "no_recycle" and memory_mib <= 1:
                should_recycle = True
        payload = {"rejected": True} if rejected else {"code": code, "stdout": out, "stderr": err}
        if should_recycle:
            payload["recycle"] = True
        encoded = json.dumps(payload, ensure_ascii=False).encode("utf-8") + b"\n"
        sys.stdout.buffer.write(encoded)
        if should_recycle and mode == "recycle_duplicate":
            sys.stdout.buffer.write(encoded)
        sys.stdout.buffer.flush()
        if should_recycle:
            if mode == "recycle_hang":
                time.sleep(10.0)
            if mode == "recycle_bad_exit":
                return 5
            return 0
    return 0


def main() -> int:
    mode = os.environ.get("FAKE_MODE", "normal")
    argv = sys.argv[1:]
    if argv and argv[0] == "daemon":
        parsed = parse_daemon_args(argv)
        if parsed is None:
            sys.stderr.buffer.write(b"error: invalid daemon args\n")
            sys.stderr.buffer.flush()
            return 2
        _, memory_mib = parsed
        return run_daemon(mode, memory_mib)
    log_env("oneshot")
    code, out, err, _ = dispatch(argv, False, mode, {})
    if out:
        sys.stdout.buffer.write(out.encode("utf-8"))
        sys.stdout.buffer.flush()
    if err:
        sys.stderr.buffer.write(err.encode("utf-8"))
        sys.stderr.buffer.flush()
    return code


if __name__ == "__main__":
    raise SystemExit(main())
'''


class DaemonABTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = Path(tempfile.mkdtemp(prefix="test-daemon-ab-"))
        self.fake_script = self._tmp / "fake_bykit.py"
        self.fake_script.write_text(FAKE_BYKIT_SOURCE, encoding="utf-8", newline="\n")
        self.fake_cmd = [sys.executable, "-u", str(self.fake_script)]

    def tearDown(self) -> None:
        daemon_ab._close_all_workers()
        daemon_ab.remove_tree(self._tmp)

    def _patch_cmd_prefix(self):
        return patch.object(
            daemon_ab,
            "_cmd_prefix",
            return_value=(self.fake_cmd, self.fake_script.resolve()),
        )

    def test_end_to_end_benchmark_and_cli_report(self) -> None:
        out_path = self._tmp / "report.json"
        env_log = self._tmp / "env.jsonl"
        env_overrides = {
            "FAKE_MODE": "normal",
            "FAKE_ENV_LOG": str(env_log),
            "BYKIT_STATS": "on",
            "BYKIT_NO_CACHE": "1",
            "BYKIT_EVENTS": "1",
        }
        buf = io.StringIO()
        with patch.dict(os.environ, env_overrides, clear=False), self._patch_cmd_prefix(), patch(
            "sys.stdout", buf
        ):
            rc = daemon_ab.main(
                [
                    "--bykit",
                    str(self.fake_script),
                    "--runs",
                    "2",
                    "--settle-seconds",
                    "0",
                    "--out",
                    str(out_path),
                ]
            )

        self.assertEqual(rc, 0)
        self.assertTrue(out_path.is_file())
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

        report = json.loads(out_path.read_text(encoding="utf-8"))
        self.assertEqual(report["benchmark"], "bykit-daemon-ab")
        self.assertTrue(report["local_only"])
        self.assertEqual(len(report["bykit_sha256"]), 64)
        self.assertIn("git_sha", report)
        self.assertEqual(report["bykit_version"], "bykit 0.0.0-fake")

        cfg = report["config"]
        self.assertEqual(cfg["runs"], 2)
        self.assertEqual(cfg["cold_runs"], 2)
        self.assertFalse(cfg["worker_file_cache"])
        self.assertEqual(cfg["memory_mib"], 32)
        self.assertEqual(cfg["recycle_probe_memory_mib"], 1)
        self.assertTrue(cfg["stats_isolated_off"])
        self.assertEqual(cfg["interleaving"], "alternating_ab_ba")

        overall = report["overall"]
        self.assertTrue(overall["all_byte_exact"])
        self.assertFalse(overall["warm_worker_recycled"])
        self.assertGreater(overall["total_verified_calls"], 0)
        expected_probes = {
            "initial_read",
            "same_size_rewrite",
            "same_size_rewrite_racy",
            "find_after_rewrite",
            "delete_after_read",
            "read_changes_rejected",
            "recovery_after_reject",
            "managed_recycle",
        }
        self.assertEqual(set(overall["probes"].keys()), expected_probes)
        for name, probe in overall["probes"].items():
            self.assertTrue(probe["passed"], msg=f"probe {name} did not pass")

        recycle_probe = overall["probes"]["managed_recycle"]
        self.assertTrue(recycle_probe["outside_timing"])
        self.assertEqual(recycle_probe["memory_mib"], 1)
        self.assertEqual(len(recycle_probe["workers"]), 2)
        for idx, rec in enumerate(recycle_probe["workers"], start=1):
            self.assertEqual(rec["worker_index"], idx)
            self.assertTrue(rec["recycle"])
            self.assertTrue(rec["byte_exact"])
            self.assertEqual(rec["code"], 0)
            self.assertEqual(rec["natural_exit_code"], 0)
            self.assertEqual(rec["requests_sent"], 1)
        self.assertNotEqual(
            recycle_probe["workers"][0]["stdout_sha256"],
            recycle_probe["workers"][1]["stdout_sha256"],
        )

        expected_tasks = [
            "read_lines",
            "read_symbol",
            "read_multi",
            "json_query",
            "find_pattern",
            "symbol_decl",
            "diff_summary",
            "diff_file",
        ]
        self.assertEqual([t["name"] for t in report["tasks"]], expected_tasks)
        for task in report["tasks"]:
            self.assertGreater(task["stdout_bytes"], 0)
            self.assertEqual(len(task["stdout_sha256"]), 64)
            for phase_name in ("cold_first", "warm_repeats"):
                phase = task[phase_name]
                self.assertEqual(phase["runs"], 2)
                self.assertEqual(len(phase["oneshot_ms"]), 2)
                self.assertEqual(len(phase["worker_ms"]), 2)
                self.assertEqual(sorted(phase["orders"]), ["oneshot_first", "worker_first"])
                self.assertIsNotNone(phase["oneshot_median_ms"])
                self.assertIsNotNone(phase["worker_median_ms"])

        if os.name == "nt":
            rss = overall["worker_rss"]
            self.assertIn(rss["source"], ("win32_GetProcessMemoryInfo", "psutil"))
            self.assertIsNotNone(rss["max_rss_bytes"])
            self.assertGreater(rss["max_rss_bytes"], 0)

        entries = [json.loads(ln) for ln in env_log.read_text(encoding="utf-8").splitlines() if ln]
        self.assertTrue(any(e["kind"] == "oneshot" for e in entries))
        daemon_entries = [e for e in entries if e["kind"] == "daemon"]
        self.assertTrue(any(e["memory_mib"] == 32 for e in daemon_entries))
        self.assertEqual(sum(e["memory_mib"] == 1 for e in daemon_entries), 2)
        for entry in entries:
            self.assertEqual(entry["BYKIT_STATS"], "off")
            self.assertIsNone(entry["BYKIT_NO_CACHE"])
            self.assertIsNone(entry["BYKIT_EVENTS"])

    def test_fails_closed_on_stdout_mismatch_and_skips_out(self) -> None:
        out_path = self._tmp / "should_not_exist.json"
        err_buf = io.StringIO()
        with patch.dict(os.environ, {"FAKE_MODE": "bad_stdout"}, clear=False), self._patch_cmd_prefix(), patch(
            "sys.stderr", err_buf
        ):
            rc = daemon_ab.main(
                [
                    "--bykit",
                    str(self.fake_script),
                    "--runs",
                    "1",
                    "--settle-seconds",
                    "0",
                    "--out",
                    str(out_path),
                ]
            )
        self.assertEqual(rc, 1)
        self.assertFalse(out_path.exists())
        self.assertIn("stdout mismatch", err_buf.getvalue())
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_fails_closed_on_stderr_mismatch(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "bad_stderr"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        self.assertIn("stderr mismatch", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_fails_closed_on_exit_code_mismatch(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "bad_code"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        self.assertIn("exit code mismatch", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_fails_closed_on_stale_same_size_rewrite(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "stale_rewrite"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        self.assertIn("probe_same_size_rewrite", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_fails_closed_on_stale_delete(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "stale_delete"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        self.assertIn("probe_delete", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_fails_closed_when_read_changes_not_rejected(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "no_reject"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        self.assertIn("probe_read_changes_rejected", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_request_timeout_bounds_hanging_worker_and_closes_it(self) -> None:
        env = daemon_ab.build_isolated_env(self._tmp / "env_hang")
        env["FAKE_MODE"] = "hang"
        worker = daemon_ab.StdioWorker(self.fake_cmd, cwd=self._tmp, env=env, idle_seconds=60)
        with self.assertRaises(daemon_ab.WorkerError) as ctx:
            worker.request(["--version"], timeout=0.25)
        self.assertIn("timed out", str(ctx.exception))
        self.assertIsNotNone(worker._proc.poll())
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_request_limit_bounds_worker(self) -> None:
        env = daemon_ab.build_isolated_env(self._tmp / "env_limit")
        env["FAKE_MODE"] = "normal"
        with daemon_ab.StdioWorker(
            self.fake_cmd, cwd=self._tmp, env=env, idle_seconds=60, max_requests=1
        ) as worker:
            res = worker.request(["--version"], timeout=5.0)
            self.assertEqual(res.code, 0)
            with self.assertRaises(daemon_ab.WorkerError) as ctx:
                worker.request(["--version"], timeout=5.0)
            self.assertIn("request limit", str(ctx.exception))
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_interleaving_balance_and_settle_wait_default(self) -> None:
        self.assertGreater(daemon_ab.DEFAULT_SETTLE_SECONDS, 2.0)
        for task_idx in range(len(daemon_ab.default_tasks())):
            orders = [daemon_ab.pair_order(r, task_idx) for r in range(20)]
            self.assertEqual(sum(o[0] == "oneshot" for o in orders), 10)
            self.assertEqual(sum(o[0] == "worker" for o in orders), 10)

        real_sleep = time.sleep
        recorded_sleeps: list[float] = []

        def _fake_sleep(seconds: float) -> None:
            recorded_sleeps.append(seconds)
            if seconds < 1.0:
                real_sleep(seconds)

        with patch.dict(os.environ, {"FAKE_MODE": "normal"}, clear=False), patch.object(
            daemon_ab.time, "sleep", side_effect=_fake_sleep
        ):
            daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=2.2)
        self.assertIn(2.2, recorded_sleeps)

    def test_isolated_env_and_process_rss_sampler(self) -> None:
        env_root = self._tmp / "iso_env"
        with patch.dict(
            os.environ,
            {
                "BYKIT_STATS": "on",
                "BYKIT_EVENTS": "1",
                "BYKIT_NO_CACHE": "1",
                "GIT_DIR": "/bogus/git",
            },
            clear=False,
        ):
            env = daemon_ab.build_isolated_env(env_root)
        self.assertEqual(env["BYKIT_STATS"], "off")
        self.assertNotIn("BYKIT_EVENTS", env)
        self.assertNotIn("BYKIT_NO_CACHE", env)
        self.assertNotIn("GIT_DIR", env)
        self.assertTrue(env["LOCALAPPDATA"].startswith(str(env_root)))
        self.assertTrue(env["XDG_STATE_HOME"].startswith(str(env_root)))
        self.assertTrue(env["HOME"].startswith(str(env_root)))

        rss = daemon_ab.sample_process_rss(os.getpid())
        if os.name == "nt":
            self.assertIsNotNone(rss)
            assert rss is not None
            self.assertGreater(rss["rss_bytes"], 0)
            self.assertGreaterEqual(rss["peak_rss_bytes"], rss["rss_bytes"])
            self.assertIn(rss["source"], ("win32_GetProcessMemoryInfo", "psutil"))

    def test_cli_parser_omits_no_cache_flag(self) -> None:
        parser = daemon_ab.build_parser()
        self.assertEqual(parser.parse_args([]).bykit.parent, daemon_ab.REPO_ROOT / "target/daemon/release")
        parsed = parser.parse_args(["--bykit", "target/release/bykit.exe", "--runs", "20", "--out", "out.json"])
        self.assertEqual(parsed.runs, 20)
        self.assertEqual(parsed.memory_mib, 32)
        self.assertEqual(parsed.out, Path("out.json"))
        self.assertEqual(parser.parse_args(["--memory-mib", "64"]).memory_mib, 64)
        self.assertFalse(hasattr(parsed, "no_cache"))
        with patch("sys.stderr", io.StringIO()):
            with self.assertRaises(SystemExit):
                parser.parse_args(["--no-cache"])

    def test_warm_phase_fails_clearly_on_unexpected_recycle(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "warm_recycle"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        msg = str(ctx.exception)
        self.assertIn("warm[0]", msg)
        self.assertIn("recycle=true", msg)
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_recycle_probe_fails_when_recycle_flag_missing(self) -> None:
        with patch.dict(os.environ, {"FAKE_MODE": "no_recycle"}, clear=False):
            with self.assertRaises(daemon_ab.MismatchError) as ctx:
                daemon_ab.run_benchmark(self.fake_cmd, runs=1, cold_runs=1, settle_seconds=0.0)
        msg = str(ctx.exception)
        self.assertIn("probe_managed_recycle", msg)
        self.assertIn("recycle=true", msg)
        self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)

    def test_recycle_probe_fails_on_nonzero_exit_duplicate_or_hang(self) -> None:
        fixture_root = self._tmp / "recycle_fixture"
        fixture_root.mkdir(parents=True, exist_ok=True)
        env = daemon_ab.build_isolated_env(fixture_root / "env")
        repo_dir = daemon_ab.create_fixture(fixture_root, env=env)

        cases = [
            ("recycle_bad_exit", daemon_ab.MismatchError, "non-zero code", 5.0),
            ("recycle_duplicate", daemon_ab.MismatchError, "extra stdout line", 5.0),
            ("recycle_hang", daemon_ab.WorkerError, "exit naturally", 1.0),
        ]
        for mode, exc_type, needle, timeout in cases:
            with self.subTest(mode=mode):
                case_env = dict(env, FAKE_MODE=mode)
                with self.assertRaises(exc_type) as ctx:
                    daemon_ab.run_recycle_probe(
                        self.fake_cmd, repo_dir, case_env, idle_seconds=60, timeout=timeout
                    )
                self.assertIn(needle, str(ctx.exception))
                self.assertEqual(len(daemon_ab._ACTIVE_WORKERS), 0)


if __name__ == "__main__":
    unittest.main()
