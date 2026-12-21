"""Record paired AI trials. Only --live can spend model quota."""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import ai_compare

ROOT = Path(__file__).resolve().parents[1]
MODELS = {
    "gpt-6.1-terra": "terra",
    "gpt-6.3-astra": "astra",
    "gemini-4-neon-low": "neon-checked",
    "gemini-helium-low": "helium-checked",
}
ROUNDS = 2
QUICK_MODEL = "gpt-6.1-terra"
# Windows package from the five-platform build, pinned independently of
# the earlier full CLI matrix. Only the two MCP descriptions changed.
QUICK_0433_SHA = "1b6c9283192b792e7554a084f09e0b20b50c149378f27fbbe5138c46875785b4"
COLUMNS = (
    "uncached",
    "cached",
    "output",
    "wallMs",
    "tools",
    "bykit",
    "correct",
    "failedCommands",
    "unknownExits",
)


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def record(directory, version, binary, *, quick=False):
    """Require the complete matrix, including misses. Do not export command text."""
    cases = {}
    fixtures, common, guidance = set(), set(), set()
    rounds = 1 if quick else ROUNDS
    for model in ([QUICK_MODEL] if quick else MODELS):
        folder = MODELS[model]
        paired = ai_compare.compare_rounds(directory / folder, rounds)
        cases[model] = {}
        for arm, rows in paired["trials"].items():
            for row in rows:
                if (
                    row["requestedModel"] != model
                    or row["effort"] != "low"
                    or row["tempPolicy"] != "private"
                    or row["binary"] != (binary if arm == "new" else None)
                ):
                    raise ValueError(
                        f"Different model, binary, effort or temp policy in {folder}"
                    )
                if row["task"] == "sql" and row.get("sqlRuntime") != "staged":
                    raise ValueError("Missing staged Windows SQL runtime")
                fixtures.add(row["fixture"])
                (common if arm == "raw" else guidance).add(row["guidance"])
                commands, exits = ai_compare.command_results(row)
                if exits is None or len(exits) != len(commands):
                    raise ValueError("Missing command outcomes")
                case = cases[model].setdefault(row["task"], {"raw": [], "new": []})
                case[arm].append(
                    [
                        row["uncachedInput"],
                        row["cached_input_tokens"],
                        row["output_tokens"],
                        row["timing"]["wallMs"],
                        row["toolCalls"],
                        len(row["bykitCalls"]),
                        int(row["correct"]),
                        sum(c is not None and c != 0 for c in exits),
                        exits.count(None),
                    ]
                )
    if len(fixtures) != 1 or len(common) != 1 or len(guidance) != 1:
        raise ValueError("Mixed fixtures or instructions")
    shared = common.pop()
    hint = guidance.pop()
    if shared != ai_compare.COMMON_GUIDANCE or not hint.startswith(shared + "\n"):
        raise ValueError("Mismatched shared instructions")
    return {
        "version": version,
        "binary": binary,
        "effort": "low",
        "rounds": rounds,
        "fixture": fixtures.pop(),
        "prompts": digest(ai_compare.SCENARIOS),
        "common": digest(shared),
        "guidance": digest(hint),
        "columns": list(COLUMNS),
        "cases": cases,
    }


def validate(data, version, sha, *, quick=False):
    rounds = 1 if quick else ROUNDS
    if set(data) != {
        "version",
        "binary",
        "effort",
        "rounds",
        "fixture",
        "prompts",
        "common",
        "guidance",
        "columns",
        "cases",
    }:
        raise ValueError("Unexpected fields in public AI record")
    if (
        data["version"] != version
        or data["binary"] != sha
        or data["effort"] != "low"
        or data["rounds"] != rounds
        or data["columns"] != list(COLUMNS)
        or set(data["cases"]) != ({QUICK_MODEL} if quick else set(MODELS))
        or data["prompts"] != digest(ai_compare.SCENARIOS)
    ):
        raise ValueError(
            "Wrong AI release, executable, model, effort, rounds or prompts"
        )
    for key in ("fixture", "binary", "common", "guidance"):
        if not re.fullmatch("[a-f0-9]{64}", data[key]):
            raise ValueError(f"Invalid AI {key} digest")
    for model, tasks in data["cases"].items():
        if set(tasks) != set(ai_compare.SCENARIOS):
            raise ValueError(f"Incomplete AI tasks for {model}")
        observed = False
        for name, arms in tasks.items():
            if set(arms) != {"raw", "new"}:
                raise ValueError("Expected both control and Bykit")
            for arm, rows in arms.items():
                if not isinstance(rows, list) or len(rows) != rounds:
                    raise ValueError(f"Incomplete AI trials for {model} {name}")
                for row in rows:
                    if (
                        not isinstance(row, list)
                        or len(row) != len(COLUMNS)
                        or any(type(n) is not int or n < 0 for n in row)
                    ):
                        raise ValueError("Invalid AI counters")
                    uncached, cached, output, ms, tools, used, ok, _, _ = row
                    if not (
                        uncached + cached and output and ms and tools
                    ) or ok not in (0, 1):
                        raise ValueError(f"Missing AI evidence for {model} {name}")
                    if arm == "raw" and used:
                        raise ValueError("Bykit in AI control")
                    observed |= bool(used)
        if not observed:
            raise ValueError(f"No Bykit use in any enabled trial for {model}")


def live(directory, codex, sha, model_filter=None, *, quick=False):
    if quick:
        if model_filter:
            raise ValueError("Quick trials have a fixed model")
        model_filter = QUICK_MODEL
    selected = [model_filter] if model_filter else list(MODELS)
    if sys.platform != "win32" or any(m not in MODELS for m in selected):
        raise ValueError("Expected a supported model on Windows")
    if any(m.startswith("gpt-") for m in selected) and not (codex and codex.is_file()):
        raise ValueError("Supply --codex PATH to native codex.exe")
    if any(m.startswith("gemini-") for m in selected) and not shutil.which("agy.exe"):
        raise ValueError("Expected agy.exe on PATH")
    directory.mkdir(parents=True, exist_ok=True)
    binary = directory / "bykit.exe"
    if not binary.exists():
        shutil.copy2(ROOT / "target/release/bykit.exe", binary)
    if hashlib.sha256(binary.read_bytes()).hexdigest() != sha:
        raise ValueError(
            "Trial binary differs from the Windows measurement. Use a fresh directory."
        )
    for index, (model, folder) in enumerate(MODELS.items()):
        # Filtering must not change which arm runs first.
        if model not in selected:
            continue
        suite = directory / folder
        suite.mkdir(exist_ok=True)
        cmd = [sys.executable]
        if model.startswith("gpt-"):
            cmd += [str(ROOT / "bench/ai_compare.py"), "--codex", str(codex)]
        else:
            cmd += [str(ROOT / "bench/ai_antigravity.py")]
        for iteration in range(1, (1 if quick else ROUNDS) + 1):
            for pos, task in enumerate(ai_compare.SCENARIOS):
                order = (
                    ("raw", "new") if (index + iteration + pos) % 2 else ("new", "raw")
                )
                for arm in order:
                    path = suite / f"{iteration}-{arm}-{task}.json"
                    if path.exists():
                        check_answer(path)
                        continue
                    extra = [] if arm == "raw" else ["--binary", str(binary)]
                    subprocess.run(
                        [
                            *cmd,
                            "--live",
                            "--effort",
                            "low",
                            "--model",
                            model,
                            "--task",
                            task,
                            "--output",
                            str(path),
                            *extra,
                        ],
                        check=True,
                    )
                    check_answer(path)


def check_answer(path):
    if json.loads(path.read_bytes()).get("correct") is not True:
        raise ValueError(
            f"Incorrect answer in {path}. Retained trial. Stopping paid runs."
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "directory", type=Path, help="Four folders of raw and new trial JSON"
    )
    parser.add_argument(
        "--development",
        action="store_true",
        help="Save a dev reference under its binary fingerprint, never a release",
    )
    parser.add_argument(
        "--live", action="store_true", help="Spend model quota on up to 128 prompts"
    )
    parser.add_argument(
        "--quick", action="store_true", help="One Terra round, 16 prompts with --live"
    )
    parser.add_argument("--codex", type=Path, help="Native codex.exe for --live")
    parser.add_argument(
        "--live-model",
        choices=MODELS,
        help="Run only this model and retain the private trials. No publishable record.",
    )
    args = parser.parse_args()
    if args.quick and args.live_model:
        parser.error("--quick fixes the model to Terra")
    if args.live_model and not args.live:
        parser.error("--live-model requires --live")
    binary = (
        ROOT / "target/release/bykit.exe" if args.live else args.directory / "bykit.exe"
    )
    sha = hashlib.sha256(binary.read_bytes()).hexdigest()
    if args.development:
        version = "dev-" + sha[:12]
    else:
        measured = json.loads(
            (ROOT / "bench/results/current/windows/bgrep.json").read_bytes()
        )
        version = measured["versions"]["bykit"].removeprefix("bykit ")
        expected = (
            QUICK_0433_SHA if args.quick and version == "0.4.33"
            else measured["sha256"]["bykit"]
        )
        if expected != sha or not re.fullmatch(
            r"\d+\.\d+\.\d+", version
        ):
            parser.error("Use the same bykit.exe as the Windows release suite")
    path = ROOT / "bench/results/ai" / (version + (".quick.json" if args.quick else ".json"))
    if args.live:
        if path.exists():
            parser.error(f"Already recorded {path}. No paid trials started.")
        live(args.directory, args.codex, sha, args.live_model, quick=args.quick)
        if args.live_model:
            print(
                "Private model trials saved. Import all four models to create a release record."
            )
            return
    data = record(args.directory, version, sha, quick=args.quick)
    validate(data, version, sha, quick=args.quick)
    path.parent.mkdir(exist_ok=True)
    content = json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n"
    if path.exists() and path.read_text(encoding="utf8") != content:
        parser.error(
            f"{path} already exists with different measurements. Preserve the original."
        )
    path.write_text(content, encoding="utf8", newline="\n")
    print(path)


if __name__ == "__main__":
    main()
