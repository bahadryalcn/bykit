import json
import os
from pathlib import Path
import tempfile
import unittest

import audit_run_tokens as audit


class OutputAuditTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.file = self.root / "2026/12/17/rollout-sample.jsonl"
        self.file.parent.mkdir(parents=True)
        log = self.root / "logs/run-kept-sample.log"
        log.parent.mkdir()
        log.write_bytes(b"private" * 100)
        os.utime(log, (100, 100))
        self.output = f"summary\nlog: {log.as_posix()}\nexit: 0\n"
        self.row = dict(v="0.4.30", ts=100, cmd="run", rawBytes=700, exit=0,
                        outBytes=len(self.output.encode()), outChars=len(self.output))
        self.event = dict(timestamp="1970-01-01T00:01:40Z", payload=dict(
            type="item_completed", item=dict(type="CommandExecution",
                aggregated_output=self.output.replace("\n", "\r\n"))))

    def check_rows(self, rows):
        (self.root / "stats.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
        self.file.write_text((json.dumps(self.event)+"\n") * 2)
        result = audit.measure(self.root, self.root, "0.4.30", 90, 110, len)
        self.assertNotIn("private", json.dumps(result))
        return result

    def test_duplicate_transcript_counts_once_and_mixed_versions_are_ambiguous(self):
        result = self.check_rows([self.row])
        self.assertEqual(result["matched"], 1)
        self.assertEqual(result["delta"], 700-len(self.output))
        self.assertIsNone(self.check_rows([self.row, dict(self.row, v="0.4.29")])["delta"])

    def test_rejects_incomplete_or_unrelated_output(self):
        self.assertEqual(self.check_rows([dict(self.row, outBytes=1)])["matched"], 0)
        self.event["payload"]["item"]["aggregated_output"] = self.output + "extra"
        self.assertEqual(self.check_rows([self.row])["matched"], 0)

    def test_mcp_output_has_no_savings_baseline(self):
        self.event["payload"] = dict(type="item_completed", completed_at_ms=100000,
            item=dict(type="McpToolCall", id="c1", server="bykit", tool="bykit_read",
                      result=dict(content=[dict(text="private")])))
        row = dict(ts=100, v="0.4.30", cmd="mcp.read", outChars=7)
        result = self.check_rows([row])
        self.assertEqual(result["mcpOutputsWithoutBaseline"]["mcp.read"]["toolOutputTokens"], 7)
        self.assertIsNone(result["delta"])
        self.assertEqual(self.check_rows([row, row])["mcpOutputsWithoutBaseline"], {})
