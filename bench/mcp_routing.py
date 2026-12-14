"""Compare equivalent MCP calls on one warm stdio connection, without a model.

Run from the repository root with:
  python bench/mcp_routing.py path/to/bykit [--rounds 35] [--output report.json]

Counts compact tool names/arguments and returned text, plus full vs --batch-only
serialized metadata. Excludes host messages, reasoning, transport envelopes and
provider-specific billing. Warm timings are local-only.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
from itertools import combinations
import json
import math
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile
import time

from tokens import LABEL, count

PROTOCOL_VERSION = "2025-11-25"
CLIENT_INFO = {"name": "routing-bench", "version": "1"}

PREFERRED_SCOPED = (
    "src/main.rs",
    "src/batch.rs",
    "src/setup.rs",
    "src/hook.rs",
    "src/mcp.rs",
)
LARGER_READ_COUNT = 10
SCOPED_LINES = "1:20"
MIN_SCOPED_LINES = 20

# Exercise auto-outlining on medium files. Two items can share 16,000 chars
# before compaction kicks in, while three or more share 12,000.
UNSCOPED_MIN_CHARS = 4_500
UNSCOPED_MAX_CHARS = 15_000
UNSCOPED_TARGET_TOTAL = 14_000
UNSCOPED_MAX_FILES = 4

NON_MATCH_PATTERN = "bykit_routing_bench_nonexistent_token_9f3a"
MISSING_FILE_BASE = "src/__bykit_routing_bench_missing_file__.rs"

BATCH_HEADER_RE = re.compile(r"(?m)^=== \[(\d+)\] ([a-z]+)(?: (.*?))? ===(?:\r?\n|$)")
FIND_SUMMARY_RE = re.compile(
    r"^(?:\d+ match(?:es)? in \d+ files?|\d+ files?|no matches(?: \(0 matches in 0 files\)| \(0 files\))?)$"
)
AUTO_OUTLINE_RE = re.compile(r"^Source outline \(\d+ lines\)\.")
RUST_DECL_RE = re.compile(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:fn|struct|enum|trait|impl)\s+\w+")
RUST_FN_RE = re.compile(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")


@dataclass(frozen=True)
class CallResult:
    text: str
    is_error: bool


@dataclass(frozen=True)
class BatchItem:
    index: int
    cmd: str
    target: str
    body: str
    call_is_error: bool


@dataclass(frozen=True)
class SourceFile:
    path: str
    chars: int
    lines: int
    decls: int


def encode(obj) -> str:
    return json.dumps(obj, separators=(",", ":"), ensure_ascii=False)


def direct(cmd: str, **args) -> dict:
    return {"name": "bykit_" + cmd, "arguments": args}


def batch_item_args(call: dict) -> dict:
    cmd = call["name"].removeprefix("bykit_")
    args = dict(call["arguments"])
    # Standalone bykit_json takes `file`; pre-fix batches only accept `path`
    # while newer batches accept both `path` and `file`.
    if cmd == "json" and "file" in args and "path" not in args:
        args["path"] = args.pop("file")
    return {"cmd": cmd, **args}


def batch(calls: list[dict]) -> dict:
    return direct("batch", requests=[batch_item_args(call) for call in calls])


def percentile(values: list[float], p: float) -> float:
    if not values:
        raise ValueError("percentile requires at least one sample")
    ordered = sorted(values)
    if len(ordered) == 1:
        return ordered[0]
    rank = (p / 100.0) * (len(ordered) - 1)
    lo = math.floor(rank)
    hi = math.ceil(rank)
    if lo == hi:
        return ordered[lo]
    return ordered[lo] + (ordered[hi] - ordered[lo]) * (rank - lo)


def cache_disabled(env: dict[str, str]) -> bool:
    raw = env.get("BYKIT_NO_CACHE")
    return raw is not None and raw.strip().lower() in {"1", "true", "yes", "on"}


def discover_source_files(repo_root: Path) -> list[SourceFile]:
    root_real = repo_root.resolve()
    src_dir = repo_root / "src"
    if not src_dir.is_dir() or src_dir.is_symlink():
        raise RuntimeError(f"Expected real source directory at {src_dir}")

    found: list[SourceFile] = []
    for dirpath, dirnames, filenames in os.walk(src_dir, followlinks=False):
        dirnames[:] = sorted(
            d for d in dirnames if not (Path(dirpath) / d).is_symlink()
        )
        for filename in sorted(filenames):
            if not filename.endswith(".rs"):
                continue
            full_path = Path(dirpath) / filename
            if full_path.is_symlink() or not full_path.is_file():
                continue
            try:
                resolved = full_path.resolve(strict=True)
                rel = resolved.relative_to(root_real).as_posix()
                text = resolved.read_text(encoding="utf-8")
            except (OSError, ValueError, UnicodeDecodeError):
                continue
            if not text:
                continue
            found.append(
                SourceFile(
                    path=rel,
                    chars=len(text),
                    lines=len(text.splitlines()),
                    decls=len(RUST_DECL_RE.findall(text)),
                )
            )
    return found


def choose_missing_path(repo_root: Path) -> str:
    candidate = MISSING_FILE_BASE
    suffix = 0
    while (repo_root / candidate).exists():
        suffix += 1
        candidate = f"src/__bykit_routing_bench_missing_file_{suffix}__.rs"
    return candidate


def sample_repo_files(repo_root: Path, larger_count: int = LARGER_READ_COUNT) -> dict:
    discovered = discover_source_files(repo_root)
    by_path = {item.path: item for item in discovered}

    scoped: list[str] = []
    for rel in PREFERRED_SCOPED:
        info = by_path.get(rel)
        if info and info.lines >= MIN_SCOPED_LINES:
            scoped.append(rel)
    for item in discovered:
        if len(scoped) >= larger_count:
            break
        if item.lines >= MIN_SCOPED_LINES and item.path not in scoped:
            scoped.append(item.path)
    if len(scoped) < 5:
        raise RuntimeError(
            f"Need at least 5 real repo .rs files with >={MIN_SCOPED_LINES} lines under src/ (found {len(scoped)})"
        )

    medium = [
        item
        for item in discovered
        if UNSCOPED_MIN_CHARS <= item.chars <= UNSCOPED_MAX_CHARS and item.decls >= 2
    ]
    unscoped: list[SourceFile] = []
    total_chars = 0
    for item in medium:
        unscoped.append(item)
        total_chars += item.chars
        if len(unscoped) >= 2 and total_chars >= UNSCOPED_TARGET_TOTAL:
            break
        if len(unscoped) >= UNSCOPED_MAX_FILES:
            break
    if len(unscoped) < 2:
        fallback = sorted(discovered, key=lambda item: (-item.chars, item.path))
        unscoped = fallback[: min(3, len(fallback))]

    # Cross both compaction thresholds with real sources when available.
    groups = {}
    pair = next((pair for pair in combinations(medium, 2)
                 if 12_000 < sum(item.chars for item in pair) <= 16_000), None)
    if pair and list(pair) != unscoped:
        groups["fitting_pair"] = [item.path for item in pair]
    if len(medium) >= 3 and medium[:3] != unscoped:
        groups["bulk_three"] = [item.path for item in medium[:3]]

    mixed_find_path = "src/hook.rs"
    mixed_find_pattern = "fn claude_grep_redirect"
    hook_file = repo_root / mixed_find_path
    if not (
        hook_file.is_file()
        and not hook_file.is_symlink()
        and mixed_find_pattern in hook_file.read_text(encoding="utf-8", errors="ignore")
    ):
        mixed_find_path = scoped[min(3, len(scoped) - 1)]
        sample_text = (repo_root / mixed_find_path).read_text(encoding="utf-8")
        match = RUST_FN_RE.search(sample_text)
        mixed_find_pattern = f"fn {match.group(1)}" if match else "fn "

    json_file = "Cargo.toml"
    json_query = "package.name"
    cargo_path = repo_root / json_file
    if not cargo_path.is_file() or cargo_path.is_symlink():
        raise RuntimeError(f"Expected {cargo_path} for mixed json query")

    return {
        "scoped": scoped,
        "groups": groups,
        "unscoped": [
            {"path": item.path, "chars": item.chars, "lines": item.lines}
            for item in unscoped
        ],
        "mixed_find": {"path": mixed_find_path, "pattern": mixed_find_pattern},
        "json": {"file": json_file, "query": json_query},
        "missing_file": choose_missing_path(repo_root),
    }


def parse_batch_items(results: list[CallResult]) -> list[BatchItem]:
    items: list[BatchItem] = []
    for result in results:
        matches = list(BATCH_HEADER_RE.finditer(result.text))
        if not matches:
            if result.is_error:
                items.append(
                    BatchItem(
                        index=1,
                        cmd="error",
                        target="",
                        body=result.text.strip(),
                        call_is_error=True,
                    )
                )
                continue
            raise RuntimeError(f"Missing batch item header in response: {result.text!r}")
        for pos, match in enumerate(matches):
            idx = int(match.group(1))
            if idx != pos + 1:
                raise RuntimeError(f"Non-sequential batch item index {idx} (expected {pos + 1})")
            body_start = match.end()
            body_end = matches[pos + 1].start() if pos + 1 < len(matches) else len(result.text)
            items.append(
                BatchItem(
                    index=idx,
                    cmd=match.group(2),
                    target=(match.group(3) or "").strip(),
                    body=result.text[body_start:body_end].strip(),
                    call_is_error=result.is_error,
                )
            )
    return items


def strip_find_summary(text: str) -> tuple[str, list[str]]:
    lines = text.strip().splitlines()
    stripped: list[str] = []
    while lines and FIND_SUMMARY_RE.match(lines[-1].strip()):
        stripped.append(lines.pop().strip())
    stripped.reverse()
    return "\n".join(lines).strip(), stripped


def is_auto_outline(text: str) -> bool:
    return bool(AUTO_OUTLINE_RE.match(text.lstrip()))


def extract_error(text: str, is_error: bool, is_batch: bool) -> tuple[bool, str]:
    stripped = text.strip()
    if is_error:
        return True, stripped.removeprefix("error: ").strip() if is_batch else stripped
    if is_batch and stripped.startswith("error: "):
        return True, stripped.removeprefix("error: ").strip()
    return False, stripped


def compare_pair(
    *,
    direct_case: str,
    batch_case: str,
    kind: str,
    direct_plan: list[dict],
    direct_results: list[CallResult],
    batch_results: list[CallResult],
    direct_row: dict,
    batch_row: dict,
    mode: str,
    expected_equivalent: bool,
) -> dict:
    batch_items = parse_batch_items(batch_results)
    if len(batch_items) != len(direct_results) or len(direct_plan) != len(direct_results):
        raise RuntimeError(
            f"Item count mismatch for {batch_case} ({len(batch_items)}) vs {direct_case} ({len(direct_results)})"
        )

    direct_outlined = 0
    batch_outlined = 0
    outline_difference = False
    format_differences: list[str] = []
    mismatches: list[str] = []
    direct_error_count = 0
    batch_error_count = 0

    for idx, (call, d_res, b_item) in enumerate(zip(direct_plan, direct_results, batch_items), 1):
        cmd = call["name"].removeprefix("bykit_")
        d_err, d_body = extract_error(d_res.text, d_res.is_error, is_batch=False)
        b_err, b_body = extract_error(b_item.body, b_item.call_is_error, is_batch=True)
        direct_error_count += int(d_err)
        batch_error_count += int(b_err)

        if mode == "error" or (mode == "partial_error" and idx == 2):
            if not (d_err and b_err):
                mismatches.append(f"item {idx}: expected errors on both sides (direct={d_err}, batch={b_err})")
                continue
            if d_res.is_error != b_item.call_is_error and "batch_inline_error_vs_mcp_is_error" not in format_differences:
                format_differences.append("batch_inline_error_vs_mcp_is_error")
            if not d_body or d_body != b_body:
                mismatches.append(f"item {idx}: error text differs")
            continue

        if d_err or b_err:
            mismatches.append(f"item {idx}: unexpected error (direct={d_err}, batch={b_err})")
            continue

        if cmd == "read":
            d_out = is_auto_outline(d_body)
            b_out = is_auto_outline(b_body)
            direct_outlined += int(d_out)
            batch_outlined += int(b_out)
            if d_out != b_out:
                outline_difference = True
                mismatches.append(
                    f"item {idx}: outline difference (direct_outlined={d_out}, batch_outlined={b_out})"
                )
                continue
            if mode == "full" and (d_out or b_out):
                mismatches.append(f"item {idx}: full:true returned an auto-outline")
                continue

        if cmd == "find":
            d_sub, d_sum = strip_find_summary(d_body)
            b_sub, b_sum = strip_find_summary(b_body)
            if d_sum != b_sum and "find_summary_format" not in format_differences:
                format_differences.append("find_summary_format")
        else:
            d_sub, b_sub = d_body, b_body

        if mode == "non_match":
            positive_count = any(re.match(r"[1-9]", summary) for summary in d_sum + b_sum)
            if d_sub or b_sub or positive_count:
                mismatches.append(f"item {idx}: expected zero matches, got substantive output")
        else:
            if not d_sub or not b_sub:
                mismatches.append(f"item {idx}: empty substantive output")
            elif d_sub != b_sub:
                mismatches.append(f"item {idx}: substantive payload differs")

    equivalent = not mismatches
    if expected_equivalent and not equivalent:
        raise RuntimeError(
            f"Different payloads for {batch_case} and {direct_case}: {'; '.join(mismatches)}"
        )

    comparison = {
        "direct_case": direct_case,
        "batch_case": batch_case,
        "kind": kind,
        "items": len(direct_plan),
        "expected_equivalent": expected_equivalent,
        "equivalent": equivalent,
        "comparable": equivalent,
        "outline_difference": outline_difference,
        "direct_outlined": direct_outlined,
        "batch_outlined": batch_outlined,
        "direct_tokens": direct_row["tokens"],
        "batch_tokens": batch_row["tokens"],
        # Never count a shorter non-equivalent output (such as an auto-outline) as savings.
        "token_delta": (batch_row["tokens"] - direct_row["tokens"]) if equivalent else None,
        "token_savings": (direct_row["tokens"] - batch_row["tokens"]) if equivalent else None,
        "token_savings_pct": (
            round((direct_row["tokens"] - batch_row["tokens"]) / direct_row["tokens"] * 100.0, 2)
            if equivalent and direct_row["tokens"] > 0
            else None
        ),
        "format_differences": format_differences,
    }
    if mode in ("error", "partial_error"):
        comparison["direct_mcp_is_error"] = any(r.is_error for r in direct_results)
        comparison["batch_mcp_is_error"] = any(r.is_error for r in batch_results)
        comparison["direct_errors"] = direct_error_count
        comparison["batch_errors"] = batch_error_count
    if not equivalent:
        if outline_difference:
            comparison["note"] = (
                f"Non-equivalent: direct outlined {direct_outlined}/{len(direct_plan)} vs "
                f"batch outlined {batch_outlined}/{len(direct_plan)}; shorter output is not counted as savings."
            )
        else:
            comparison["note"] = (
                f"Non-equivalent ({'; '.join(mismatches)}); token delta is not counted as savings."
            )
    return comparison


class McpServer:
    def __init__(self, binary: Path, repo_root: Path, env: dict[str, str], extra_args: tuple[str, ...] = ()):
        self.binary = binary
        self.repo_root = repo_root
        self.env = env
        self.extra_args = extra_args
        self.process: subprocess.Popen[str] | None = None
        self.serial = 0

    def __enter__(self) -> McpServer:
        self.process = subprocess.Popen(
            [str(self.binary), "mcp", *self.extra_args],
            cwd=self.repo_root,
            env=self.env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        assert self.process is not None
        try:
            if self.process.stdin and not self.process.stdin.closed:
                self.process.stdin.close()
            try:
                code = self.process.wait(timeout=10)
            except BaseException:
                self.process.kill()
                self.process.wait(timeout=5)
                raise
            if exc_type is None and code != 0:
                raise RuntimeError(f"MCP server exited with code {code}")
        finally:
            if self.process.stdout and not self.process.stdout.closed:
                self.process.stdout.close()

    def rpc(self, method: str, params: dict, *, allow_tool_error: bool = False) -> dict:
        assert self.process is not None and self.process.stdin and self.process.stdout
        self.serial += 1
        msg = {"jsonrpc": "2.0", "id": self.serial, "method": method, "params": params}
        self.process.stdin.write(encode(msg) + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError(f"MCP server closed stdout waiting for reply to {method}")
        reply = json.loads(line)
        if reply.get("id") != self.serial or "error" in reply:
            raise RuntimeError(reply)
        result = reply["result"]
        if result.get("isError") and not allow_tool_error:
            raise RuntimeError(reply)
        return result

    def notify(self, method: str) -> None:
        assert self.process is not None and self.process.stdin
        self.process.stdin.write(encode({"jsonrpc": "2.0", "method": method}) + "\n")
        self.process.stdin.flush()

    def initialize(self) -> tuple[dict, dict]:
        init = self.rpc(
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": CLIENT_INFO,
            },
        )
        self.notify("notifications/initialized")
        listing = self.rpc("tools/list", {})
        return init, listing

    def call_plan(self, plan: list[dict], *, allow_tool_error: bool = False) -> list[CallResult]:
        out: list[CallResult] = []
        for call in plan:
            result = self.rpc("tools/call", call, allow_tool_error=allow_tool_error)
            content = result.get("content") or []
            text = content[0]["text"] if content else ""
            out.append(CallResult(text=text, is_error=bool(result.get("isError", False))))
        return out


def summarize_metadata(init: dict, listing: dict) -> dict:
    serialized = encode([init, listing])
    return {
        "tools": len(listing["tools"]),
        "bytes": len(serialized.encode("utf-8")),
        "tokens": count(serialized),
    }


def build_cases(samples: dict) -> tuple[dict[str, list[dict]], dict[str, bool], list[tuple[str, str, str, str, bool]]]:
    reads = [direct("read", path=path, lines=SCOPED_LINES) for path in samples["scoped"]]
    mixed_direct = [
        reads[0],
        direct("find", pattern=samples["mixed_find"]["pattern"], paths=[samples["mixed_find"]["path"]]),
        direct("json", file=samples["json"]["file"], query=samples["json"]["query"]),
    ]
    non_match_call = direct("find", pattern=NON_MATCH_PATTERN, paths=[samples["scoped"][0]])
    error_call = direct("read", path=samples["missing_file"])
    unscoped_calls = [direct("read", path=item["path"]) for item in samples["unscoped"]]
    full_calls = [direct("read", path=item["path"], full=True) for item in samples["unscoped"]]

    cases = {
        "one_read": reads[:1],
        "one_batch": [batch(reads[:1])],
        "two_reads": reads[:2],
        "one_batch_of_two": [batch(reads[:2])],
        "five_reads": reads[:5],
        "five_single_batches": [batch([call]) for call in reads[:5]],
        "one_batch_of_five": [batch(reads[:5])],
        "larger_reads": reads,
        "one_batch_of_larger": [batch(reads)],
        "mixed_direct": mixed_direct,
        "mixed_batch": [batch(mixed_direct)],
        "non_match_direct": [non_match_call],
        "non_match_batch": [batch([non_match_call])],
        "error_direct": [error_call],
        "error_batch": [batch([error_call])],
        "partial_error_direct": [reads[0], error_call, reads[1]],
        "partial_error_batch": [batch([reads[0], error_call, reads[1]])],
        "unscoped_direct": unscoped_calls,
        "unscoped_batch": [batch(unscoped_calls)],
        "full_direct": full_calls,
        "full_batch": [batch(full_calls)],
    }
    allow_errors = {name: "error" in name for name in cases}
    pairs = [
        ("one_read", "one_batch", "scoped_reads", "content", True),
        ("two_reads", "one_batch_of_two", "scoped_reads", "content", True),
        ("five_reads", "five_single_batches", "scoped_reads", "content", True),
        ("five_reads", "one_batch_of_five", "scoped_reads", "content", True),
        ("larger_reads", "one_batch_of_larger", "scoped_reads", "content", True),
        ("mixed_direct", "mixed_batch", "mixed", "content", True),
        ("non_match_direct", "non_match_batch", "non_match", "non_match", True),
        ("error_direct", "error_batch", "error", "error", True),
        ("partial_error_direct", "partial_error_batch", "partial_error", "partial_error", True),
        ("unscoped_direct", "unscoped_batch", "unscoped_reads", "unscoped", False),
        ("full_direct", "full_batch", "full_reads", "full", True),
    ]
    for group, paths in samples["groups"].items():
        calls = [direct("read", path=path) for path in paths]
        left, right = group + "_direct", group + "_batch"
        cases[left], cases[right] = calls, [batch(calls)]
        allow_errors[left] = allow_errors[right] = False
        pairs.append((left, right, group, "unscoped", False))
    return cases, allow_errors, pairs


def measure(
    binary: Path,
    rounds: int,
    *,
    repo_root: Path | None = None,
    no_cache: bool = False,
) -> dict:
    root = (repo_root or Path(__file__).resolve().parents[1]).resolve()
    binary = Path(shutil.which(str(binary)) or binary).resolve()
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    env = {**os.environ, "BYKIT_STATS": "off", "BYKIT_NO_AUTO_REFRESH": "1"}
    env.pop("BYKIT_CWD", None)
    if no_cache:
        env["BYKIT_NO_CACHE"] = "1"
    samples = sample_repo_files(root)
    cases, allow_errors, pairs = build_cases(samples)

    with McpServer(binary, root, env, extra_args=("--batch-only",)) as batch_only_server:
        bo_init, bo_listing = batch_only_server.initialize()
        if len(bo_listing["tools"]) != 1 or bo_listing["tools"][0]["name"] != "bykit_batch":
            raise RuntimeError(f"Expected only bykit_batch in --batch-only mode: {bo_listing}")
        batch_only_meta = summarize_metadata(bo_init, bo_listing)

    with McpServer(binary, root, env) as server:
        init, listing = server.initialize()
        full_meta = summarize_metadata(init, listing)

        results = {
            name: server.call_plan(plan, allow_tool_error=allow_errors[name])
            for name, plan in cases.items()
        }

        # A recognized field on the wrong command should not lose other reads.
        # Keep this protocol check out of timings and cost comparisons.
        first, second = cases["two_reads"]
        wrong = direct("read", path=samples["scoped"][0], lines=SCOPED_LINES, name="misplaced")
        failure = server.call_plan([batch([first, wrong, second])], allow_tool_error=True)
        items = [] if failure[0].is_error else parse_batch_items(failure)
        isolated = (len(items) == 3 and items[1].body.startswith("error:")
                    and all(items[i * 2].body.strip() == result.text.strip()
                            for i, result in enumerate(results["two_reads"])))

        token_rows = {}
        for name, plan in cases.items():
            sent = sum(count(encode(call)) for call in plan)
            received = sum(count(item.text) for item in results[name])
            token_rows[name] = {
                "calls": len(plan),
                "sent": sent,
                "received": received,
                "tokens": sent + received,
            }

        comparisons = {}
        for direct_case, batch_case, kind, mode, expected_eq in pairs:
            comparisons[batch_case] = compare_pair(
                direct_case=direct_case,
                batch_case=batch_case,
                kind=kind,
                direct_plan=cases[direct_case],
                direct_results=results[direct_case],
                batch_results=results[batch_case],
                direct_row=token_rows[direct_case],
                batch_row=token_rows[batch_case],
                mode=mode,
                expected_equivalent=expected_eq,
            )

        elapsed = {name: [] for name in cases}
        names = list(cases)
        for i in range(rounds):
            start = i % len(names)
            for name in names[start:] + names[:start]:
                before = time.perf_counter_ns()
                output = server.call_plan(cases[name], allow_tool_error=allow_errors[name])
                elapsed[name].append((time.perf_counter_ns() - before) / 1e6)
                if output != results[name]:
                    raise RuntimeError(f"Unstable output for {name}")

    rows = {
        name: {
            **token_rows[name],
            "median_ms": round(median(elapsed[name]), 3),
            "p95_ms": round(percentile(elapsed[name], 95), 3),
        }
        for name in cases
    }

    metadata = {
        "full": full_meta,
        "batch_only": batch_only_meta,
        "batch_only_savings_tokens": full_meta["tokens"] - batch_only_meta["tokens"],
        "batch_only_savings_bytes": full_meta["bytes"] - batch_only_meta["bytes"],
    }
    non_equivalent = [name for name, comp in comparisons.items() if not comp["equivalent"]]
    cache_off = cache_disabled(env)

    return {
        "tokenizer": LABEL,
        "version": init["serverInfo"]["version"],
        "binary_sha256": digest,
        "platform": sys.platform,
        "rounds": rounds,
        "misplaced_field_preserves_siblings": isolated,
        "metadata_tokens": full_meta["tokens"],
        "metadata": metadata,
        "cache": {
            "bykit_file_cache": "disabled" if cache_off else "enabled",
            "connection": "single_warm_stdio",
            "warmed_before_timing": True,
            "env_bykit_no_cache": env.get("BYKIT_NO_CACHE"),
        },
        "scope": {
            "measured": [
                "serialized initialize and tools/list metadata (full vs --batch-only)",
                "compact tool call names/arguments and returned tool text tokens",
                "local warm single-connection stdio MCP latency (median_ms and p95_ms)",
            ],
            "excluded": [
                "model inference latency and reasoning tokens",
                "host system prompts, chat history, and client-specific wrappers",
                "JSON-RPC transport envelopes and provider-specific billing",
                "cold server startup (measured separately by bench/mcp_startup.py)",
            ],
            "timings_local_only": True,
            "timings_note": (
                "Warm timings are local-only on one persistent stdio MCP server "
                "warmed before timed rounds; do not extrapolate as end-to-end agent latency."
            ),
        },
        "samples": {
            "scoped_lines": SCOPED_LINES,
            "larger_read_count": len(samples["scoped"]),
            "scoped_files": samples["scoped"],
            "unscoped_files": samples["unscoped"],
            "additional_groups": samples["groups"],
            "mixed_find": samples["mixed_find"],
            "json": samples["json"],
            "missing_file": samples["missing_file"],
        },
        "equivalent": not non_equivalent,
        "non_equivalent_comparisons": non_equivalent,
        "cases": rows,
        "comparisons": comparisons,
    }


def write_json_durable(path: Path, payload: dict) -> None:
    target = path.resolve()
    target.parent.mkdir(parents=True, exist_ok=True)
    rendered = json.dumps(payload, indent=2) + "\n"
    tmp_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            newline="\n",
            dir=target.parent,
            prefix=f".{target.name}.",
            suffix=".tmp",
            delete=False,
        ) as fh:
            tmp_path = Path(fh.name)
            fh.write(rendered)
            fh.flush()
            os.fsync(fh.fileno())
        os.replace(tmp_path, target)
    except BaseException:
        if tmp_path is not None:
            try:
                tmp_path.unlink(missing_ok=True)
            except OSError:
                pass
        raise


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--rounds", type=int, default=35)
    parser.add_argument(
        "--output",
        "--out",
        dest="output",
        type=Path,
        help="Durably write the JSON report to this path (temp file + fsync + replace).",
    )
    parser.add_argument(
        "--no-cache",
        action="store_true",
        help="Run with BYKIT_NO_CACHE=1 to disable Bykit's in-process file cache.",
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=None,
        help="Repository root to sample files from (default: parent of bench/).",
    )
    options = parser.parse_args(argv)
    if options.rounds < 1:
        parser.error("rounds must be positive")
    binary = options.binary.resolve() if options.binary.exists() else options.binary
    report = measure(
        binary,
        options.rounds,
        repo_root=options.repo_root,
        no_cache=options.no_cache,
    )
    if options.output is not None:
        write_json_durable(options.output, report)
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
