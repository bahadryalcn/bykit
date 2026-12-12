"""Interleave two local builds and a reference tool on the same checked CLI fixtures.

python bench/check_cli.py OLD NEW --out check.json
The rows are a publish_matrix supplement for NEW. The separate "paired" section
retains the OLD measurements and per-round differences without double-counting
two builds as two competitors.
"""
import argparse
import hashlib
import sys
from pathlib import Path

import ab
import benchenv as E
import compare as C
from publish_matrix import record


class Check(C.Report):
    def __init__(self, old, suite):
        super().__init__()
        self.old, self.suite = old, suite
        self.paired, self.rows = [], []
        self.failed = False

    def run(self, arms, env, runs, warm, probed=()):
        arms[:] = [a for a in arms if a.name.startswith(("bykit diff", "bykit read", "bykit replace", "git diff"))
                   or a.name in ("bykit find --all", "rg -n", "python script")]
        if not arms or not arms[0].name.startswith("bykit"):
            arms.clear()  # Path listing has no Bykit equivalent.
            return
        candidate = arms[0]
        step, = candidate.steps
        old = C.Arm(candidate.name + " (before)", candidate.written, [dict(step, cmd=[self.old, *step["cmd"][1:]])],
                    before=candidate.before, check=candidate.check, validate=candidate.validate)
        arms.insert(0, old)
        expected = set()

        def once(arm, env):
            result = C.run_once(arm, env)
            if arm in (old, candidate):
                expected.add(result[1:])
            return result

        C.measure(arms, env, runs, warm, once=once, probed=probed)
        self.same = len(expected) == 1
        self.warm = warm + bool(probed)

    def table(self, title, arms, *args, **kwargs):
        if not arms:
            return []
        results = super().table(title, arms, *args, **kwargs)
        title = title.replace("`", "")
        before, after = arms[:2]
        ok = self.same and len(results) >= 3 and all(r.get("eligible") for r in results)
        self.failed |= not ok
        entry = dict(workload=title, scale=self.scale, warmups=self.warm,
                     identicalOutput=self.same, passed=ok, before=results[0],
                     beforeMs=[round(t * 1000, 3) for t in before.times],
                     afterMs=[round(t * 1000, 3) for t in after.times])
        if ok:
            entry["pairedDeltaMs"] = [round(t * 1000, 3) for t in ab.paired_difference(before.times, after.times)]
        self.paired.append(entry)
        for result in results[1:]:
            row = record(self.suite, title, self.scale, result)
            if result is results[1] and ok:
                row["pairedDeltaMs"] = entry["pairedDeltaMs"]
                row["previousMedianMs"] = round(results[0]["median"] * 1000, 2)
            self.rows.append(row)
        return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--runs", type=int, default=21)
    parser.add_argument("--edits", type=int, default=7)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--suite", default="Local CLI build")
    parser.add_argument("--only", default="find,symbol,diff,replace")
    options = parser.parse_args()
    selected = set(options.only.split(","))
    if not selected <= {"find", "symbol", "diff", "replace"} or min(options.runs, options.edits) < 1:
        parser.error("Choose find,symbol,diff,replace and positive run counts")
    E.check_python()
    E.exit_on_signals()
    old, new = (str(p.resolve(strict=True)) for p in (options.old, options.new))
    C.RG = C.which("rg")
    env = C.R.make_env()
    check = Check(old, options.suite)
    hashes = {side: hashlib.sha256(Path(binary).read_bytes()).hexdigest()
              for side, binary in (("before", old), ("after", new))}
    versions = {"bykit": E.version([new, "--version"]) + " (local " + hashes["after"][:8] + ")",
                "git": E.version(["git", "--version"]), "python": E.version([sys.executable, "--version"]),
                "rg": E.version([C.RG, "--version"]) if C.RG else None}
    for name, scale in C.SCALES.items():
        check.scale = name
        ws = Path(E.temp_dir("bykit-check-"))
        try:
            info = C.gen_workspace(ws, scale)
            shared = ws, info, new, env, check
            if "find" in selected:
                C.task_find(*shared, options.runs, 2, runner=check.run)
            if "symbol" in selected:
                C.task_symbol(*shared, options.runs, 2, scale, runner=check.run)
            if "diff" in selected:
                C.task_diff(*shared, options.runs, 2, scale, runner=check.run)
            if "replace" in selected:
                settle = 5.0 if C.WIN and check.scale == "large" else 0.0
                C.task_replace(*shared, options.edits, 1, settle=settle, runner=check.run)
        finally:
            E.remove_tree(ws)
    C.contracts.audit(check.rows)
    E.save_json(options.out, {"versions": versions, "sha256": hashes, "process accounting": E.PROCESS_ACCOUNTING,
                             "paired": check.paired, "rows": check.rows})
    for p in check.paired:
        print(p["scale"], p["workload"], p.get("pairedDeltaMs", "CHECK FAILED"))
    return int(check.failed)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
