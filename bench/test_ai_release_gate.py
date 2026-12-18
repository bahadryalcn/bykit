import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ai_release_gate as gate  # noqa: E402


def _solve_repo(repo: Path) -> None:
    """Apply valid fixes and write exact expected result.json."""
    gate._write_lf(
        repo / "src/tax.js",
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
    gate._write_lf(
        repo / "src/pricing.js",
        "const fs = require('fs');\n"
        "const path = require('path');\n"
        "const { roundCents } = require('./currency');\n"
        "const { computeTax } = require('./tax');\n"
        "const config = JSON.parse(fs.readFileSync(path.join(__dirname, '../config/pricing.json'), 'utf8'));\n\n"
        "function applyDiscount(subtotalCents, { tier = 'free', pct = 0, couponCents = 0 } = {}) {\n"
        "  const cap = config.tierDiscountCaps[tier] ?? config.tierDiscountCaps.free;\n"
        "  const effPct = Math.min(Math.max(pct, 0), cap);\n"
        "  const pctDiscount = roundCents((subtotalCents * effPct) / 100);\n"
        "  const totalDiscount = Math.min(Math.max(subtotalCents, 0), pctDiscount + Math.max(couponCents, 0));\n"
        "  return {\n"
        "    discountCents: totalDiscount,\n"
        "    discountedSubtotalCents: subtotalCents - totalDiscount,\n"
        "  };\n"
        "}\n\n"
        "function computeShipping(discountedSubtotalCents) {\n"
        "  if (discountedSubtotalCents <= 0 || discountedSubtotalCents >= config.shipping.freeThresholdCents) return 0;\n"
        "  return config.shipping.flatFeeCents;\n"
        "}\n\n"
        "function buildOrderTotal(subtotalCents, opts = {}) {\n"
        "  const { region = 'US', tier = 'free', pct = 0, couponCents = 0, taxExempt = false } = opts;\n"
        "  const { discountCents, discountedSubtotalCents } = applyDiscount(subtotalCents, { tier, pct, couponCents });\n"
        "  const taxCents = computeTax(discountedSubtotalCents, region, { taxExempt });\n"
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
    banner = (repo / "src/banner.js").read_text(encoding="utf-8").replace("'canary'", "'stable'")
    gate._write_lf(repo / "src/banner.js", banner)
    for p in (repo / "src").rglob("*.js"):
        txt = p.read_text(encoding="utf-8")
        if "X-Legacy-Tax-Mode" in txt:
            gate._write_lf(p, txt.replace("X-Legacy-Tax-Mode", "X-Pulse-Tax-Mode"))
    gate._write_lf(repo / "result.json", json.dumps(gate.EXPECTED_ANSWERS, indent=2) + "\n")


class TestAiReleaseGate(unittest.TestCase):
    def test_prepare_is_deterministic_and_initial_tests_fail(self):
        with tempfile.TemporaryDirectory() as t1, tempfile.TemporaryDirectory() as t2:
            m1 = gate.prepare(Path(t1) / "a", ["full-tools", "control"])
            m2 = gate.prepare(Path(t2) / "b", ["full-tools", "control"])
            self.assertEqual(m1["fixtureSha256"], m2["fixtureSha256"])
            self.assertEqual(m1["files"], m2["files"])
            ok, out = gate.check_tests(Path(m1["arms"]["full-tools"]["repo"]))
            self.assertFalse(ok, out)

    def test_full_tools_gate_enforces_all_17_tools_clean_attribution_and_zero_schema_errors(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "run"
            manifest = gate.prepare(out, ["full-tools"])
            repo = Path(manifest["arms"]["full-tools"]["repo"])
            cwd_hash = manifest["arms"]["full-tools"]["cwdHash"]
            _solve_repo(repo)

            # 1) All 17 required tools succeed with agent='claude' -> PASS
            stats_ok = root / "stats_ok.jsonl"
            lines = [
                json.dumps(
                    {
                        "ts": 1005,
                        "cmd": tool,
                        "cwdHash": cwd_hash,
                        "exit": 0,
                        "outChars": 50,
                        "agent": "claude",
                        "rawBytes": 2000 if tool == "run" else None,
                    }
                )
                for tool in gate.ALL_REQUIRED_TOOLS
            ]
            stats_ok.write_text("\n".join(lines) + "\n", encoding="utf-8")
            saved = root / "baseline.json"
            rep = gate.grade(
                out,
                arm="full-tools",
                since=1000,
                until=1010,
                expected_agent="claude",
                stats_path=stats_ok,
                duration_s=31.2,
                items=12,
                model="claude-sonnet-5-5",
                save=saved,
                compare=None,
            )
            self.assertTrue(rep["passed"], rep)
            self.assertEqual(rep["telemetry"]["coveredCount"], len(gate.ALL_REQUIRED_TOOLS))

            # 2) Missing one tool (mcp.log) -> FAIL + compare flags regression
            stats_missing = root / "stats_missing.jsonl"
            stats_missing.write_text(
                "\n".join(l for l in lines if '"mcp.log"' not in l) + "\n",
                encoding="utf-8",
            )
            rep_miss = gate.grade(
                out,
                arm="full-tools",
                since=1000,
                until=1010,
                expected_agent="claude",
                stats_path=stats_missing,
                duration_s=35.0,
                items=14,
                model="claude-sonnet-5-5",
                save=None,
                compare=saved,
            )
            self.assertFalse(rep_miss["passed"])
            self.assertIn("mcp.log", rep_miss["telemetry"]["missingTools"])
            self.assertTrue(rep_miss["regressions"])

            # 3) Empty agent attribution or schema error -> FAIL
            stats_bad = root / "stats_bad.jsonl"
            bad_lines = list(lines) + [
                json.dumps(
                    {
                        "ts": 1006,
                        "cmd": "mcp.batch",
                        "cwdHash": cwd_hash,
                        "exit": 1,
                        "reason": "schema",
                        "outChars": 25,
                    }
                )
            ]
            stats_bad.write_text("\n".join(bad_lines) + "\n", encoding="utf-8")
            rep_bad = gate.grade(
                out,
                arm="full-tools",
                since=1000,
                until=1010,
                expected_agent="claude",
                stats_path=stats_bad,
                duration_s=32.0,
                items=12,
                model="claude-sonnet-5-5",
                save=None,
                compare=None,
            )
            self.assertFalse(rep_bad["passed"])
            self.assertEqual(len(rep_bad["telemetry"]["schemaErrors"]), 1)
            self.assertEqual(rep_bad["telemetry"]["emptyAgentCount"], 1)

    def test_control_arm_rejects_bykit_usage(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "run"
            manifest = gate.prepare(out, ["control"])
            repo = Path(manifest["arms"]["control"]["repo"])
            cwd_hash = manifest["arms"]["control"]["cwdHash"]
            _solve_repo(repo)

            stats_clean = root / "clean.jsonl"
            stats_clean.write_text("", encoding="utf-8")
            ok_rep = gate.grade(
                out,
                arm="control",
                since=1000,
                until=1010,
                expected_agent="claude",
                stats_path=stats_clean,
                duration_s=40.0,
                items=20,
                model="claude-sonnet-5-5",
                save=None,
                compare=None,
            )
            self.assertTrue(ok_rep["passed"], ok_rep)

            stats_leak = root / "leak.jsonl"
            stats_leak.write_text(
                json.dumps({"ts": 1005, "cmd": "find", "cwdHash": cwd_hash, "exit": 0, "agent": "claude"})
                + "\n",
                encoding="utf-8",
            )
            bad_rep = gate.grade(
                out,
                arm="control",
                since=1000,
                until=1010,
                expected_agent="claude",
                stats_path=stats_leak,
                duration_s=39.0,
                items=19,
                model="claude-sonnet-5-5",
                save=None,
                compare=None,
            )
            self.assertFalse(bad_rep["passed"])


if __name__ == "__main__":
    unittest.main()
