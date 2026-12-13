"""Warm browser sessions. Run from the checkout; see bench/README.md."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import statistics
import subprocess
import time

import benchenv as E
import compare
from run import make_env

SITE = Path(__file__).resolve().parents[1] / "site"
STEPS = [
    ("JSON", "Extract the package scripts"),
    ("Rename", "Replace text in 800 of 4,000 files"),
    ("Search", "Find 1,600 matches in 800 files"),
]
LINKS = [
    ("Bykit home", "#install-title", "Install Bykit"),
    ("Compare tools", "#example-choices>button", "Compare tools by task"),
]
REF = re.compile(r"(?:@|ref=)((?:f\d+)?e?\d+)\b")
COMPACT = re.compile(r"^(?:[+~] )?@(\d+) button[+~-]? (.+)$")


def labels(site):
    source = (site / "benchmarks.js").read_text(encoding="utf8")
    if "const examples = [" not in source:
        # The generated site bundles and minifies this module.
        source = (SITE / "benchmark-examples.mjs").read_text(encoding="utf8")
    examples = source.split("const examples = [", 1)[1].split("].map(", 1)[0]
    names = re.findall(r'^  \["[^"]+", "([^"]+)", "', examples, re.M)
    if len(set(names)) != len(names) or not {s[0] for s in STEPS} <= set(names):
        raise ValueError("check benchmark page tasks")
    return names


def link(output, label):
    for line in output.splitlines():
        if match := re.fullmatch(r"@(\d+) link " + re.escape(label) + r"(?: focused)?", line):
            return match[1]
        if f'link "{label}"' in line and (ref := REF.search(line)):
            return ref[1]
    raise ValueError(f"missing link {label}")


def buttons(output, names, previous=None):
    """Reconstruct the same required controls even when the CLI emits a delta."""
    delta = previous is not None and "(full snapshot)" not in output
    refs = previous.copy() if delta else {}
    seen = set()
    for line in output.splitlines():
        if line.startswith("- @"):
            refs = {name: ref for name, ref in refs.items() if ref != line[3:]}
            continue
        if match := COMPACT.match(line):
            ref, label = match.groups()
            name = re.sub(r"(?: (?:focused|disabled))+$", "", label)
        elif (match := re.search(r'\bbutton "([^"]+)"', line)) and (token := REF.search(line)):
            name, ref = match[1], token[1]
        else:
            continue
        if name in names:
            if name in seen or (line.startswith("~ ") and refs.get(name) != ref):
                raise ValueError(f"ambiguous or reassigned button {name}")
            seen.add(name)
            refs[name] = ref
    if len(set(refs.values())) != len(names) or set(refs) != set(names):
        raise ValueError(f"missing or duplicate controls: {set(names) - refs.keys()}")
    return refs


def check_selection(output, refs, label, old=None):
    """Do not accept an empty delta just because the heading changed."""
    for name, sign in ((label, "+"), (old, "-")):
        if name is not None:
            row = re.escape(f"@{refs[name]} button{sign} {name}")
            if not re.search(r"^(?:[+~] )?" + row + r"(?: focused)?$", output, re.M):
                raise ValueError(f"missing state for {name}")


def uses_compact_refs(tool, mode, before_interactive):
    if mode == "changes":
        return tool == "bykit"
    return mode in ("focus", "links-focus") and (
        tool == "bykit" or (tool == "before" and before_interactive)
    )


def args_for(tool, mode, ref="", ready="", *, before_interactive=False):
    focus = mode in ("focus", "changes", "links-focus")
    scope, heading = "#example-choices", "#example-title"
    if mode == "links-focus":
        scope = "header"
        heading = "#install-title" if ready == "#install-title" else "#bench-title"
    if tool == "playwright":
        return ["click", ref] if ref else ["snapshot"]
    if tool == "agent-browser":
        batch = [f"click @{ref}"] if ref else []
        if ready:
            batch.append("wait " + ready)
        if focus:
            return ["batch", *batch, "snapshot -i -s " + scope, "get text " + heading]
        return ["batch", *batch, "snapshot"] if batch else ["snapshot"]
    args = ["--click-ref", "@" + ref] if ref else []
    if ready:
        args += ["--wait-for", ready]
    if focus:
        flag = "--interactive" if uses_compact_refs(tool, mode, before_interactive) else "--a11y"
        args += [flag + "=" + scope, "--text", heading]
        if ref and mode == "changes" and tool == "bykit":
            args.append("--changes")
    else:
        args += ["--a11y"]
    return args + ["--all"]


class Session:
    def __init__(self, tool, path, browser, url, encode, *, before_interactive=False):
        self.tool = tool
        self.encode = encode
        self.before_interactive = before_interactive
        self.cwd = Path(E.temp_dir("refs-", browser=True))
        self.env = make_env()
        self.env["BYKIT_BROWSER"] = str(browser)
        name = f"refs{os.getpid()}"
        self.open = [url, "--wait-for", "#example-choices>button"]
        self.close = ["--close"]
        self.prefix = [str(path), "page", "--session", name]
        self.display = "bykit page --session test"
        if tool == "agent-browser":
            self.prefix = [str(path)]
            self.display = tool
            self.env.update(AGENT_BROWSER_EXECUTABLE_PATH=str(browser), AGENT_BROWSER_SESSION=name,
                            AGENT_BROWSER_SOCKET_DIR=E.temp_dir("ab-", browser=True),
                            AGENT_BROWSER_PROFILE=str(self.cwd / "ab"),
                            AGENT_BROWSER_NO_VERSION_CHECK="1", AGENT_BROWSER_IDLE_TIMEOUT_MS="300000")
            self.open, self.close = ["open", url], ["close"]
        elif tool == "playwright":
            self.prefix = ["node", str(path), "-s=" + name, "--raw"]
            self.display = "playwright-cli -s=test --raw"
            config = {"browser": {"launchOptions": {"executablePath": str(browser)}}}
            (self.cwd / "playwright.json").write_text(json.dumps(config), encoding="utf8")
            self.open, self.close = ["open", url, "--config=playwright.json"], ["close"]

    def call(self, args):
        start = time.perf_counter()
        proc = subprocess.run(self.prefix + args, cwd=self.cwd, env=self.env, capture_output=True, timeout=40)
        elapsed = time.perf_counter() - start
        output = (proc.stdout + proc.stderr).decode("utf8", "replace").replace("\r\n", "\n").strip()
        if proc.returncode or "### Error" in output:
            raise RuntimeError(f"{self.tool}: {args} failed: {output[:300]}")
        if self.tool == "playwright" and (match := re.search(r"\[Snapshot\]\(([^)]+\.yml)\)", output)):
            start = time.perf_counter()
            path = (self.cwd / match[1]).resolve()
            if not path.is_relative_to(self.cwd.resolve()):
                raise ValueError("unexpected snapshot location")
            output += "\n" + path.read_text(encoding="utf8")
            elapsed += time.perf_counter() - start
        return output, elapsed * 1000

    def measure(self, mode, names):
        ms = written = output = retries = 0

        def step(ref="", ready=""):
            nonlocal ms, written, output
            args = args_for(self.tool, mode, ref, ready, before_interactive=self.before_interactive)
            text, elapsed = self.call(args)
            ms += elapsed
            written += len(self.encode(self.display + " " + shlex.join(args)))
            output += len(self.encode(text))
            return text

        text = step()
        initial = ms
        if mode in ("links", "links-focus"):
            if "Compare tools by task" not in text or (mode == "links" and 'button "JSON"' not in text):
                raise ValueError("wrong starting page")
            for label, ready, title in LINKS:
                text = step(link(text, label), ready)
                def arrived(snapshot):
                    needs_buttons = mode == "links" and label == "Compare tools"
                    return title in snapshot and (not needs_buttons or 'button "JSON"' in snapshot)

                # An automatic click snapshot can precede the dynamic content.
                # Charge the extra read to the tool, never repeat the click.
                if not arrived(text):
                    retries += 1
                    text = step(ready=ready)
                if not arrived(text):
                    raise ValueError(f"{self.tool}: missing destination {title}")
        else:
            if STEPS[-1][1] not in text:
                raise ValueError("wrong initial task")
            refs = buttons(text, names)
            compact = uses_compact_refs(self.tool, mode, self.before_interactive)
            active = STEPS[-1][0]
            if compact:
                check_selection(text, refs, active)
            for label, title in STEPS:
                text = step(refs[label])
                if title not in text:
                    raise ValueError(f"{self.tool}: incorrect heading after {label}")
                refs = buttons(text, names, refs if mode == "changes" else None)
                if compact:
                    check_selection(text, refs, label, active)
                active = label
        return dict(ms=round(ms, 2), initial_ms=round(initial, 2), output=output,
                    written=written, total=written + output, retries=retries)


def main():
    import tiktoken

    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("bykit", "before", "browser", "agent-browser", "playwright-cli", "out"):
        parser.add_argument("--" + flag, type=Path, required=flag in ("bykit", "browser", "out"))
    parser.add_argument("--before-interactive", action="store_true",
                        help="Use compact refs in scoped tasks when --before supports --interactive")
    parser.add_argument("--runs", type=int, default=10)
    parser.add_argument("--site", type=Path, default=SITE if (SITE / "index.html").is_file()
                        else SITE / "ui" / "dist")
    parser.add_argument("--warmup", type=int, default=2)
    args = parser.parse_args()
    if args.runs < 1 or args.warmup < 0:
        parser.error("need at least one run and nonnegative warmup")
    if args.before_interactive and args.before is None:
        parser.error("--before-interactive requires --before")
    tools = {"bykit": args.bykit, "before": args.before, "agent-browser": args.agent_browser,
             "playwright": args.playwright_cli}
    paths = {k: p.resolve(strict=True) for k, p in tools.items() if p}
    browser = args.browser.resolve(strict=True)
    if not (args.site / "benchmarks.html").is_file():
        parser.error("build the static site first or pass --site DIR with benchmarks.html")
    site = args.site.resolve(strict=True)
    names = labels(site)
    encode = tiktoken.get_encoding("o200k_base").encode_ordinary
    report = dict(runs=args.runs, warmup=args.warmup, before_interactive=args.before_interactive,
                  buttons=names, tokenizer="o200k_base",
                  sha256={k: hashlib.sha256(p.read_bytes()).hexdigest()
                          for k, p in {**paths, "browser": browser}.items()},
                  samples={}, medians={})
    report["site"] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                      for p in (site / "benchmarks.js", site / "benchmarks.html", site / "index.html")}
    server, base = compare.start_site(str(paths["bykit"]), site, make_env())
    sessions = {}
    try:
        for tool, path in paths.items():
            session = Session(tool, path, browser, base + "benchmarks.html", encode,
                              before_interactive=args.before_interactive)
            sessions[tool] = session
            session.call(session.open)
        for mode in ("full", "focus", "changes", "links", "links-focus"):
            group = [t for t in sessions if not (mode.endswith("focus") and t == "playwright")
                     and (mode != "changes" or t == "bykit")]
            samples = {t: [] for t in group}
            for i in range(args.warmup + args.runs):
                for tool in compare.round_order(group, i, mirrored=True):
                    row = sessions[tool].measure(mode, names)
                    if i >= args.warmup:
                        samples[tool].append(row)
            report["samples"][mode] = samples
            report["medians"][mode] = {
                tool: {k: round(statistics.median(s[k] for s in rows), 2) for k in rows[0]}
                for tool, rows in samples.items()
            }
            print(mode, report["medians"][mode], flush=True)
        args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    finally:
        for session in sessions.values():
            try:
                session.call(session.close)
            except Exception as exc:
                print(f"cleanup: {exc}")
        compare.stop(server)


if __name__ == "__main__":
    main()
