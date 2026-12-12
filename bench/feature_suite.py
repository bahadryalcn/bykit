"""Local feature benchmarks. Run with the checkout's Bykit binary."""

import argparse
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from itertools import permutations
import json
import os
from pathlib import Path
import platform
from queue import Empty, Queue
import re
import shutil
import statistics
import struct
import subprocess
import sys
import tempfile
from threading import Thread
import time
from typing import Callable

from benchenv import remove_tree, stop_marked, temp_dir


TIMEOUT = 25
SIZE = "1280x900"
SESSION = "feature-bench"
STAGES = ("Invoice saved", "Invoice reviewed", "Invoice closed")
BROWSER_ARMS = ("CLI", "Flow", "Browser MCP")
BROWSER_TASK = "Advance an invoice through three ordered states"
SOURCE = "src/billing.ts"
TEST = "tests/invoicing.test.ts"
SHIPPING_TEST = "tests/shipping.test.ts"
INVOICE_SYMBOL = "validateInvoiceTotal"
TEST_IMPORT = 'import { validateInvoiceTotal } from "../src/billing";'
TEST_CALL = "validateInvoiceTotal(42);"
BEFORE = "export function validateInvoiceTotal(total: number): boolean {\n  return total === 42;\n}\n"
AFTER = BEFORE.replace("total: number", "total: number, expected: number").replace("=== 42", "=== expected")
AFTER += "\nexport function formatReceipt(total: number): string {\n  return String(total);\n}\n"
NOTES = "src/notes.ts"
NOTE_BEFORE = (
    "// fixture start sentinel\n" + "\n" * 30
    + 'export const currencyNote = "originalFixtureNote";\n'
    + "\n" * 30 + "// fixture end sentinel\n"
)
NOTE_AFTER = NOTE_BEFORE.replace("originalFixtureNote", "updatedFixtureNote")
SEMANTIC_MULTI_COUNT = 24
SEMANTIC_MULTI_UNCHANGED = 4

# Each click advances only from its preceding state. A missing, repeated, or
# reordered click cannot produce the equivalent final state.
INDEX = b"""<!doctype html>
<html lang="en"><meta charset="utf-8"><title>Invoice benchmark</title>
<main>
<h1 id="state">Invoice opened</h1>
<button id="next-1" aria-pressed="false">Save invoice</button>
<button id="next-2" aria-pressed="false">Review invoice</button>
<button id="next-3" aria-pressed="false">Close invoice</button>
<table id="items"><caption>Line items</caption>
<thead><tr><th>Item</th><th>Quantity</th></tr></thead>
<tbody><tr><td>Bolts</td><td>3</td></tr><tr><td>Washers</td><td>8</td></tr></tbody></table>
<table id="other"><tr><td>Unrelated fixture row</td></tr></table>
<a id="receipt-link" href="/receipt">Open receipt</a>
</main>
<script>
  const labels = ['Invoice saved', 'Invoice reviewed', 'Invoice closed'];
  const buttons = Array.from(document.querySelectorAll('button'));
  let stage = 0;
  buttons.forEach((button, index) => button.addEventListener('click', () => {
    if (stage !== index) return;
    buttons.forEach(item => item.setAttribute('aria-pressed', String(item === button)));
    document.getElementById('state').textContent = labels[stage++];
  }));
</script></html>"""
RECEIPT = b'<!doctype html><title>Receipt</title><h1 id="receipt">Receipt page</h1>'


class InvalidResult(Exception):
    """The command ran but did not produce the required result."""


class Unavailable(Exception):
    """The command, flag, or required executable was missing."""


def require(condition, message):
    if not condition:
        raise InvalidResult(message)


def brief(message):
    return " ".join(str(message).split())[:320] or "No error detail returned"


def expect_text(output, expected):
    require(expected in output, f"Missing {expected!r} in result")


def workflow_steps():
    return [
        [
            {"click": f"#next-{number}"},
            {"expect": f"text={label}"},
            {"expect": f'selector=#next-{number}[aria-pressed="true"]'},
        ]
        for number, label in enumerate(STAGES, 1)
    ]


def browser_orders(blocks):
    return list(permutations(BROWSER_ARMS)) * blocks


class SiteHandler(BaseHTTPRequestHandler):
    def handle(self):
        try:
            super().handle()
        except (ConnectionResetError, BrokenPipeError):
            # Chromium can close a speculative connection without sending a request.
            pass

    def do_GET(self):
        body = {"/": INDEX, "/receipt": RECEIPT}.get(self.path)
        if body is None:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_args):
        pass


@contextmanager
def serve_fixture():
    with ThreadingHTTPServer(("127.0.0.1", 0), SiteHandler) as server:
        worker = Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            worker.join()


def invoke(command, cwd, env):
    start = time.perf_counter()
    result = subprocess.run(
        command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, capture_output=True,
        encoding="utf-8", errors="replace", timeout=TIMEOUT + 5,
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    elapsed = (time.perf_counter() - start) * 1000
    if result.returncode:
        message = brief(result.stderr or result.stdout)
        if re.search(r"(unexpected argument|unrecognized subcommand|no Chromium|BYKIT_BROWSER is not a file)", message, re.I):
            raise Unavailable(message)
        raise InvalidResult(f"Exit {result.returncode}. {message}")
    return result.stdout, elapsed


def session_page(bykit, cwd, env, name, *args):
    command = [bykit, "page", "--session", name]
    if args != ("--close",):
        command.extend(("--timeout", str(TIMEOUT)))
    return invoke([*command, *args], cwd, env)


class BrowserMcp:
    """One warm newline-delimited MCP connection with bounded response waits."""

    def __init__(self, command, cwd, env):
        self.process = subprocess.Popen(
            command, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, encoding="utf-8", errors="replace",
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
        )
        self.lines = Queue()
        self.reader = Thread(target=self._receive, daemon=True)
        self.reader.start()
        self.request_id = 0

    def _receive(self):
        for line in self.process.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def rpc(self, method, params=None, *, notify=False):
        message = {"jsonrpc": "2.0", "method": method, "params": params or {}}
        if not notify:
            self.request_id += 1
            message["id"] = self.request_id
        start = time.perf_counter()
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()
        if notify:
            return None
        try:
            line = self.lines.get(timeout=TIMEOUT + 5)
        except Empty:
            # A late response would desynchronize every later invocation.
            self.process.kill()
            raise InvalidResult(f"MCP timed out in {method}") from None
        elapsed = (time.perf_counter() - start) * 1000
        require(line is not None, f"MCP closed its output in {method}")
        reply = json.loads(line)
        require(reply.get("id") == self.request_id, f"MCP response id mismatch in {method}")
        require("error" not in reply, f"MCP {method}. {brief(reply.get('error', ''))}")
        return reply["result"], elapsed

    def initialize(self):
        self.rpc("initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "bykit-feature-suite", "version": "1"},
        })
        self.rpc("notifications/initialized", notify=True)
        tools, _ = self.rpc("tools/list")
        if not any(tool["name"] == "bykit_page" for tool in tools["tools"]):
            raise Unavailable("MCP did not advertise bykit_page")

    def page(self, **arguments):
        reply, elapsed = self.rpc("tools/call", {
            "name": "bykit_page",
            "arguments": {"session": SESSION, "timeout": TIMEOUT, **arguments},
        })
        output = "\n".join(item["text"] for item in reply["content"] if item["type"] == "text")
        if reply.get("isError"):
            if re.search(r"no Chromium|BYKIT_BROWSER is not a file", output, re.I):
                raise Unavailable(brief(output))
            raise InvalidResult(brief(output))
        return output, elapsed

    def close(self):
        try:
            self.process.stdin.close()
        except BrokenPipeError:
            pass
        try:
            self.process.wait(timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        finally:
            self.reader.join()
            self.process.stdout.close()


def error_sample(error):
    status = "unavailable" if isinstance(error, Unavailable) else "failed"
    return {"status": status, "detail": brief(error)}


def measure(task):
    try:
        return {"status": "verified", "ms": round(task(), 4)}
    except (InvalidResult, Unavailable, OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired) as error:
        return error_sample(error)


def verified_median(samples):
    if samples and all(sample["status"] == "verified" for sample in samples):
        return round(statistics.median(sample["ms"] for sample in samples), 4)
    return None


def browser_series(bykit, cwd, env, origin, flow_file, blocks):
    stages = workflow_steps()
    steps = [step for group in stages for step in group]
    flow_file.write_text(json.dumps(steps), encoding="utf-8")
    cli_names = {"CLI": "feature-cli", "Flow": "feature-flow"}

    def cli(arm, *args):
        return session_page(bykit, cwd, env, cli_names[arm], *args)

    def perform(arm):
        if arm == "Browser MCP":
            mcp.page(url=origin + "/", output="text")
            output, elapsed = mcp.page(actions=steps, output="text", scope="#state")
            expect_text(output, f"flow steps completed: {len(steps)}")
        else:
            cli(arm, origin + "/", "--size", SIZE)
            if arm == "Flow":
                output, elapsed = cli(arm, "--flow", str(flow_file), "--text", "#state")
                expect_text(output, f"flow steps completed: {len(steps)}")
            else:
                elapsed = 0
                for group, label in zip(stages, STAGES):
                    flags = [item for step in group for key, value in step.items() for item in (f"--{key}", value)]
                    output, duration = cli(arm, *flags, "--text", "#state")
                    elapsed += duration
                    expect_text(output, label)
        expect_text(output, STAGES[-1])
        return elapsed

    results = {arm: [] for arm in BROWSER_ARMS}
    blocked = {}
    cleanup = []
    orders = browser_orders(blocks)
    mcp = None
    try:
        try:
            mcp = BrowserMcp([bykit, "mcp", "--browser"], cwd, env)
            mcp.initialize()
        except (InvalidResult, Unavailable, OSError, ValueError, KeyError, TypeError) as error:
            blocked["Browser MCP"] = error_sample(error)
        for arm in BROWSER_ARMS:
            if arm not in blocked:
                warmup = measure(lambda: perform(arm))
                if warmup["status"] != "verified":
                    blocked[arm] = {**warmup, "detail": "Warm-up. " + warmup["detail"]}
        for order in orders:
            for arm in order:
                results[arm].append(blocked.get(arm) or measure(lambda: perform(arm)))
    finally:
        if mcp is not None:
            if "Browser MCP" not in blocked or blocked["Browser MCP"]["status"] != "unavailable":
                try:
                    mcp.page(close=True)
                except (InvalidResult, Unavailable, OSError, ValueError, KeyError, TypeError) as error:
                    cleanup.append(f"Browser MCP. {brief(error)}")
            mcp.close()
        for arm in cli_names:
            try:
                cli(arm, "--close")
            except (InvalidResult, Unavailable, OSError, subprocess.TimeoutExpired) as error:
                cleanup.append(f"{arm}. {brief(error)}")

    comparable = not cleanup and all(verified_median(samples) is not None for samples in results.values())
    return {
        "task": BROWSER_TASK,
        "orders": orders,
        "cleanup": cleanup,
        "arms": [
            {"name": arm, "calls": 3 if arm == "CLI" else 1, "samples": samples,
             "median_ms": verified_median(samples) if comparable else None}
            for arm, samples in results.items()
        ],
    }


def write(root, name, content):
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def git_fixture(root, env):
    write(root, SOURCE, BEFORE)
    write(root, TEST, f"{TEST_IMPORT}\n{TEST_CALL}\n")
    write(root, "src/shipping.ts", "export const shippingFee = 10;\n")
    write(root, SHIPPING_TEST, 'import { shippingFee } from "../src/shipping";\nexport const fee = shippingFee;\n')
    write(root, NOTES, NOTE_BEFORE)
    write(root, "fixture.log", "AssertionError: fixture balance mismatch\n    at validateInvoiceTotal (src/billing.ts:2:9)\n")
    write(root, "record_check.py",
          'from pathlib import Path\nimport sys\nwith Path(sys.argv[1]).open("a", encoding="utf-8") as witness:\n'
          '    witness.write(sys.argv[2] + "\\n")\n')
    witness = root.parent / "check-witness.txt"
    checks = {
        name: {"paths": [path],
               "command": [sys.executable, "record_check.py", str(witness), name]}
        for name, path in (("invoicing", TEST), ("shipping", SHIPPING_TEST))
    }
    write(root, "bykit.json", json.dumps({"checks": checks}))
    git = shutil.which("git")
    if not git:
        raise Unavailable("Git is required for the command fixtures")
    for args in (["init", "-q"], ["add", "."],
                 ["-c", "user.name=Bykit benchmark", "-c", "user.email=benchmark@localhost", "commit", "-qm", "Fixture baseline"]):
        invoke([git, *args], root, env)
    write(root, SOURCE, AFTER)
    return witness


def semantic_multi_files():
    baseline = {}
    edited = {}
    for index in range(1, SEMANTIC_MULTI_COUNT + 1):
        tag = f"{index:02d}"
        path = f"src/module{tag}.ts"
        keep = f"\nexport function keepModule{tag}(value: number): number {{\n  return value;\n}}\n"
        if index % 2 == 1:
            baseline[path] = f"export function computeModule{tag}(value: number): number {{\n  return value + {index};\n}}\n{keep}"
            edited[path] = f"export function computeModule{tag}(value: number): number {{\n  return value + {index + 100};\n}}\n{keep}"
        else:
            baseline[path] = f"export function formatModule{tag}(value: number): string {{\n  return String(value);\n}}\n{keep}"
            edited[path] = f"export function formatModule{tag}(value: number, label: string): string {{\n  return `${{label}}:${{value}}`;\n}}\n{keep}"
    for index in range(1, SEMANTIC_MULTI_UNCHANGED + 1):
        tag = f"{index:02d}"
        baseline[f"src/neighbor{tag}.ts"] = f"export function neighborHelper{tag}(value: number): number {{\n  return value * 2;\n}}\n"
    return baseline, edited


def semantic_multi_fixture(root, env):
    root.mkdir(parents=True, exist_ok=True)
    baseline, edited = semantic_multi_files()
    for path, content in baseline.items():
        write(root, path, content)
    git = shutil.which("git")
    if not git:
        raise Unavailable("Git is required for the command fixtures")
    for args in (["init", "-q"], ["add", "."],
                 ["-c", "user.name=Bykit benchmark", "-c", "user.email=benchmark@localhost", "commit", "-qm", "Multi-file fixture baseline"]):
        invoke([git, *args], root, env)
    for path, content in edited.items():
        write(root, path, content)
    return root


def context_result(output):
    data = json.loads(output)
    files = data["files"]
    require(bool(files) and files[0]["path"].replace("\\", "/").endswith(SOURCE),
            "Context did not rank the declaring file first")
    require(any(item.get("decl") == "validateInvoiceTotal" for item in files[0]["snippets"]),
            "Context did not identify the declaration in its first result")
    expect_text(data["output"], "export function validateInvoiceTotal")


def impact_rows(data, section):
    return [{**item, "path": item["path"].replace("\\", "/")} for item in data[section]]


def impact_path_result(output):
    data = json.loads(output)
    require(data.get("mode") == "path"
            and [path.replace("\\", "/") for path in data["targets"]] == [SOURCE],
            "Path impact did not identify the requested source file")
    require(impact_rows(data, "directDependents") == [{"path": TEST, "isTest": True}],
            "Path impact did not return exactly the direct importing test")
    require(not data["transitiveDependents"]
            and all(item["path"] == TEST for item in impact_rows(data, "likelyTests")),
            "Path impact returned unrelated dependents or tests")


def impact_symbol_result(output):
    data = json.loads(output)
    require(data.get("mode") == "symbol" and data.get("symbol") == INVOICE_SYMBOL,
            "Symbol impact did not identify the requested symbol")
    require(impact_rows(data, "declarations") == [{
        "path": SOURCE, "line": 1, "qualified": INVOICE_SYMBOL, "text": AFTER.splitlines()[0],
    }], "Symbol impact did not return the exact declaration")
    require(impact_rows(data, "likelyCallSites") == [{"path": TEST, "line": 2, "text": TEST_CALL}],
            "Symbol impact did not return the exact call site")
    require(impact_rows(data, "otherReferences") == [{"path": TEST, "line": 1, "text": TEST_IMPORT}],
            "Symbol impact did not separate the import reference from the call site")
    for section in ("dependentFiles", "likelyTests"):
        require(section not in data or all(item["path"] == TEST for item in impact_rows(data, section)),
                "Symbol impact returned unrelated dependents or tests")


def extract_result(output):
    def cells(values, header):
        return [{"text": text, "header": header, "rowSpan": 1, "colSpan": 1} for text in values]

    require(json.loads(output).get("extract") == {
        "kind": "table",
        "caption": "Line items",
        "headers": [cells(("Item", "Quantity"), True)],
        "rows": [cells(("Bolts", "3"), False), cells(("Washers", "8"), False)],
    }, "Extract did not return exactly the scoped table's ordered headings and cells")


def changes_result(output):
    expect_text(output, "updatedFixtureNote")
    require("changed hunk" in output, "Read changes did not report a changed hunk")
    require("fixture start sentinel" not in output and "fixture end sentinel" not in output,
            "Read changes returned unchanged content from outside the edit")


def semantic_result(output):
    require(re.search(r"^\s*~ \d+: .*\bvalidateInvoiceTotal\b.*\bexpected: number\b", output, re.M),
            "Semantic diff did not mark the new validateInvoiceTotal signature")
    require(re.search(r"^\s*\+ \d+: .*\bformatReceipt\b", output, re.M),
            "Semantic diff did not mark formatReceipt as added")


def semantic_multi_result(output):
    half = SEMANTIC_MULTI_COUNT // 2
    summary = f"{SEMANTIC_MULTI_COUNT} changed files · 0 added, 0 removed, {half} signatures, {half} edited"
    require("not compared" not in output and "next: --page" not in output and "… " not in output,
            "Multi-file semantic diff output was truncated or skipped files")
    require("neighbor" not in output and "keepModule" not in output,
            "Multi-file semantic diff reported an unchanged neighbor")
    sections = {}
    current = None
    saw_summary = False
    for line in output.splitlines():
        if not line:
            continue
        if re.fullmatch(r"~[\d,]+ chars?", line):
            continue
        if line == summary:
            saw_summary = True
            continue
        if line.startswith(" "):
            require(current is not None, "Multi-file semantic diff emitted a declaration before any file header")
            sections[current].append(line)
            continue
        match = re.fullmatch(r"(\S+)\s+\+\d+\s+-\d+", line)
        require(match is not None, f"Unexpected multi-file semantic diff header: {brief(line)}")
        path = match.group(1).replace("\\", "/")
        require(path not in sections, f"Multi-file semantic diff repeated {path}")
        sections[path] = []
        current = path
    require(saw_summary, "Multi-file semantic diff summary counts did not match")
    expected_paths = {f"src/module{index:02d}.ts" for index in range(1, SEMANTIC_MULTI_COUNT + 1)}
    require(set(sections) == expected_paths,
            f"Multi-file semantic diff returned {len(sections)} of {SEMANTIC_MULTI_COUNT} expected files")
    for index in range(1, SEMANTIC_MULTI_COUNT + 1):
        tag = f"{index:02d}"
        path = f"src/module{tag}.ts"
        lines = sections[path]
        if index % 2 == 1:
            require(
                len(lines) == 1 and re.match(rf"^\s*\* \d+(?:-\d+)?: .*\bcomputeModule{tag}\b", lines[0]),
                f"Multi-file semantic diff misclassified body edit in {path}",
            )
        else:
            require(
                len(lines) == 2
                and re.match(rf"^\s*~ \d+: .*\bformatModule{tag}\b.*\blabel: string\b", lines[0])
                and re.match(rf"^\s*was: .*\bformatModule{tag}\(value: number\): string", lines[1]),
                f"Multi-file semantic diff misclassified signature edit in {path}",
            )


def png_dimensions(png):
    signature = b"\x89PNG\r\n\x1a\n"
    require(len(png) > 33 and png[:16] == signature + b"\x00\x00\x00\x0dIHDR"
            and png.endswith(b"\x00\x00\x00\x00IEND\xaeB\x60\x82"), "Annotation file is not a complete PNG")
    return struct.unpack(">II", png[16:24])


@dataclass(frozen=True)
class Probe:
    name: str
    description: str
    run: Callable[[], float]


def probe_series(bykit, root, env, origin, repeats):
    witness = git_fixture(root, env)
    multi_root = semantic_multi_fixture(root.parent / "semantic-multi", env)

    def cli(*args):
        return invoke([bykit, *args], root, env)

    def probe_in(cwd, args, verify):
        output, elapsed = invoke([bykit, *args], cwd, env)
        verify(output)
        return elapsed

    def probe(args, verify):
        return probe_in(root, args, verify)

    def diagnose(output):
        expect_text(output.replace("\\", "/"), SOURCE + ":2")
        expect_text(output, "fixture balance mismatch")
        expect_text(output, "return total === expected")

    def changes():
        write(root, NOTES, NOTE_BEFORE)
        cli("read", NOTES, "--changes", "--changes-reset")
        write(root, NOTES, NOTE_AFTER)
        return probe(("read", NOTES, "--changes", "--all"), changes_result)

    def affected():
        witness.unlink(missing_ok=True)
        _, elapsed = cli("check", "--affected")
        require(witness.exists() and witness.read_text(encoding="utf-8").splitlines() == ["invoicing"],
                "Affected check did not run exactly the importing test")
        return elapsed

    def warm_page(name, task):
        def page(*args):
            return session_page(bykit, root, env, name, *args)

        try:
            page(origin + "/", "--size", SIZE)
            return task(page)
        finally:
            page("--close")

    def annotate(page):
        path = root.parent / "annotation.png"
        path.unlink(missing_ok=True)
        output, elapsed = page("--annotate", str(path))
        require(path.is_file(), "Annotation did not write its PNG")
        require(png_dimensions(path.read_bytes()) == (1280, 900), "Annotated PNG viewport differed")
        require(re.search(r"^@\d+ button[+-]? Save invoice(?: .*|)$", output, re.M),
                "Annotation did not return a numbered entry for Save invoice")
        return elapsed

    def history(page):
        page("--click", "#receipt-link", "--wait-for", "#receipt")
        back, back_ms = page("--back", "--wait-for", "#receipt-link")
        expect_text(back, "Invoice opened")
        forward, forward_ms = page("--forward", "--wait-for", "#receipt")
        expect_text(forward, "Receipt page")
        return back_ms + forward_ms

    probes = (
        Probe("context", "Rank the declaration first and return its source", lambda: probe(
            ("context", "validateInvoiceTotal", "src", "tests", "--json"), context_result)),
        Probe("diagnose", "Locate a failing frame and include its source line", lambda: probe(
            ("diagnose", "fixture.log", "--root", "."), diagnose)),
        Probe("impact", "Find the direct importing test for the changed file", lambda: probe(
            ("impact", SOURCE, "--json", "--all"), impact_path_result)),
        Probe("impact --symbol", "Find the declaration, call site, and import reference", lambda: probe(
            ("impact", "--symbol", INVOICE_SYMBOL, "src", "tests", "--json", "--all"), impact_symbol_result)),
        Probe("diff --semantic", "Identify a changed signature and an added declaration", lambda: probe(
            ("diff", "--semantic"), semantic_result)),
        Probe("diff --semantic (24 files)", "Classify mixed body and signature edits across 24 files", lambda: probe_in(
            multi_root, ("diff", "--semantic", "--all"), semantic_multi_result)),
        Probe("read --changes", "Return the changed line after a baseline read", changes),
        Probe("check --affected", "Run the dependent test without running unrelated checks", affected),
        Probe("page --extract", "Return scoped table headers and rows in order", lambda: probe(
            ("page", origin + "/", "--extract", "#items", "--json"), extract_result)),
        Probe("page --annotate", "Write a viewport PNG and identify a numbered control",
              lambda: warm_page("feature-annotate", annotate)),
        Probe("page history", "Go back to the invoice and forward to the receipt",
              lambda: warm_page("feature-history", history)),
    )
    entries = []
    for item in probes:
        samples = [measure(item.run) for _ in range(repeats)]
        entries.append({
            "name": item.name, "task": item.description,
            "samples": samples, "median_ms": verified_median(samples),
        })
    return entries


def fixture_environment(root):
    env = os.environ.copy()
    for key in tuple(env):
        if key.startswith("GIT_") or key in {"BYKIT_GIT", "BYKIT_CONFIG", "BYKIT_SESSION_IDLE"}:
            env.pop(key)
    if os.name == "nt" and not env.get("BYKIT_BROWSER") and env.get("LOCALAPPDATA"):
        # Preserve access to per-user Chromium installs when isolating Bykit state.
        browser_roots = [env[key] for key in ("PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA") if env.get(key)]
        for browser_root in browser_roots:
            for executable in ("Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe",
                               "Chromium/Application/chrome.exe"):
                candidate = Path(browser_root) / executable
                if candidate.is_file():
                    env["BYKIT_BROWSER"] = str(candidate)
                    break
            if env.get("BYKIT_BROWSER"):
                break
    for name in ("APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"):
        folder = root / name
        folder.mkdir()
        env[name] = str(folder)
    env.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "NO_COLOR": "1"})
    return env


def write_report(path, report):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", dir=path.parent, delete=False,
        ) as pending:
            temporary = Path(pending.name)
            json.dump(report, pending, indent=2)
            pending.write("\n")
        temporary.replace(path)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def executable_hash(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def cleanup_fixture(root, errors):
    if remove_tree(root):
        return
    try:
        # The random directory name only matches browsers launched for this suite.
        stop_marked(root.name)
    except (OSError, subprocess.TimeoutExpired) as error:
        errors.append(f"Temporary process cleanup. {brief(error)}")
    if not remove_tree(root):
        errors.append(f"Temporary fixture cleanup timed out. {brief(root)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bykit", required=True, help="Path to the Bykit executable")
    parser.add_argument("--out", type=Path, default=Path(tempfile.gettempdir()) / "bykit-feature-benchmarks.json")
    parser.add_argument("--blocks", type=int, choices=range(1, 11), default=1, help="Six measured browser rounds per block")
    parser.add_argument("--probe-repeats", type=int, choices=range(1, 31), default=3)
    parser.add_argument("--only", choices=("browser", "probes"), help="Run only the chosen group")
    options = parser.parse_args()
    bykit = Path(options.bykit).resolve()
    if not bykit.is_file():
        parser.error("--bykit must point to a local executable")

    report = {
        "schema_version": 1,
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "environment": {
            "system": platform.system(), "machine": platform.machine(),
            "sha256": executable_hash(bykit),
        },
        "browser": None,
        "probes": [],
        "errors": [],
    }
    root = Path(temp_dir("bykit-feature-suite-", browser=True)).resolve()
    try:
        project = root / "fixture"
        project.mkdir()
        env = fixture_environment(root)
        version, _ = invoke([str(bykit), "--version"], project, env)
        report["environment"]["bykit"] = version.strip()
        with serve_fixture() as origin:
            if options.only != "probes":
                report["browser"] = browser_series(str(bykit), project, env, origin, root / "flow.json", options.blocks)
            if options.only != "browser":
                try:
                    report["probes"] = probe_series(str(bykit), project, env, origin, options.probe_repeats)
                except (InvalidResult, Unavailable, OSError, subprocess.TimeoutExpired) as error:
                    report["errors"].append(f"Command fixture setup. {brief(error)}")
    finally:
        cleanup_fixture(root, report["errors"])
    write_report(options.out, report)
    browser = report["browser"]
    print(options.out.resolve())
    failed = report["errors"] or (browser and any(arm["median_ms"] is None for arm in browser["arms"]))
    return int(bool(failed or any(probe["median_ms"] is None for probe in report["probes"])))


if __name__ == "__main__":
    sys.exit(main())
