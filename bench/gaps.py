#!/usr/bin/env python3
"""Two measurements that the other scripts do not make.

    python bench/gaps.py OLD NEW                     # both parts
    python bench/gaps.py OLD NEW --part find         # only one (or: shot)
    python bench/gaps.py OLD NEW --label TEXT --out FILE.md --json FILE.json

find: old bykit against new bykit, for a pattern without an anchor (the control), with `$` and
with `\\z`, on the same generated lines with LF and with CRLF. Each round runs both binaries
once and swaps which goes first. The new one must find the known number of matches. The old one
must give the same output, except for an anchor on CRLF: versions before 0.3.0 can miss these
lines. Its answer is then shown, and the two times are not for the same result.

shot: only the new bykit, with `--full-page` on pages of different heights. Up to 8,192 px, the
browser captures the page at once (the control). A longer page is captured in pieces, which
bykit joins. The old version captured every page at once, and beyond the browser's texture
limit that image is wrong, so there is nothing to compare. Each run must give a PNG of the
right size; its pixels are not checked (bykit's tests do that).

Time and memory come from separate runs, as the samples below slow a run down. Memory is the
highest of the samples taken during a run, so a short peak between two samples can be
missed. "bykit" is the resident memory of its process, which joins the pieces. "bykit +
browser" adds that of all the processes below it; memory they share counts once for each, so
this is more than they really use. Linux and macOS sample with `ps`; Windows uses optional
`psutil`. Without a sampler, memory is skipped.

These results have their own files: charts.py draws every scenario that it finds in those of
ab.py. Any wrong answer or failed run is reported, and the script exits 1.
"""
import argparse
import functools
import re
import statistics
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ab as A  # noqa: E402
import benchenv as E  # noqa: E402
import compare as C  # noqa: E402

PARTS = ("find", "shot")
FILES, LINES, EVERY = 1000, 400, 40  # in EVERY lines, one ends with the word and one has it inside
PATTERNS = (("no anchor", "needle"), ("$", "needle$"), (r"\z", r"needle\z"))
WIDTH, ROW = 1280, 20
HEIGHTS = (8000, 16000, 48000)  # 1, 2 and 6 pieces
PIECE = 8192  # MAX_PIECE in src/capture.rs
PAUSE = 0.05  # seconds between two memory samples, plus the time that `ps` takes


# ------------------------------------------------------------------ find
def make_lines(folder, line_break):
    folder.mkdir()
    for number in range(FILES):
        rows = []
        for row in range(LINES):
            text = f"row {row} of file {number}: alpha beta gamma delta epsilon"
            if row % EVERY == 0:
                text += " needle"
            elif row % EVERY == EVERY // 2:
                text += " needle inside the line"
            rows.append(text + line_break)
        (folder / f"f{number:04}.txt").write_bytes("".join(rows).encode())


def answer(result):
    """(matches, files) as `find` printed them, or None for anything else."""
    text = (result.stdout + result.stderr).decode("utf-8", "replace")
    if result.returncode == 1 and text.splitlines()[-1:] == ["no matches"]:  # --all adds a size line
        return 0, 0
    found = re.match(r"(\d+) match(?:es)? in (\d+) files?", text)  # after 0.4.4: `1 match in 1 file`
    return (int(found[1]), int(found[2])) if found and result.returncode == 0 else None


def find_case(sides, folder, pattern, want, may_differ, a):
    old, new = sides
    times, first, bad = {s.name: [] for s in sides}, {}, []
    for i in range(a.warmup + a.runs):
        for side in ((old, new) if i % 2 == 0 else (new, old)):
            t0 = time.perf_counter()
            r = side.call(["find", pattern, ".", "--count", "--all"], folder)
            dt = time.perf_counter() - t0
            before = first.setdefault(side.name, r)
            if (r.returncode, r.stdout, r.stderr) != (before.returncode, before.stdout, before.stderr):
                bad.append(f"{side.name} gave different results")
            if i >= a.warmup:
                times[side.name].append(dt)
    answers = {name: answer(r) for name, r in first.items()}
    told = {name: "{} matches in {} files".format(*got) if got else "a wrong answer, "
            + A.first_line((first[name].stderr or first[name].stdout).decode("utf-8", "replace"))
            for name, got in answers.items()}
    if answers["new"] != want:
        bad.append(f"new should find {want[0]} matches in {want[1]} files")
    same = first["old"].stdout == first["new"].stdout and first["old"].returncode == first["new"].returncode
    if answers["old"] is None or not (same or may_differ):
        bad.append("old should give the same output")
    output = f"new: {told['new']}; old: " + ("the same, byte for byte" if same else told["old"])
    if not same and may_differ:
        output += " (so these times are not for the same result)"
    if bad:
        output += ". MISMATCH: " + ", ".join(dict.fromkeys(bad))
    low = dict(zip(("median", "low", "high"), A.paired_difference(times["old"], times["new"])))
    return dict(output=output, match=not bad, same_output=same, old=A.stats(times["old"]),
                new=A.stats(times["new"]), difference=low)


def find_part(sides, a):
    root, results = Path(E.temp_dir("bykit-gaps-find-")), {}
    for ending, line_break in (("LF", "\n"), ("CRLF", "\r\n")):
        folder = root / ending.lower()
        make_lines(folder, line_break)
        for name, pattern in PATTERNS:
            print(f"running find, {name}, {ending}", file=sys.stderr)
            anchor = pattern != "needle"
            per_file = len(range(0, LINES, EVERY)) * (1 if anchor else 2)
            want = (FILES * per_file, FILES)
            r = find_case(sides, folder, pattern, want, anchor and ending == "CRLF", a)
            title = f"find {pattern} --count --all ({ending}, {FILES} files of {LINES} lines)"
            results[f"{name} {ending}"] = dict(title=title, **r)
    return results


# ------------------------------------------------------------------ shot
def make_page(path, height):
    rows = "".join(f"<div>row {n}: alpha beta gamma delta epsilon</div>" for n in range(height // ROW))
    path.write_text("<!doctype html><html><head><meta charset=\"utf-8\"><title>Long page</title><style>"
                    f"body{{margin:0}}div{{height:{ROW}px;line-height:{ROW}px;font-size:14px;overflow:hidden}}"
                    f"div:nth-child(odd){{background:#dde}}</style></head><body>{rows}</body></html>",
                    encoding="utf-8", newline="")


def memory(root):
    """Resident MiB of process `root` and of it with all processes below it, or None if it is gone."""
    out = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,rss="], capture_output=True, text=True,
                         stdin=subprocess.DEVNULL, timeout=30, check=True).stdout
    resident, children = {}, {}
    for line in out.splitlines():
        pid, parent, kib = map(int, line.split())
        resident[pid] = kib / 1024
        children.setdefault(parent, []).append(pid)
    if not resident.get(root):  # an ended process has no memory
        return None
    total, todo = 0.0, [root]
    while todo:
        pid = todo.pop()
        total += resident[pid]
        todo += children.get(pid, [])
    return resident[root], total


def windows_sampler():
    try:
        import psutil
    except ImportError:
        return None

    def sample(pid):
        try:
            root = psutil.Process(pid)
            own = root.memory_info().rss
            children = root.children(recursive=True)
        except psutil.NoSuchProcess:
            return None
        total = own
        for child in children:
            try:
                total += child.memory_info().rss
            except psutil.NoSuchProcess:
                continue
        mib = 1024 ** 2
        return own / mib, total / mib

    return sample


def run_sampled(side, args, sample):
    """Like side.call(), but returns (result, highest of bykit, highest of all, number of samples)."""
    p = subprocess.Popen([side.binary, *args], cwd=side.cwd, env=side.env, stdin=subprocess.DEVNULL,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    end, own, everything, samples = time.monotonic() + A.TIMEOUT, 0.0, 0.0, 0
    try:
        while True:
            now = sample(p.pid)
            if now:
                own, everything, samples = max(own, now[0]), max(everything, now[1]), samples + 1
            try:
                out, err = p.communicate(timeout=PAUSE)
                break
            except subprocess.TimeoutExpired:
                if time.monotonic() >= end:
                    raise
    except BaseException:
        E.kill_tree(p)
        raise
    return subprocess.CompletedProcess(args, p.returncode, out, err), own, everything, samples


def check_png(side, result, height):
    if result.returncode:
        text = (result.stderr or result.stdout).decode("utf-8", "replace")
        raise RuntimeError(f"shot of {height} px exited {result.returncode}: {A.first_line(text)}")
    with open(side.cwd / "long.png", "rb") as png:
        head = png.read(24)
    size = struct.unpack(">II", head[16:24]) if len(head) == 24 else None
    if size != (WIDTH, height):
        raise RuntimeError(f"shot gave {size}, not {(WIDTH, height)}")


def shot_part(side, a, notes):
    site, server = Path(E.temp_dir("bykit-gaps-site-")), None
    for height in HEIGHTS:
        make_page(site / f"{height}.html", height)
    times = {height: [] for height in HEIGHTS}
    peaks = {height: [] for height in HEIGHTS}
    try:
        server = A.Server(("127.0.0.1", 0), functools.partial(A.Quiet, directory=str(site)))
        threading.Thread(target=server.serve_forever, daemon=True).start()

        def arguments(height):
            (side.cwd / "long.png").unlink(missing_ok=True)
            url = f"http://127.0.0.1:{server.server_port}/{height}.html"
            return ["shot", url, "--out", "long.png", "--full-page", "--size", f"{WIDTH}x900", "--timeout", "90"]

        def rounds(count):
            for i in range(count):
                turn = i % len(HEIGHTS)
                for height in HEIGHTS[turn:] + HEIGHTS[:turn]:  # no page always goes first
                    yield i, height, arguments(height)

        print("running shot, time", file=sys.stderr)
        for i, height, args in rounds(a.shot_warmup + a.shot_runs):
            t0 = time.perf_counter()
            r = side.call(args)
            dt = time.perf_counter() - t0
            check_png(side, r, height)
            if i >= a.shot_warmup:
                times[height].append(dt)
        sample = windows_sampler() if E.WIN else (memory if C.which("ps") else None)
        if sample:
            print("running shot, memory", file=sys.stderr)
            for _, height, args in rounds(a.memory_runs):
                r, own, everything, samples = run_sampled(side, args, sample)
                check_png(side, r, height)
                if not samples:
                    raise RuntimeError("no memory sample of bykit")
                peaks[height].append(dict(bykit=own, all=everything, samples=samples))
        else:
            notes.append("memory: skipped: needs `psutil` on Windows or `ps` on Linux/macOS")
    finally:
        if server:
            server.shutdown()
            server.server_close()
    return {f"{height} px": dict(height=height, width=WIDTH, pieces=-(-height // PIECE),
                                 time=A.stats(times[height]), memory_mib=peaks[height])
            for height in HEIGHTS}


def shot_report(rep, results, a):
    rep.title("shot --full-page, new bykit only (cold: one browser per call)",
              f"Every PNG had the right size. Time: {a.shot_runs} runs. Memory: {a.memory_runs} other runs.")
    rep.p("| page | pieces | median ms | p90 ms | min-max ms | bykit: median (highest) MiB "
          "| bykit + browser: median (highest) MiB | fewest samples |")
    rep.p("|---|---:|---:|---:|---:|---:|---:|---:|")
    for r in results.values():
        t, runs = r["time"], r["memory_mib"]
        peak = lambda key: (f"{statistics.median(m[key] for m in runs):,.0f} ({max(m[key] for m in runs):,.0f})"
                            if runs else "—")
        fewest = min((m["samples"] for m in runs), default="—")
        rep.p(f"| {r['width']}×{r['height']} px | {r['pieces']} | {C.ms(t['median'])} | {C.ms(t['p90'])} "
              f"| {C.ms(t['min'])}-{C.ms(t['max'])} | {peak('bykit')} | {peak('all')} | {fewest} |")


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("old", help="the old bykit binary (v0.2.5 in the other comparisons)")
    ap.add_argument("new", help="the new bykit binary")
    ap.add_argument("--part", action="append", choices=PARTS, help="run only this one (repeatable; default: both)")
    ap.add_argument("--runs", type=int, default=30, help="find: timed runs per binary and case")
    ap.add_argument("--warmup", type=int, default=3, help="find: untimed runs before them")
    ap.add_argument("--shot-runs", type=int, default=10, help="shot: timed runs per page")
    ap.add_argument("--shot-warmup", type=int, default=1, help="shot: untimed runs before them")
    ap.add_argument("--memory-runs", type=int, default=5, help="shot: runs per page with memory samples")
    ap.add_argument("--browser", help="browser for shot (default: BYKIT_BROWSER or the first one found)")
    ap.add_argument("--label", default="", help="text shown above every table")
    ap.add_argument("--out", help="write the markdown report here")
    ap.add_argument("--json", help="write the raw results (times in seconds, memory in MiB) here")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if min(a.runs, a.shot_runs, a.memory_runs) < 1 or min(a.warmup, a.shot_warmup) < 0:
        ap.error("runs must be at least 1 and warmups at least 0")
    for path in (a.old, a.new):
        if not Path(path).is_file():
            ap.error(f"not a file: {path}")
    E.exit_on_signals()
    parts = [p for p in PARTS if not a.part or p in a.part]
    browser = a.browser or E.find_browser()
    sides = [A.Side("old", str(Path(a.old).resolve()), browser), A.Side("new", str(Path(a.new).resolve()), browser)]
    info = E.environment(sides[1].binary, C.which("rg"), a.label, browser=E.browser_version(browser))
    info = {"bykit old": sides[0].version, "bykit new": sides[1].version, **{k: v for k, v in info.items() if k != "bykit"}}
    results, notes, failed = {}, [], []
    for part in parts:
        if part == "shot" and not browser:
            notes.append("shot: skipped: no Chromium-family browser found")
            continue
        try:
            results[part] = find_part(sides, a) if part == "find" else shot_part(sides[1], a, notes)
        except (RuntimeError, OSError, ValueError, subprocess.SubprocessError) as e:
            failed.append(E.scrub(f"{part}: failed: {e}"))
    rep = C.Report(a.label)
    rep.p("# Line ends in `find`, and long screenshots\n")
    rep.environment(info)
    if "find" in results:
        rep.p(f"- find: {a.runs} timed runs per binary after {a.warmup} warmups; the two alternate and swap which "
              "goes first; new - old = median of the per-round differences, with a 95% bootstrap interval")
    if "shot" in results:
        sampler = "psutil" if E.WIN else "ps"
        rep.p(f"- shot memory: the highest of the samples taken with `{sampler}`, {PAUSE * 1000:g} ms plus sampling time "
              "apart; short peaks can be missed. Memory that the browser's processes share counts once for each")
    A.report(rep, results.get("find", {}), [])
    if "shot" in results:
        shot_report(rep, results["shot"], a)
    for note in notes + failed:
        rep.p(f"\nNote: {note}.")
    if a.out:
        rep.save(a.out)
    if a.json:
        E.save_json(a.json, dict(environment=info, runs=a.runs, warmup=a.warmup, shot_runs=a.shot_runs,
                                 shot_warmup=a.shot_warmup, memory_runs=a.memory_runs, sample_pause=PAUSE,
                                 results=results, notes=notes, failed=failed))
    sys.exit(1 if failed or not all(r["match"] for r in results.get("find", {}).values()) else 0)


if __name__ == "__main__":
    main()
