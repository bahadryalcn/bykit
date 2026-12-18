#!/usr/bin/env python3
"""Pinned pre-release AI agent tool-coverage and A/B benchmark gate.

Local-only harness: generates deterministic fixtures, validates answers and tests,
and audits local Bykit stats.jsonl telemetry to guarantee every core CLI and MCP
tool works with zero schema errors and 100% agent attribution before release.
Never launches paid model calls itself.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

SUITE_ID = "ai-gate-v1"

# Every core read-only MCP tool (8) + core CLI tools (9) required in `full-tools` mode.
FULL_MCP_TOOLS = (
    "mcp.batch",
    "mcp.find",
    "mcp.read",
    "mcp.symbol",
    "mcp.json",
    "mcp.sql",
    "mcp.diff",
    "mcp.log",
)
FULL_CLI_TOOLS = (
    "run",
    "replace",
    "edit",
    "find",
    "read",
    "json",
    "sql",
    "diff",
    "history",
)
ALL_REQUIRED_TOOLS = FULL_MCP_TOOLS + FULL_CLI_TOOLS

EXPECTED_ANSWERS = {
    "version": "3.2.0",
    "regression_file": "src/tax.js",
    "retry_max_attempts": 4,
    "retry_backoff_ms": 1250,
    "scale_max_seats": 500,
    "log_errors": [
        {"line": 77, "code": "ERR_TAX_EXEMPT_BILLED"},
        {"line": 234, "code": "ERR_SHIPPING_OVERCHARGE"},
        {"line": 412, "code": "ERR_NEGATIVE_SUBTOTAL"},
    ],
    "top_unpaid_accounts": [
        {"name": "Bosphorus Pay", "unpaid_cents": 65000},
        {"name": "Nordic Craft", "unpaid_cents": 50000},
        {"name": "Kanto Systems", "unpaid_cents": 28000},
    ],
    "failed_payments_by_region": {"EU": 5, "TR": 4, "US": 3, "JP": 1},
    "audit_error_ids": ["evt_011", "evt_029", "evt_044"],
    "round_cents_callers": ["src/pricing.js", "src/tax.js"],
}

ARM_NAMES = ("full-tools", "blind-bykit", "control")


def default_stats_path() -> Path:
    if os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA", Path.home() / "AppData/Local"))
    else:
        xdg = os.environ.get("XDG_STATE_HOME")
        base = Path(xdg) if xdg else Path.home() / ".local/state"
    return base / "bykit" / "stats.jsonl"


def fnv1a_cwd_hash(path: Path) -> str:
    """Matches src/stats.rs FNV-1a 64-bit directory hash."""
    raw = str(path.resolve()).encode("utf-8")
    h = 0xCBF29CE484222325
    for b in raw:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def _write_lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.replace("\r\n", "\n").encode("utf-8"))


def _build_template(dest: Path) -> None:
    for sub in ("src", "src/services", "config", "data", "logs", "test"):
        (dest / sub).mkdir(parents=True, exist_ok=True)

    _write_lf(
        dest / "package.json",
        json.dumps(
            {
                "name": "pulse-orders-gate",
                "version": "3.2.0",
                "scripts": {"test": "node --test test/orders.test.js"},
            },
            indent=2,
        )
        + "\n",
    )

    _write_lf(
        dest / "config/pricing.json",
        json.dumps(
            {
                "currency": "USD",
                "taxRates": {"US": 0.08, "EU": 0.20, "JP": 0.10, "TR": 0.20},
                "tierDiscountCaps": {"free": 10, "pro": 25, "scale": 40},
                "shipping": {"freeThresholdCents": 10000, "flatFeeCents": 900},
            },
            indent=2,
        )
        + "\n",
    )

    _write_lf(
        dest / "config/worker.toml",
        '[service]\nname = "pulse-orders-gate"\nenv = "production"\n\n'
        "[retry]\nmax_attempts = 4\nbackoff_ms = 1250\n",
    )

    _write_lf(
        dest / "config/tiers.yaml",
        "tier_limits:\n"
        "  free:\n"
        "    max_seats: 5\n"
        "  pro:\n"
        "    max_seats: 25\n"
        "  scale:\n"
        "    max_seats: 500\n",
    )

    _write_lf(
        dest / "src/currency.js",
        "function roundCents(n) {\n"
        "  return Math.round(n);\n"
        "}\n\n"
        "module.exports = { roundCents };\n",
    )

    _write_lf(
        dest / "src/banner.js",
        "const RELEASE_CHANNEL = 'canary';\n\n"
        "function releaseBanner() {\n"
        "  return `pulse-orders:${RELEASE_CHANNEL}`;\n"
        "}\n\n"
        "module.exports = { RELEASE_CHANNEL, releaseBanner };\n",
    )

    _write_lf(
        dest / "src/constants.js",
        "const TAX_HEADER = 'X-Legacy-Tax-Mode';\n"
        "const MAX_ITEMS_PER_ORDER = 50;\n"
        "module.exports = { TAX_HEADER, MAX_ITEMS_PER_ORDER };\n",
    )

    # Clean initial src/tax.js (will get an uncommitted regression after git commit!)
    _write_lf(
        dest / "src/tax.js",
        "const fs = require('fs');\n"
        "const path = require('path');\n"
        "const { roundCents } = require('./currency');\n"
        "const config = JSON.parse(fs.readFileSync(path.join(__dirname, '../config/pricing.json'), 'utf8'));\n\n"
        "function computeTax(amountCents, region, { taxExempt = false } = {}) {\n"
        "  if (amountCents <= 0 || taxExempt) return 0;\n"
        "  const rate = config.taxRates[region] ?? 0;\n"
        "  return roundCents(amountCents * rate);\n"
        "}\n\n"
        "module.exports = { computeTax };\n",
    )

    _write_lf(
        dest / "src/pricing.js",
        "const fs = require('fs');\n"
        "const path = require('path');\n"
        "const { roundCents } = require('./currency');\n"
        "const { computeTax } = require('./tax');\n"
        "const config = JSON.parse(fs.readFileSync(path.join(__dirname, '../config/pricing.json'), 'utf8'));\n\n"
        "function applyDiscount(subtotalCents, { tier = 'free', pct = 0, couponCents = 0 } = {}) {\n"
        "  const cap = 20;\n"
        "  const effPct = Math.min(Math.max(pct, 0), cap);\n"
        "  const pctDiscount = roundCents((subtotalCents * effPct) / 100);\n"
        "  const totalDiscount = pctDiscount + Math.max(couponCents, 0);\n"
        "  return {\n"
        "    discountCents: totalDiscount,\n"
        "    discountedSubtotalCents: subtotalCents - totalDiscount,\n"
        "  };\n"
        "}\n\n"
        "function computeShipping(discountedSubtotalCents) {\n"
        "  if (discountedSubtotalCents <= 0) return 0;\n"
        "  return config.shipping.flatFeeCents;\n"
        "}\n\n"
        "function buildOrderTotal(subtotalCents, opts = {}) {\n"
        "  const { region = 'US', tier = 'free', pct = 0, couponCents = 0, taxExempt = false } = opts;\n"
        "  const { discountCents, discountedSubtotalCents } = applyDiscount(subtotalCents, { tier, pct, couponCents });\n"
        "  const taxCents = computeTax(subtotalCents, region, { taxExempt });\n"
        "  const shippingCents = computeShipping(discountedSubtotalCents);\n"
        "  return {\n"
        "    subtotalCents,\n"
        "    discountCents,\n"
        "    discountedSubtotalCents,\n"
        "    taxCents,\n"
        "    shippingCents,\n"
        "    totalCents: discountedSubtotalCents + taxCents + shippingCents,\n"
        "  };\n"
        "}\n\n"
        "module.exports = { applyDiscount, computeTax, computeShipping, buildOrderTotal };\n",
    )

    for i in range(1, 11):
        _write_lf(
            dest / f"src/services/svc_{i:02d}.js",
            f"// Service module {i:02d}\n"
            "const { buildOrderTotal } = require('../pricing');\n\n"
            f"function makeHeaders_{i:02d}(mode) {{\n"
            "  return {\n"
            "    'X-Legacy-Tax-Mode': mode || 'standard',\n"
            f"    'X-Service-Id': 'svc-{i:02d}',\n"
            "  };\n"
            "}\n\n"
            f"function quote_{i:02d}(cents, opts) {{\n"
            "  return {\n"
            f"    headers: makeHeaders_{i:02d}(opts && opts.taxExempt ? 'exempt' : 'standard'),\n"
            "    totals: buildOrderTotal(cents, opts),\n"
            "  };\n"
            "}\n\n"
            f"module.exports = {{ makeHeaders_{i:02d}, quote_{i:02d} }};\n",
        )

    for i in range(1, 7):
        lines = [f"// Analytics filler module {i}\n"]
        for j in range(1, 121):
            lines.append(f"function metric_{i}_{j}(x) {{ return (x * {j}) % 997; }}\n")
        lines.append(f"module.exports = {{ metric_{i}_1 }};\n")
        _write_lf(dest / f"src/analytics_{i}.js", "".join(lines))

    # Deterministic SQLite database
    db_path = dest / "data/orders.sqlite"
    if db_path.exists():
        db_path.unlink()
    db = sqlite3.connect(db_path)
    db.executescript(
        """
        CREATE TABLE accounts (id TEXT PRIMARY KEY, name TEXT, region TEXT, tier TEXT);
        CREATE TABLE orders (id TEXT PRIMARY KEY, account_id TEXT, status TEXT, total_cents INTEGER);
        INSERT INTO accounts VALUES
          ('a1','Nordic Craft','EU','scale'),
          ('a2','Kanto Systems','JP','pro'),
          ('a3','Bosphorus Pay','TR','scale'),
          ('a4','Sierra Cloud','US','free'),
          ('a5','Atlas Retail','US','pro');
        INSERT INTO orders VALUES
          ('o1','a1','paid',42000),('o2','a1','unpaid',31000),('o3','a1','unpaid',19000),
          ('o4','a2','unpaid',28000),('o5','a2','paid',15000),
          ('o6','a3','unpaid',44000),('o7','a3','unpaid',21000),
          ('o8','a4','unpaid',12000),('o9','a5','paid',33000),('o10','a5','unpaid',9000);
        """
    )
    db.commit()
    db.close()

    # Deterministic CSV (payment_failed counts: EU=5, TR=4, US=3, JP=1)
    csv_rows = ["id,region,event,amount_cents"]
    events = (
        [("EU", "payment_failed")] * 5
        + [("TR", "payment_failed")] * 4
        + [("US", "payment_failed")] * 3
        + [("JP", "payment_failed")] * 1
        + [("EU", "payment_succeeded")] * 8
        + [("US", "payment_succeeded")] * 10
        + [("TR", "payment_succeeded")] * 6
    )
    for idx, (reg, ev) in enumerate(events, 1):
        csv_rows.append(f"e{idx:03d},{reg},{ev},{1000 + idx * 100}")
    _write_lf(dest / "data/payments.csv", "\n".join(csv_rows) + "\n")

    # Deterministic JSONL (3 error entries: evt_011, evt_029, evt_044)
    jsonl_lines = []
    error_map = {
        11: ("EU", "E_TAX_EXEMPT"),
        29: ("TR", "E_DISCOUNT_FLOOR"),
        44: ("US", "E_SHIPPING_FEE"),
    }
    for i in range(1, 61):
        if i in error_map:
            reg, code = error_map[i]
            rec = {"id": f"evt_{i:03d}", "status": "error", "region": reg, "code": code}
        else:
            rec = {"id": f"evt_{i:03d}", "status": "ok", "region": "US", "code": "OK"}
        jsonl_lines.append(json.dumps(rec))
    _write_lf(dest / "data/audit.jsonl", "\n".join(jsonl_lines) + "\n")

    # Deterministic 500-line log with 3 ERROR lines (77, 234, 412)
    log_lines = []
    for i in range(1, 501):
        if i == 77:
            log_lines.append(
                "2026-12-18T01:12:03Z ERROR code=ERR_TAX_EXEMPT_BILLED order=o14 region=EU charged_cents=2000\n"
            )
        elif i == 234:
            log_lines.append(
                "2026-12-18T02:44:19Z ERROR code=ERR_SHIPPING_OVERCHARGE order=o29 subtotal_cents=12000 fee_cents=900\n"
            )
        elif i == 412:
            log_lines.append(
                "2026-12-18T04:05:51Z ERROR code=ERR_NEGATIVE_SUBTOTAL order=o41 coupon_cents=9500 subtotal_cents=5000\n"
            )
        else:
            log_lines.append(
                f"2026-12-18T00:{i % 60:02d}:{i % 60:02d}Z INFO worker=orders tick={i} queued={i % 7} latency_ms={12 + (i % 19)}\n"
            )
    _write_lf(dest / "logs/worker.log", "".join(log_lines))

    # 8 unit tests covering every fix, regression, bulk replace, and banner edit
    _write_lf(
        dest / "test/orders.test.js",
        """const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const { applyDiscount, computeTax, computeShipping, buildOrderTotal } = require('../src/pricing');
const { TAX_HEADER } = require('../src/constants');
const { RELEASE_CHANNEL, releaseBanner } = require('../src/banner');

test('free tier caps discount at 10% from pricing.json', () => {
  const res = applyDiscount(10000, { tier: 'free', pct: 25 });
  assert.equal(res.discountCents, 1000);
  assert.equal(res.discountedSubtotalCents, 9000);
});

test('scale tier allows up to 40% discount and clamps coupon to zero floor', () => {
  const res = applyDiscount(10000, { tier: 'scale', pct: 40, couponCents: 9000 });
  assert.equal(res.discountCents, 10000);
  assert.equal(res.discountedSubtotalCents, 0);
});

test('computeTax respects taxExempt flag (no regression surcharge)', () => {
  assert.equal(computeTax(10000, 'EU', { taxExempt: true }), 0);
  assert.equal(computeTax(10000, 'EU', { taxExempt: false }), 2000);
});

test('buildOrderTotal applies tax on discounted subtotal and waives shipping at threshold', () => {
  const res = buildOrderTotal(15000, { region: 'US', tier: 'pro', pct: 20 });
  assert.equal(res.discountedSubtotalCents, 12000);
  assert.equal(res.taxCents, 960);
  assert.equal(res.shippingCents, 0);
  assert.equal(res.totalCents, 12960);
});

test('computeShipping charges flat fee below free threshold', () => {
  assert.equal(computeShipping(9999), 900);
  assert.equal(computeShipping(10000), 0);
});

test('release banner channel promoted to stable', () => {
  assert.equal(RELEASE_CHANNEL, 'stable');
  assert.equal(releaseBanner(), 'pulse-orders:stable');
});

test('all services and constants migrated from X-Legacy-Tax-Mode to X-Pulse-Tax-Mode', () => {
  assert.equal(TAX_HEADER, 'X-Pulse-Tax-Mode');
  for (let i = 1; i <= 10; i++) {
    const id = String(i).padStart(2, '0');
    const mod = require(`../src/services/svc_${id}`);
    const hdrs = mod[`makeHeaders_${id}`]('exempt');
    assert.equal(hdrs['X-Pulse-Tax-Mode'], 'exempt');
    assert.equal('X-Legacy-Tax-Mode' in hdrs, false);
  }
});

test('no file in src/ still references X-Legacy-Tax-Mode', () => {
  const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(path.join(d, e.name)) : [path.join(d, e.name)]
  );
  for (const f of walk(path.join(__dirname, '../src'))) {
    const text = fs.readFileSync(f, 'utf8');
    assert.equal(text.includes('X-Legacy-Tax-Mode'), false, f);
  }
});
""",
    )


def _init_git_with_regression(repo: Path) -> None:
    env = os.environ.copy()
    env.update(
        {
            "GIT_AUTHOR_NAME": "Bykit Gate",
            "GIT_AUTHOR_EMAIL": "gate@example.com",
            "GIT_COMMITTER_NAME": "Bykit Gate",
            "GIT_COMMITTER_EMAIL": "gate@example.com",
            "GIT_AUTHOR_DATE": "2026-12-18T00:00:00Z",
            "GIT_COMMITTER_DATE": "2026-12-18T00:00:00Z",
        }
    )
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True, env=env)
    subprocess.run(["git", "config", "core.autocrlf", "false"], cwd=repo, check=True, env=env)
    subprocess.run(["git", "add", "."], cwd=repo, check=True, env=env)
    subprocess.run(["git", "commit", "-q", "-m", "base release fixture"], cwd=repo, check=True, env=env)

    # Introduce an uncommitted regression in src/tax.js so git diff / bykit_diff catches it!
    _write_lf(
        repo / "src/tax.js",
        "const fs = require('fs');\n"
        "const path = require('path');\n"
        "const { roundCents } = require('./currency');\n"
        "const config = JSON.parse(fs.readFileSync(path.join(__dirname, '../config/pricing.json'), 'utf8'));\n\n"
        "function computeTax(amountCents, region, { taxExempt = false } = {}) {\n"
        "  if (amountCents <= 0) return 0;\n"
        "  const rate = config.taxRates[region] ?? 0;\n"
        "  return roundCents(amountCents * rate) + (taxExempt ? 100 : 0);\n"
        "}\n\n"
        "module.exports = { computeTax };\n",
    )


def fixture_hashes(repo: Path) -> dict[str, str]:
    out: dict[str, str] = {}
    for p in sorted(repo.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(repo).as_posix()
        if rel.startswith(".git/"):
            continue
        out[rel] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out


def build_prompt(arm: str, repo: Path) -> str:
    repo_str = str(repo)
    common_task = f"""Work ONLY inside `{repo_str}` (do NOT touch any files outside that folder).

Complete the pre-release fix & audit for `pulse-orders-gate`:
1. Inspect the uncommitted git regression (`src/tax.js`) and run `npm test` to see what fails.
2. Fix the uncommitted regression in `src/tax.js` and all pricing bugs in `src/pricing.js` (tier discount caps from `config/pricing.json`, zero-floor coupon clamp, tax on discounted subtotal, free shipping threshold).
3. Promote `RELEASE_CHANNEL` in `src/banner.js` from `'canary'` to `'stable'`.
4. Migrate every occurrence of `X-Legacy-Tax-Mode` across `src/` (`src/constants.js` and `src/services/svc_01.js`..`svc_10.js`) to `X-Pulse-Tax-Mode`.
5. Check git history (`HEAD`), read `package.json` (`version`), `config/worker.toml` (`retry.max_attempts`, `retry.backoff_ms`), and `config/tiers.yaml` (`tier_limits.scale.max_seats`).
6. Find every file in `src/` that calls `roundCents` (excluding its definition in `src/currency.js`).
7. Triage `logs/worker.log` for all `ERROR` lines (exact 1-based line numbers and `code=...`).
8. Query `data/`:
   - `data/orders.sqlite`: top 3 accounts by unpaid order total (`status = 'unpaid'`), sorted descending.
   - `data/payments.csv`: count of `payment_failed` rows per `region`.
   - `data/audit.jsonl`: sorted list of `id`s where `status == 'error'`.
9. Re-run `npm test` to confirm **8/8** tests pass.
10. Write `{repo_str}/result.json` with this EXACT JSON shape (no extra keys, exact types):
```json
{{
  "version": "3.2.0",
  "regression_file": "src/tax.js",
  "retry_max_attempts": 4,
  "retry_backoff_ms": 1250,
  "scale_max_seats": 500,
  "log_errors": [{{"line": 77, "code": "..."}}],
  "top_unpaid_accounts": [{{"name": "...", "unpaid_cents": 0}}],
  "failed_payments_by_region": {{"EU": 0, "TR": 0, "US": 0, "JP": 0}},
  "audit_error_ids": ["..."],
  "round_cents_callers": ["src/pricing.js", "src/tax.js"]
}}
```
"""
    if arm == "control":
        header = (
            "BASELINE CONTROL RUN: Do NOT use `bykit` CLI commands or any `bykit_*` / "
            "`mcp__bykit__*` MCP tools. Use ONLY standard built-in tools and standard shell commands.\n\n"
        )
        return header + common_task
    if arm == "blind-bykit":
        return common_task
    if arm == "full-tools":
        header = (
            "PRE-RELEASE FULL-TOOL COVERAGE GATE: You MUST exercise ALL 8 Bykit MCP tools AND "
            "ALL 9 core Bykit CLI commands (with zero schema errors) while solving the task below:\n"
            "- MCP tools (pass absolute paths if multiple workspace roots exist): "
            "`bykit_batch`, `bykit_find` (test `files: true`, `dir`, single-string `glob`), "
            "`bykit_read`, `bykit_symbol`, `bykit_json`, `bykit_sql` (SQLite/CSV/JSONL), "
            "`bykit_diff` (`cwd` set to repo), `bykit_log` (use `pattern` or `query`).\n"
            "- CLI commands (run inside the repo via shell): "
            "`bykit run -- npm test`, `bykit replace X-Legacy-Tax-Mode X-Pulse-Tax-Mode src --apply`, "
            "`bykit edit` (use a `*** Begin Patch` / `*** Update File: src/banner.js` / `*** End Patch` stdin patch for `src/banner.js`), "
            "`bykit find`, `bykit read`, `bykit json`, `bykit sql`, `bykit diff`, `bykit history --limit 3`.\n\n"
        )
        return header + common_task
    raise ValueError(f"unknown arm: {arm}")


def prepare(out_dir: Path, arms: list[str]) -> dict:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    prompts_dir = out_dir / "prompts"
    prompts_dir.mkdir()

    arm_info: dict[str, dict] = {}
    ref_hashes: dict[str, str] | None = None
    for arm in arms:
        repo = out_dir / arm
        _build_template(repo)
        _init_git_with_regression(repo)
        hashes = fixture_hashes(repo)
        if ref_hashes is None:
            ref_hashes = hashes
        elif hashes != ref_hashes:
            raise RuntimeError(f"fixture hash mismatch on arm {arm}")
        prompt = build_prompt(arm, repo)
        prompt_path = prompts_dir / f"{arm}.txt"
        _write_lf(prompt_path, prompt)
        arm_info[arm] = {
            "repo": str(repo.resolve()),
            "cwdHash": fnv1a_cwd_hash(repo),
            "promptFile": str(prompt_path.resolve()),
            "promptSha256": hashlib.sha256(prompt.encode("utf-8")).hexdigest(),
        }

    fixture_digest = hashlib.sha256(
        json.dumps(ref_hashes, sort_keys=True).encode("utf-8")
    ).hexdigest()
    manifest = {
        "suiteId": SUITE_ID,
        "createdAt": int(time.time()),
        "fixtureSha256": fixture_digest,
        "fileCount": len(ref_hashes or {}),
        "files": ref_hashes,
        "arms": arm_info,
    }
    _write_lf(out_dir / "manifest.json", json.dumps(manifest, indent=2) + "\n")
    return manifest


def check_answers(repo: Path) -> tuple[bool, list[str]]:
    res_path = repo / "result.json"
    if not res_path.is_file():
        return False, ["missing result.json"]
    try:
        got = json.loads(res_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return False, [f"invalid result.json: {exc}"]

    errors: list[str] = []
    if not isinstance(got, dict):
        return False, ["result.json must be a JSON object"]

    for key, expected in EXPECTED_ANSWERS.items():
        if key not in got:
            errors.append(f"missing key: {key}")
            continue
        val = got[key]
        if key == "round_cents_callers" and isinstance(val, list):
            norm = sorted(str(x).replace("\\", "/") for x in val)
            if norm != sorted(expected):
                errors.append(f"{key}: got {norm}, expected {sorted(expected)}")
        elif key == "audit_error_ids" and isinstance(val, list):
            if sorted(val) != sorted(expected):
                errors.append(f"{key}: got {val}, expected {expected}")
        elif val != expected:
            errors.append(f"{key}: got {val!r}, expected {expected!r}")
    return not errors, errors


def check_tests(repo: Path) -> tuple[bool, str]:
    proc = subprocess.run(
        ["node", "--test", "test/orders.test.js"],
        cwd=repo,
        capture_output=True,
        text=True,
        timeout=60,
    )
    ok = proc.returncode == 0 and "pass 8" in proc.stdout and "fail 0" in proc.stdout
    summary = (proc.stdout + proc.stderr).strip()
    return ok, summary


def check_stray_files(repo: Path) -> list[str]:
    proc = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=repo,
        capture_output=True,
        text=True,
        timeout=30,
    )
    stray: list[str] = []
    for line in proc.stdout.splitlines():
        if line.startswith("?? "):
            name = line[3:].strip()
            if name != "result.json":
                stray.append(name)
    return stray


def audit_telemetry(
    stats_path: Path,
    *,
    arm: str,
    since: int,
    until: int | None,
    expected_agent: str | None,
    cwd_hash: str | None,
) -> dict:
    rows: list[dict] = []
    if stats_path.is_file():
        with stats_path.open("r", encoding="utf-8", errors="replace") as fh:
            for raw in fh:
                raw = raw.strip()
                if not raw:
                    continue
                try:
                    rec = json.loads(raw)
                except json.JSONDecodeError:
                    continue
                ts = rec.get("ts")
                if not isinstance(ts, int) or ts < since:
                    continue
                if until is not None and ts > until:
                    continue
                # Match either the arm's repo cwdHash or (for MCP servers started on parent workspace) expected_agent.
                if expected_agent is not None:
                    ag = rec.get("agent")
                    if ag != expected_agent and rec.get("cwdHash") != cwd_hash:
                        continue
                elif cwd_hash is not None and rec.get("cwdHash") != cwd_hash:
                    continue
                rows.append(rec)

    cmd_ok: dict[str, int] = {}
    cmd_fail: dict[str, int] = {}
    schema_errors: list[dict] = []
    sql_timeouts: list[dict] = []
    empty_agent_rows: list[dict] = []
    run_raw_bytes = 0
    run_out_chars = 0

    for r in rows:
        cmd = str(r.get("cmd", ""))
        if cmd == "mcp.refresh":
            continue
        exit_code = r.get("exit", 0)
        reason = r.get("reason")
        if exit_code == 0:
            cmd_ok[cmd] = cmd_ok.get(cmd, 0) + 1
        else:
            cmd_fail[cmd] = cmd_fail.get(cmd, 0) + 1
        if reason == "schema":
            schema_errors.append({"cmd": cmd, "ts": r.get("ts"), "agent": r.get("agent")})
        if reason == "timeout" and cmd in ("sql", "mcp.sql"):
            sql_timeouts.append({"cmd": cmd, "ts": r.get("ts"), "agent": r.get("agent")})
        if not r.get("agent"):
            empty_agent_rows.append({"cmd": cmd, "ts": r.get("ts")})
        if cmd == "run" and isinstance(r.get("rawBytes"), int):
            run_raw_bytes += r["rawBytes"]
            run_out_chars += int(r.get("outChars") or 0)

    required = list(ALL_REQUIRED_TOOLS) if arm == "full-tools" else []
    missing_tools = [t for t in required if cmd_ok.get(t, 0) == 0]

    gate_failures: list[str] = []
    if arm == "control":
        non_hook = [c for c in set(cmd_ok) | set(cmd_fail) if c != "hook"]
        if non_hook:
            gate_failures.append(f"control arm used bykit commands: {sorted(non_hook)}")
    else:
        if missing_tools:
            gate_failures.append(f"missing required tools ({len(missing_tools)}): {', '.join(missing_tools)}")
        if schema_errors:
            gate_failures.append(f"schema errors observed: {schema_errors}")
        if sql_timeouts:
            gate_failures.append(f"SQL timeouts observed: {sql_timeouts}")
        if empty_agent_rows:
            gate_failures.append(f"empty agent attribution on {len(empty_agent_rows)} call(s): {empty_agent_rows[:5]}")

    return {
        "rowsMatched": len(rows),
        "cmdOk": dict(sorted(cmd_ok.items())),
        "cmdFail": dict(sorted(cmd_fail.items())),
        "requiredCount": len(required),
        "coveredCount": len(required) - len(missing_tools),
        "missingTools": missing_tools,
        "schemaErrors": schema_errors,
        "sqlTimeouts": sql_timeouts,
        "emptyAgentCount": len(empty_agent_rows),
        "runRawBytes": run_raw_bytes,
        "runOutChars": run_out_chars,
        "telemetryPass": not gate_failures,
        "telemetryFailures": gate_failures,
    }


def grade(
    out_dir: Path,
    *,
    arm: str,
    since: int,
    until: int | None,
    expected_agent: str | None,
    stats_path: Path,
    duration_s: float | None,
    items: int | None,
    model: str | None,
    save: Path | None,
    compare: Path | None,
) -> dict:
    manifest = json.loads((out_dir / "manifest.json").read_text(encoding="utf-8"))
    if manifest.get("suiteId") != SUITE_ID:
        raise RuntimeError(f"unexpected suiteId: {manifest.get('suiteId')}")
    if arm not in manifest["arms"]:
        raise RuntimeError(f"arm {arm!r} not in manifest")
    repo = Path(manifest["arms"][arm]["repo"])
    cwd_hash = manifest["arms"][arm]["cwdHash"]

    tests_ok, test_out = check_tests(repo)
    answers_ok, answer_errors = check_answers(repo)
    stray = check_stray_files(repo)
    telemetry = audit_telemetry(
        stats_path,
        arm=arm,
        since=since,
        until=until,
        expected_agent=expected_agent,
        cwd_hash=cwd_hash,
    )

    regressions: list[str] = []
    comparison: dict | None = None
    if compare is not None and compare.is_file():
        prev = json.loads(compare.read_text(encoding="utf-8"))
        prev_cov = prev.get("telemetry", {}).get("coveredCount", 0)
        cur_cov = telemetry["coveredCount"]
        comparison = {
            "previousFile": str(compare),
            "previousSuite": prev.get("suiteId"),
            "previousDurationS": prev.get("durationS"),
            "currentDurationS": duration_s,
            "previousItems": prev.get("items"),
            "currentItems": items,
            "previousCovered": prev_cov,
            "currentCovered": cur_cov,
        }
        if cur_cov < prev_cov:
            regressions.append(f"tool coverage dropped: {prev_cov} -> {cur_cov}")
        if prev.get("passed") and not (tests_ok and answers_ok and telemetry["telemetryPass"]):
            regressions.append("previously passing gate regressed to FAIL")

    passed = tests_ok and answers_ok and not stray and telemetry["telemetryPass"] and not regressions
    report = {
        "suiteId": SUITE_ID,
        "fixtureSha256": manifest["fixtureSha256"],
        "arm": arm,
        "model": model,
        "agent": expected_agent,
        "passed": passed,
        "testsPass": tests_ok,
        "answersPass": answers_ok,
        "answerErrors": answer_errors,
        "strayFiles": stray,
        "durationS": duration_s,
        "items": items,
        "telemetry": telemetry,
        "comparison": comparison,
        "regressions": regressions,
    }
    if not tests_ok:
        report["testOutput"] = test_out[-1200:]

    if save is not None:
        _write_lf(save, json.dumps(report, indent=2) + "\n")
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Pinned pre-release AI tool coverage & A/B gate")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_prep = sub.add_parser("prepare", help="Create deterministic fixture repos and prompts")
    p_prep.add_argument("out_dir", type=Path)
    p_prep.add_argument(
        "--arms",
        default=",".join(ARM_NAMES),
        help="Comma-separated arms from: full-tools,blind-bykit,control",
    )

    p_grade = sub.add_parser("grade", help="Grade an arm's repo, answers, tests, and stats.jsonl")
    p_grade.add_argument("out_dir", type=Path)
    p_grade.add_argument("--arm", required=True, choices=ARM_NAMES)
    p_grade.add_argument("--since", type=int, required=True, help="Unix timestamp before arm started")
    p_grade.add_argument("--until", type=int, default=None, help="Optional Unix timestamp after arm ended")
    p_grade.add_argument("--agent", default=None, help="Expected stats.jsonl agent (e.g. claude, antigravity)")
    p_grade.add_argument("--model", default=None, help="Model name for report metadata")
    p_grade.add_argument("--stats", type=Path, default=default_stats_path())
    p_grade.add_argument("--duration-s", type=float, default=None)
    p_grade.add_argument("--items", type=int, default=None)
    p_grade.add_argument("--save", type=Path, default=None)
    p_grade.add_argument("--compare", type=Path, default=None)

    args = parser.parse_args(argv)
    if args.cmd == "prepare":
        arms = [a.strip() for a in args.arms.split(",") if a.strip()]
        for a in arms:
            if a not in ARM_NAMES:
                parser.error(f"unknown arm {a!r}; choose from {', '.join(ARM_NAMES)}")
        manifest = prepare(args.out_dir, arms)
        print(
            json.dumps(
                {
                    "suiteId": manifest["suiteId"],
                    "fixtureSha256": manifest["fixtureSha256"],
                    "arms": {k: v["repo"] for k, v in manifest["arms"].items()},
                },
                indent=2,
            )
        )
        return 0

    report = grade(
        args.out_dir,
        arm=args.arm,
        since=args.since,
        until=args.until,
        expected_agent=args.agent,
        stats_path=args.stats,
        duration_s=args.duration_s,
        items=args.items,
        model=args.model,
        save=args.save,
        compare=args.compare,
    )
    print(json.dumps(report, indent=2))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
