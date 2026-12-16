"""Counterbalanced single-prompt trials. No provider calls or global setup."""
import hashlib
import json
from pathlib import Path
import shutil

import agent_trial as first

OUT = first.ROOT / "target/model-repeat"
MODELS = {"s": "gpt-6.2-sol", "o": "claude-opus-5-5", "n": "gemini-4-neon-medium"}
TASKS = {"1":"settings.json production TR ücretleri: {\"feeBps\":number,\"fixed\":number}","2":"ledger.db sales, settings.json ve settle.ts kurallarıyla Şubat 2026 production TR mağaza ödemelerini hesapla. En yüksek toplam (eşitlikte alfabetik ilk), o mağazanın uygun satış adedi ve tutarı, tüm mağazaların toplamı, küçük para biriminde: {\"store\":string,\"count\":number,\"payout\":number,\"allStores\":number}"}
PREFIX = "Tek görev. Yalnız terminal: python bench/trial.py {key} {route}. Başka okuma, skill, bellek, MCP yok. Sadece JSON."
ROUTE = {"a":"<jq|cat|rg|sed|sqlite3> ARGS","b":"bykit <json|read|find|sql|batch> ARGS (batch tek JSON dizisi)"}


def plan(model):
    for n in range(1, 11):
        tasks = "12" if n % 4 in (1, 2) else "21"
        for task in tasks:
            for arm in ("ab" if (n + int(task)) % 2 == 0 else "ba"):
                key = f"r2{model}{n:02}{task}{arm}"
                yield key, PREFIX.format(key=key, route=ROUTE[arm]) + "\n" + TASKS[task]


def prepare():
    source = first.OUT / "reference"
    manifest = json.loads((first.OUT / "manifest.json").read_text())
    binary = first.OUT / first.EXE.name
    if first.hashes(source) != manifest["files"] or hashlib.sha256(binary.read_bytes()).hexdigest() != manifest["bykit"]:
        raise SystemExit("The frozen first trial has changed")
    OUT.mkdir(exist_ok=False)
    shutil.copy2(binary, OUT / binary.name)
    for model in MODELS:
        entries = dict(plan(model))
        for key in entries:
            shutil.copytree(source, OUT / key / "work")
        (OUT / (model + ".txt")).write_text("\n".join(entries), encoding="utf8")
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    prepare()
