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
    def __init__(self, old, suite, *, pair_paths=False, direct_git=None):
        super().__init__()
        self.old, self.suite = old, suite
        self.pair_paths = pair_paths
        self.direct_git = direct_git
        self.paired, self.rows = [], []
        self.failed = False

    def run(self, arms, env, runs, warm, probed=()):
        arms[:] = [a for a in arms if a.name.startswith(("bykit diff", "bykit read", "bykit replace", "git diff",
                                                         "bykit json", "bykit sql", "sqlite3"))
                   or a.name in ("bykit find --all", "rg -n", "python script", "python script (temp + fsync)",
                                 "node -e", "python -c", "jq")]
        self.new_only = False
        if not self.pair_paths and arms and arms[0].name == "bykit diff --name-only --all":
            # No equivalent in the old release. Validate against Git's fixture,
            # without inventing a before/after timing for a different command.
            self.new_only = True
            C.measure(arms, env, runs, warm)
            return
        if not arms or not arms[0].name.startswith("bykit"):
            arms.clear()  # Older releases have no path-only command.
            return
        candidate = arms[0]
        step, = candidate.steps
        old = C.Arm(candidate.name + " (before)", candidate.written, [dict(step, cmd=[self.old, *step["cmd"][1:]])],
                    before=candidate.before, check=candidate.check, validate=candidate.validate)
        arms.insert(0, old)
        expected = set()
        direct = None
        git_outputs = set()
        if self.direct_git and candidate.name.startswith("bykit diff "):
            git, = [a for a in arms if a.name.startswith("git diff ")]
            git_step, = git.steps
            direct = C.Arm(candidate.name + " (direct Git)", candidate.written,
                           [dict(step, env=dict(env, BYKIT_GIT=self.direct_git))], validate=candidate.validate)
            raw = C.Arm(git.name + " (direct Git)", git.written,
                        [dict(git_step, cmd=[self.direct_git, *git_step["cmd"][1:]])], validate=git.validate)
            arms.extend([direct, raw])

        def once(arm, env):
            result = C.run_once(arm, env)
            if arm in (old, candidate, direct):
                expected.add(result[1:])
            if self.direct_git and arm.name.startswith("git diff "):
                git_outputs.add(result[1:])
            return result

        C.measure(arms, env, runs, warm, once=once, probed=probed, mirrored=True)
        self.same = len(expected) == 1 and len(git_outputs) <= 1
        self.git_pairs = [(candidate, direct), (git, raw)] if direct else []
        self.runs = runs
        self.warm = warm + bool(probed)

    def table(self, title, arms, *args, **kwargs):
        if not arms:
            return []
        results = super().table(title, arms, *args, **kwargs)
        title = title.replace("`", "")
        if self.new_only:
            self.failed |= not all(r.get("eligible") for r in results)
            self.rows.extend(record(self.suite, title, self.scale, r) for r in results)
            return results
        before, after = arms[:2]
        ok = (self.same and all(len(a.times) == self.runs for a in (before, after))
              and all(len(a.times) == self.runs for pair in self.git_pairs for a in pair)
              and any(not r["arm"].startswith("bykit") and r.get("eligible") for r in results)
              and all(r.get("eligible") or (not r["arm"].startswith("bykit")
                                           and r.get("skipped", "").startswith("skipped:")) for r in results))
        self.failed |= not ok
        entry = dict(workload=title, scale=self.scale, warmups=self.warm,
                     identicalOutput=self.same, passed=ok, before=results[0],
                     beforeMs=[round(t * 1000, 3) for t in before.times],
                     afterMs=[round(t * 1000, 3) for t in after.times])
        if ok:
            entry["pairedDeltaMs"] = [round(t * 1000, 3) for t in ab.paired_difference(before.times, after.times)]
            if self.git_pairs:
                entry["directGit"] = [
                    dict(arm=a.name, defaultMs=[round(t * 1000, 3) for t in a.times],
                         directMs=[round(t * 1000, 3) for t in b.times],
                         pairedDeltaMs=[round(t * 1000, 3) for t in ab.paired_difference(a.times, b.times)])
                    for a, b in self.git_pairs
                ]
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
    parser.add_argument("--new-modes", action="store_true", help="Also check read -cs, diff --name-only, diff --tree and replace --quiet")
    parser.add_argument("--pair-paths", action="store_true",
                        help="Compare diff --name-only on both builds when both support it")
    parser.add_argument("--direct-git", type=Path,
                        help="Also run the candidate and Git with this exact executable for each diff task")
    options = parser.parse_args()
    selected = set(options.only.split(","))
    if not selected <= {"find", "symbol", "diff", "replace", "json", "missing", "sql"} or min(options.runs, options.edits) < 1:
        parser.error("Choose find,symbol,diff,replace,json,missing,sql and positive run counts")
    E.check_python()
    E.exit_on_signals()
    old, new = (str(p.resolve(strict=True)) for p in (options.old, options.new))
    C.RG = C.which("rg")
    env = C.R.make_env()
    direct = str(options.direct_git.resolve(strict=True)) if options.direct_git else None
    if direct and env.get("BYKIT_GIT"):
        parser.error("Unset BYKIT_GIT for the default Git comparison")
    check = Check(old, options.suite, pair_paths=options.pair_paths, direct_git=direct)
    hashes = {side: hashlib.sha256(Path(binary).read_bytes()).hexdigest()
              for side, binary in (("before", old), ("after", new))}
    versions = {"bykit": E.version([new, "--version"]) + " (local " + hashes["after"][:8] + ")",
                "git": E.version(["git", "--version"]), "python": E.version([sys.executable, "--version"]),
                "rg": E.version([C.RG, "--version"]) if C.RG else None}
    for tool in ("sqlite3", "node", "jq"):
        if binary := C.which(tool):
            versions[tool] = E.version([binary, "--version"])
    if direct:
        versions["directGit"] = E.version([direct, "--version"])
        hashes["directGit"] = hashlib.sha256(Path(direct).read_bytes()).hexdigest()
        hashes["git"] = hashlib.sha256(Path(C.which("git")).read_bytes()).hexdigest()
    for name, scale in C.SCALES.items():
        check.scale = name
        ws = Path(E.temp_dir("bykit-check-"))
        try:
            info = C.gen_workspace(ws, scale)
            shared = ws, info, new, env, check
            if "find" in selected:
                C.task_find(*shared, options.runs, 2, runner=check.run)
            if "symbol" in selected:
                C.task_symbol(*shared, options.runs, 2, scale, runner=check.run, compact=options.new_modes)
            if "diff" in selected:
                C.task_diff(*shared, options.runs, 2, scale, runner=check.run,
                            names=options.new_modes or options.pair_paths)
            if "json" in selected:
                C.task_json(*shared, options.runs, 2, runner=check.run)
            if "missing" in selected:
                C.task_missing(*shared, options.runs, 2, runner=check.run)
            if "sql" in selected:
                C.task_sql(*shared, options.runs, 2, scale, runner=check.run)
            if "replace" in selected:
                settle = 5.0 if C.WIN and check.scale == "large" else 0.0
                C.task_replace(*shared, options.edits, 1, settle=settle, runner=check.run, quiet=options.new_modes)
        finally:
            E.remove_tree(ws)
    C.contracts.audit(check.rows)
    E.save_json(options.out, {"versions": versions, "sha256": hashes, "previousVersion": E.version([old, "--version"]),
                             "process accounting": E.PROCESS_ACCOUNTING, "pairedOrder": "mirrored rotation",
                             "paired": check.paired, "rows": check.rows})
    for p in check.paired:
        print(p["scale"], p["workload"], p.get("pairedDeltaMs", "CHECK FAILED"))
    return int(check.failed)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
