"""Measure a test summary separately from equivalent-output comparisons."""
import argparse
import hashlib
from pathlib import Path
import statistics
import sys
import tempfile

import benchenv as E
import compare as C
from compare_rivals import generic_fixture
from publish_matrix import record
from run import make_env


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bykit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    binary = str(args.bykit.resolve(strict=True))
    version = E.version([binary, "--version"])
    env = make_env()
    rows = []
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        errors = generic_fixture(root, 5000)
        required = [f"FAIL tests/unit/case_{i}.test.ts > handles input {i}\n{error}"
                    for i, error in errors.items()] + ["Tests  3 failed | 4997 passed (5000)"]
        arms = [C.Arm(name, C.T(command), [dict(cmd=[*prefix, sys.executable, "fake_test.py"], cwd=root)])
                for name, command, prefix in [
                    ("bykit run --", "bykit run -- python fake_test.py", [binary, "run", "--"]),
                    ("raw output", "python fake_test.py", [])]]
        counts = {a: [] for a in arms}

        def checked(arm, env):
            elapsed, output, code = result = C.run_once(arm, env)
            if code != 1 or not all(item in output.replace("\r\n", "\n") for item in required):
                raise ValueError(f"{arm.name} did not preserve the failure details, totals or exit code")
            counts[arm].append(C.T(output))
            return result

        C.measure(arms, env, args.runs, 2, once=checked)
        for arm in arms:
            if arm.skip or len(counts[arm]) != args.runs + 2:
                raise ValueError(arm.skip or "missing run")
            arm.tokens = counts[arm][2:]
            output = statistics.median(arm.tokens)
            row = record("Log summary", "Generic test log (5,000 tests, 3 failures)", "large",
                         dict(arm=arm.name, written=arm.written, output=output, total=arm.written + output,
                              correct=f"{args.runs + 2}/{args.runs + 2} runs", samples=args.runs,
                              validation="test-summary",
                              median=statistics.median(arm.times), p90=max(arm.times),
                              raw=E.raw_samples(arm)))
            rows.append(row)
    E.save_json(args.out, {"versions": {"bykit": version}, "sha256": hashlib.sha256(args.bykit.read_bytes()).hexdigest(),
                           "runs": {a.name: counts[a] for a in arms}, "rows": rows})


if __name__ == "__main__":
    main()
