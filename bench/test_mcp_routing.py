"""Unit and integration tests for bench/mcp_routing.py."""

from __future__ import annotations

import contextlib
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import mcp_routing as R


FAKE_SERVER_SOURCE = r'''
import json
import os
from pathlib import Path
import re
import sys

MODE = os.environ.get("FAKE_MCP_MODE", "pre_fix")
BATCH_ONLY = "--batch-only" in sys.argv

TOOLS = [
    {"name": "bykit_read", "description": "Read a file.", "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}, "lines": {"type": "string"}, "full": {"type": "boolean"}}, "required": ["path"], "additionalProperties": False}, "annotations": {"readOnlyHint": True}},
    {"name": "bykit_find", "description": "Find matches.", "inputSchema": {"type": "object", "properties": {"pattern": {"type": "string"}, "paths": {"type": "array", "items": {"type": "string"}}}, "required": ["pattern"], "additionalProperties": False}, "annotations": {"readOnlyHint": True}},
    {"name": "bykit_json", "description": "Query JSON/TOML.", "inputSchema": {"type": "object", "properties": {"file": {"type": "string"}, "query": {"type": "string"}}, "required": ["file"], "additionalProperties": False}, "annotations": {"readOnlyHint": True}},
    {"name": "bykit_batch", "description": "Run 1-32 requests.", "inputSchema": {"type": "object", "properties": {"requests": {"type": "array", "items": {"type": "object"}}}, "required": ["requests"], "additionalProperties": False}, "annotations": {"readOnlyHint": True}},
]

def run_read(path_str, lines=None, full=False, threshold=16000):
    p = Path(path_str)
    if not p.is_file():
        return True, f"cannot read {path_str}: No such file or directory"
    raw = p.read_text(encoding="utf-8")
    all_lines = raw.splitlines()
    if lines:
        a, b = [int(x) for x in lines.split(":")]
        chunk = [f"{i}: {all_lines[i - 1]}" for i in range(a, min(b, len(all_lines)) + 1)]
        return False, "\n".join(chunk)
    if not full and len(raw) > threshold:
        decls = [f"{i + 1}: {ln.strip()}" for i, ln in enumerate(all_lines) if ln.strip().startswith(("pub fn ", "fn "))]
        return False, f"Source outline ({len(all_lines)} lines). Use symbol with a name, lines A:B, or full:true for the file.\n" + "\n".join(decls)
    return False, raw

def run_find(pattern, paths, is_batch):
    hits = []
    files_hit = 0
    rx = re.compile(pattern)
    for p_str in paths:
        lines = Path(p_str).read_text(encoding="utf-8").splitlines()
        matched = [f"{i + 1}: {ln}" for i, ln in enumerate(lines) if rx.search(ln)]
        if matched:
            files_hit += 1
            hits.append(p_str)
            hits.extend(matched)
    total = sum(1 for ln in hits if re.match(r"^\d+: ", ln))
    if total == 0:
        if MODE == "pre_fix":
            return False, ("0 matches in 0 files" if is_batch else "")
        return False, "no matches"
    body = "\n".join(hits)
    summary = f"{total} {'match' if total == 1 else 'matches'} in {files_hit} {'file' if files_hit == 1 else 'files'}"
    if is_batch or MODE == "post_fix":
        return False, f"{body}\n{summary}"
    return False, body

def run_json(args, is_batch):
    if is_batch:
        if MODE == "pre_fix" and "path" not in args:
            return True, "missing field `path`"
        target = args.get("path") or args.get("file")
    else:
        if "file" not in args:
            return True, "Missing argument: file"
        target = args["file"]
    text = Path(target).read_text(encoding="utf-8")
    m = re.search(r'name\s*=\s*"([^"]+)"', text)
    return False, (m.group(1) if m else "")

def handle_call(name, args):
    if name == "bykit_read":
        err, text = run_read(args["path"], args.get("lines"), args.get("full", False))
        return {"content": [{"type": "text", "text": text}], "isError": err}
    if name == "bykit_find":
        err, text = run_find(args["pattern"], args.get("paths", []), is_batch=False)
        return {"content": [{"type": "text", "text": text}], "isError": err}
    if name == "bykit_json":
        err, text = run_json(args, is_batch=False)
        return {"content": [{"type": "text", "text": text}], "isError": err}
    if name == "bykit_batch":
        reqs = args["requests"]
        raw_sizes = []
        for req in reqs:
            if req["cmd"] == "read" and not req.get("lines") and not req.get("full") and Path(req["path"]).is_file():
                raw_sizes.append(len(Path(req["path"]).read_text(encoding="utf-8")))
        threshold = 4000 if len(reqs) > 1 and sum(raw_sizes) > 12000 else 16000
        parts = []
        for idx, req in enumerate(reqs, 1):
            cmd = req["cmd"]
            if cmd == "read":
                err, text = run_read(req["path"], req.get("lines"), req.get("full", False), threshold=threshold)
                target = req["path"]
                if "name" in req:
                    if MODE == "pre_fix":
                        return {"content": [{"type": "text", "text": "invalid batch plan"}], "isError": True}
                    err, text = True, "unknown field name"
            elif cmd == "find":
                err, text = run_find(req["pattern"], req.get("paths", []), is_batch=True)
                target = req["pattern"]
            elif cmd == "json":
                err, text = run_json(req, is_batch=True)
                target = req.get("path") or req.get("file") or ""
            else:
                err, text, target = True, f"unknown cmd {cmd}", ""
            header = f"=== [{idx}] {cmd} {target} ==="
            body = f"error: {text}" if err else text
            parts.append(f"{header}\n{body}" if body else header)
        return {"content": [{"type": "text", "text": "\n".join(parts) + "\n"}], "isError": False}
    return {"content": [{"type": "text", "text": f"Unknown tool {name}"}], "isError": True}

for raw in sys.stdin:
    msg = json.loads(raw)
    if "id" not in msg:
        continue
    method = msg["method"]
    if method == "initialize":
        result = {
            "protocolVersion": msg.get("params", {}).get("protocolVersion", "2025-11-25"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "bykit", "version": f"0.0.0-{MODE}"},
            "instructions": "Only bykit_batch." if BATCH_ONLY else "Use bykit_read or bykit_batch.",
        }
    elif method == "tools/list":
        tools = [t for t in TOOLS if not BATCH_ONLY or t["name"] == "bykit_batch"]
        result = {"tools": tools}
    elif method == "tools/call":
        result = handle_call(msg["params"]["name"], msg["params"].get("arguments", {}))
    else:
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "error": {"code": -32601, "message": "not found"}}) + "\n")
        sys.stdout.flush()
        continue
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}) + "\n")
    sys.stdout.flush()
'''


def make_synthetic_repo(root: Path) -> None:
    src = root / "src"
    src.mkdir(parents=True, exist_ok=True)
    (root / "Cargo.toml").write_text('[package]\nname = "fake-bykit"\nversion = "0.0.0"\n', encoding="utf-8")

    # Preferred 5 files (each >= 25 lines)
    for name in ("main", "batch", "setup", "hook", "mcp"):
        lines = [f"// {name}.rs header line {i}" for i in range(1, 24)]
        if name == "hook":
            lines.append("fn claude_grep_redirect() -> bool { true }")
            lines.append("fn claude_grep_redirect_helper() -> bool { false }")
        else:
            lines.append(f"pub fn run_{name}() -> usize {{ {len(name)} }}")
        (src / f"{name}.rs").write_text("\n".join(lines) + "\n", encoding="utf-8")

    # Additional files up to >= 10 scoped files, including 2 medium files (7,000+ chars each)
    for idx in range(6):
        if idx in (0, 1):
            body = []
            for fn_i in range(1, 25):
                body.append(f"pub fn medium_{idx}_fn_{fn_i}() -> &'static str {{")
                body.append("    " + f'"{"x" * 240}_{idx}_{fn_i}"')
                body.append("}")
            content = "\n".join(body) + "\n"
            assert 4500 <= len(content) <= 15000
        else:
            content = "\n".join(f"// extra_{idx} line {i}" for i in range(1, 26)) + "\n"
        (src / f"extra_{idx}.rs").write_text(content, encoding="utf-8")


class UnitTests(unittest.TestCase):
    def test_strip_find_summary_handles_variable_counts_and_zero_matches(self):
        self.assertEqual(R.strip_find_summary(""), ("", []))
        self.assertEqual(R.strip_find_summary("no matches"), ("", ["no matches"]))
        for summary in ("no matches (0 matches in 0 files)", "no matches (0 files)"):
            self.assertEqual(R.strip_find_summary(summary), ("", [summary]))
        self.assertEqual(R.strip_find_summary("0 matches in 0 files"), ("", ["0 matches in 0 files"]))
        self.assertEqual(R.strip_find_summary("0 files"), ("", ["0 files"]))
        self.assertEqual(
            R.strip_find_summary("src/a.rs\n10: fn foo()\n1 match in 1 file"),
            ("src/a.rs\n10: fn foo()", ["1 match in 1 file"]),
        )
        self.assertEqual(
            R.strip_find_summary("src/a.rs\n10: fn foo()\nsrc/b.rs\n20: fn foo()\n7 matches in 3 files"),
            ("src/a.rs\n10: fn foo()\nsrc/b.rs\n20: fn foo()", ["7 matches in 3 files"]),
        )
        self.assertEqual(
            R.strip_find_summary("src/a.rs\nsrc/b.rs\n2 files"),
            ("src/a.rs\nsrc/b.rs", ["2 files"]),
        )
        self.assertEqual(
            R.strip_find_summary("no matches\n0 matches in 0 files"),
            ("", ["no matches", "0 matches in 0 files"]),
        )

    def test_batch_item_args_maps_json_file_to_path_without_mutating_direct(self):
        call = R.direct("json", file="Cargo.toml", query="package.name")
        item = R.batch_item_args(call)
        self.assertEqual(item, {"cmd": "json", "path": "Cargo.toml", "query": "package.name"})
        self.assertEqual(call["arguments"], {"file": "Cargo.toml", "query": "package.name"})

    def test_percentile_and_cache_disabled(self):
        self.assertEqual(R.percentile([5.0], 95), 5.0)
        self.assertAlmostEqual(R.percentile([1.0, 2.0], 95), 1.95)
        self.assertAlmostEqual(R.percentile([float(i) for i in range(1, 21)], 95), 19.05)
        self.assertFalse(R.cache_disabled({}))
        self.assertFalse(R.cache_disabled({"BYKIT_NO_CACHE": "0"}))
        for val in ("1", "true", "TRUE", "yes", " on "):
            self.assertTrue(R.cache_disabled({"BYKIT_NO_CACHE": val}))

    def test_compare_pair_never_counts_shorter_outlined_batch_as_savings(self):
        plan = [R.direct("read", path="src/a.rs"), R.direct("read", path="src/b.rs")]
        direct_res = [
            R.CallResult("fn a1() {}\nfn a2() {}\n" * 50, False),
            R.CallResult("fn b1() {}\nfn b2() {}\n" * 50, False),
        ]
        batch_text = (
            "=== [1] read src/a.rs ===\n"
            "Source outline (100 lines). Use symbol with a name, lines A:B, or full:true for the file.\n"
            "1: fn a1()\n"
            "=== [2] read src/b.rs ===\n"
            "Source outline (100 lines). Use symbol with a name, lines A:B, or full:true for the file.\n"
            "1: fn b1()\n"
        )
        comp = R.compare_pair(
            direct_case="unscoped_direct",
            batch_case="unscoped_batch",
            kind="unscoped_reads",
            direct_plan=plan,
            direct_results=direct_res,
            batch_results=[R.CallResult(batch_text, False)],
            direct_row={"tokens": 2000},
            batch_row={"tokens": 300},
            mode="unscoped",
            expected_equivalent=False,
        )
        self.assertFalse(comp["equivalent"])
        self.assertFalse(comp["comparable"])
        self.assertTrue(comp["outline_difference"])
        self.assertEqual(comp["direct_outlined"], 0)
        self.assertEqual(comp["batch_outlined"], 2)
        self.assertIsNone(comp["token_delta"])
        self.assertIsNone(comp["token_savings"])
        self.assertIsNone(comp["token_savings_pct"])
        self.assertIn("not counted as savings", comp["note"])

    def test_compare_pair_full_rejects_unexpected_outline(self):
        plan = [R.direct("read", path="src/a.rs", full=True)]
        outline = "Source outline (200 lines). Use symbol with a name, lines A:B, or full:true for the file.\n1: fn a()"
        with self.assertRaisesRegex(RuntimeError, "full:true returned an auto-outline"):
            R.compare_pair(
                direct_case="full_direct",
                batch_case="full_batch",
                kind="full_reads",
                direct_plan=plan,
                direct_results=[R.CallResult(outline, False)],
                batch_results=[R.CallResult(f"=== [1] read src/a.rs ===\n{outline}\n", False)],
                direct_row={"tokens": 50},
                batch_row={"tokens": 60},
                mode="full",
                expected_equivalent=True,
            )

    def test_compare_pair_variable_multi_match_find_and_non_match_variants(self):
        # Multi-match find with different summary presence
        find_plan = [R.direct("find", pattern="fn foo", paths=["src"])]
        comp = R.compare_pair(
            direct_case="mixed_direct",
            batch_case="mixed_batch",
            kind="mixed",
            direct_plan=find_plan,
            direct_results=[R.CallResult("src/a.rs\n1: fn foo()\nsrc/b.rs\n2: fn foo()", False)],
            batch_results=[R.CallResult("=== [1] find fn foo ===\nsrc/a.rs\n1: fn foo()\nsrc/b.rs\n2: fn foo()\n2 matches in 2 files\n", False)],
            direct_row={"tokens": 40},
            batch_row={"tokens": 55},
            mode="content",
            expected_equivalent=True,
        )
        self.assertTrue(comp["equivalent"])
        self.assertEqual(comp["token_delta"], 15)
        self.assertEqual(comp["format_differences"], ["find_summary_format"])

        # Pre-fix non-match: direct "", batch "0 matches in 0 files"
        nm_comp = R.compare_pair(
            direct_case="non_match_direct",
            batch_case="non_match_batch",
            kind="non_match",
            direct_plan=find_plan,
            direct_results=[R.CallResult("", False)],
            batch_results=[R.CallResult("=== [1] find fn foo ===\n0 matches in 0 files\n", False)],
            direct_row={"tokens": 20},
            batch_row={"tokens": 45},
            mode="non_match",
            expected_equivalent=True,
        )
        self.assertTrue(nm_comp["equivalent"])
        self.assertEqual(nm_comp["token_delta"], 25)

        # Post-fix non-match: both return "no matches"
        nm_new = R.compare_pair(
            direct_case="non_match_direct",
            batch_case="non_match_batch",
            kind="non_match",
            direct_plan=find_plan,
            direct_results=[R.CallResult("no matches", False)],
            batch_results=[R.CallResult("=== [1] find fn foo ===\nno matches\n", False)],
            direct_row={"tokens": 22},
            batch_row={"tokens": 42},
            mode="non_match",
            expected_equivalent=True,
        )
        self.assertTrue(nm_new["equivalent"])
        self.assertEqual(nm_new["format_differences"], [])

        # Unexpected actual match in non_match mode must fail
        with self.assertRaisesRegex(RuntimeError, "expected zero matches"):
            R.compare_pair(
                direct_case="non_match_direct",
                batch_case="non_match_batch",
                kind="non_match",
                direct_plan=find_plan,
                direct_results=[R.CallResult("src/a.rs\n1: fn foo()", False)],
                batch_results=[R.CallResult("=== [1] find fn foo ===\nsrc/a.rs\n1: fn foo()\n1 match in 1 file\n", False)],
                direct_row={"tokens": 30},
                batch_row={"tokens": 50},
                mode="non_match",
                expected_equivalent=True,
            )

    def test_compare_pair_error_transport_and_message_equivalence(self):
        err_plan = [R.direct("read", path="src/missing.rs")]
        comp = R.compare_pair(
            direct_case="error_direct",
            batch_case="error_batch",
            kind="error",
            direct_plan=err_plan,
            direct_results=[R.CallResult("cannot read src/missing.rs", True)],
            batch_results=[R.CallResult("=== [1] read src/missing.rs ===\nerror: cannot read src/missing.rs\n", False)],
            direct_row={"tokens": 50},
            batch_row={"tokens": 70},
            mode="error",
            expected_equivalent=True,
        )
        self.assertTrue(comp["equivalent"])
        self.assertTrue(comp["direct_mcp_is_error"])
        self.assertFalse(comp["batch_mcp_is_error"])
        self.assertEqual(comp["format_differences"], ["batch_inline_error_vs_mcp_is_error"])

        # Mismatched error message must fail
        with self.assertRaisesRegex(RuntimeError, "error text differs"):
            R.compare_pair(
                direct_case="error_direct",
                batch_case="error_batch",
                kind="error",
                direct_plan=err_plan,
                direct_results=[R.CallResult("cannot read src/missing.rs", True)],
                batch_results=[R.CallResult("=== [1] read src/missing.rs ===\nerror: permission denied\n", False)],
                direct_row={"tokens": 50},
                batch_row={"tokens": 70},
                mode="error",
                expected_equivalent=True,
            )

    def test_sample_repo_files_skips_invalid_utf8_and_avoids_existing_missing_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_synthetic_repo(root)
            (root / "src" / "broken_utf8.rs").write_bytes(b"\xff\xfe\xfd\n")
            (root / R.MISSING_FILE_BASE).write_text("// already exists\n", encoding="utf-8")

            samples = R.sample_repo_files(root)
            self.assertEqual(samples["scoped"][:5], list(R.PREFERRED_SCOPED))
            self.assertEqual(len(samples["scoped"]), 10)
            self.assertNotIn("src/broken_utf8.rs", samples["scoped"])
            self.assertNotEqual(samples["missing_file"], R.MISSING_FILE_BASE)
            self.assertFalse((root / samples["missing_file"]).exists())
            self.assertEqual([f["path"] for f in samples["unscoped"]], ["src/extra_0.rs", "src/extra_1.rs"])

    def test_write_json_durable_writes_and_replaces_without_leftover_tmp(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "nested" / "report.json"
            R.write_json_durable(out, {"a": 1})
            self.assertEqual(json.loads(out.read_text(encoding="utf-8")), {"a": 1})
            R.write_json_durable(out, {"a": 2})
            self.assertEqual(json.loads(out.read_text(encoding="utf-8")), {"a": 2})
            self.assertEqual([p.name for p in out.parent.iterdir()], ["report.json"])


class IntegrationTests(unittest.TestCase):
    def _run_with_fake_server(self, mode: str, extra_cli: list[str] | None = None) -> tuple[dict, Path]:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name) / "repo"
        make_synthetic_repo(root)

        server_py = Path(tmp.name) / "fake_bykit.py"
        server_py.write_text(FAKE_SERVER_SOURCE, encoding="utf-8")

        real_popen = R.subprocess.Popen

        def fake_popen(cmd, *args, **kwargs):
            # Rewrite [binary, "mcp", ...] -> [sys.executable, fake_bykit.py, "mcp", ...]
            rewritten = [sys.executable, str(server_py), *cmd[1:]]
            env = dict(kwargs.get("env") or os.environ)
            env["FAKE_MCP_MODE"] = mode
            kwargs["env"] = env
            return real_popen(rewritten, *args, **kwargs)

        out_path = Path(tmp.name) / "out" / f"routing-{mode}.json"
        argv = [str(server_py), "--rounds", "2", "--repo-root", str(root), "--output", str(out_path)]
        if extra_cli:
            argv.extend(extra_cli)
        buf = io.StringIO()
        with patch.object(R.subprocess, "Popen", side_effect=fake_popen):
            with contextlib.redirect_stdout(buf):
                rc = R.main(argv)
        self.assertEqual(rc, 0)
        stdout_report = json.loads(buf.getvalue())
        disk_report = json.loads(out_path.read_text(encoding="utf-8"))
        self.assertEqual(stdout_report, disk_report)
        return stdout_report, out_path

    def test_end_to_end_pre_fix_and_post_fix_servers(self):
        for mode in ("pre_fix", "post_fix"):
            with self.subTest(mode=mode):
                report, _ = self._run_with_fake_server(mode)
                self.assertEqual(report["version"], f"0.0.0-{mode}")
                self.assertEqual(report["rounds"], 2)
                self.assertEqual(report["misplaced_field_preserves_siblings"], mode == "post_fix")
                self.assertEqual(report["metadata_tokens"], report["metadata"]["full"]["tokens"])
                self.assertEqual(report["metadata"]["full"]["tools"], 4)
                self.assertEqual(report["metadata"]["batch_only"]["tools"], 1)
                self.assertGreater(report["metadata"]["batch_only_savings_tokens"], 0)
                self.assertFalse(report["equivalent"])
                partial = report["comparisons"]["partial_error_batch"]
                self.assertTrue(partial["equivalent"])
                self.assertEqual(partial["batch_errors"], 1)
                self.assertEqual(partial["direct_errors"], 1)
                self.assertEqual(report["non_equivalent_comparisons"], ["unscoped_batch"])
                self.assertTrue(report["scope"]["timings_local_only"])
                self.assertEqual(report["cache"]["bykit_file_cache"], "enabled")

                # Existing cases preserved + new cases present with median_ms and p95_ms
                for case_name in (
                    "one_read",
                    "one_batch",
                    "two_reads",
                    "one_batch_of_two",
                    "five_reads",
                    "five_single_batches",
                    "one_batch_of_five",
                    "larger_reads",
                    "one_batch_of_larger",
                    "mixed_direct",
                    "mixed_batch",
                    "non_match_direct",
                    "non_match_batch",
                    "error_direct",
                    "error_batch",
                    "unscoped_direct",
                    "unscoped_batch",
                    "full_direct",
                    "full_batch",
                ):
                    row = report["cases"][case_name]
                    for key in ("calls", "sent", "received", "tokens", "median_ms", "p95_ms"):
                        self.assertIn(key, row, f"{case_name} missing {key}")

                # Unscoped auto-outline difference is flagged and NEVER counted as savings
                unscoped = report["comparisons"]["unscoped_batch"]
                self.assertFalse(unscoped["equivalent"])
                self.assertTrue(unscoped["outline_difference"])
                self.assertEqual(unscoped["direct_outlined"], 0)
                self.assertEqual(unscoped["batch_outlined"], 2)
                self.assertIsNone(unscoped["token_savings"])
                self.assertIsNone(unscoped["token_delta"])

                # Explicit full:true is equivalent and comparable
                full = report["comparisons"]["full_batch"]
                self.assertTrue(full["equivalent"])
                self.assertFalse(full["outline_difference"])
                self.assertIsNotNone(full["token_delta"])

    def test_no_cache_flag_sets_env_and_reports_disabled(self):
        report, _ = self._run_with_fake_server("post_fix", extra_cli=["--no-cache"])
        self.assertEqual(report["cache"]["bykit_file_cache"], "disabled")
        self.assertEqual(report["cache"]["env_bykit_no_cache"], "1")


if __name__ == "__main__":
    unittest.main()
