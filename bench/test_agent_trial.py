"""Check the frozen model run against the synthetic input independently of the agents."""
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest

import agent_trial as trial


class AgentTrialTests(unittest.TestCase):
    def test_same_tasks_answers_and_tool_arms(self):
        bench = Path(__file__).parent
        prompts = json.loads((bench / "agent-prompts.json").read_text(encoding="utf-8"))
        archive = bench / "results/agent-trials/2026-12-15"
        report = json.loads((archive / "runs.json").read_text(encoding="utf-8"))
        self.assertEqual(report["runs"].keys(), trial.RUNS.keys())
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "fixture"
            trial.fixture(folder)
            plan = json.loads((folder / "settings.json").read_text())["production"]["regions"]["TR"]
            totals = {}
            db = sqlite3.connect((folder / "ledger.db").as_uri() + "?mode=ro", uri=True)
            try:
                for _, store, region, date, state, gross, refunded, sandbox in db.execute("SELECT * FROM sales"):
                    net = gross - refunded
                    if sandbox or state != "captured" or net < plan["minimum"]:
                        continue
                    if region != "TR" or not date.startswith("2026-02-"):
                        continue
                    count, total = totals.get(store, (0, 0))
                    payout = net - net * plan["feeBps"] // 10000 - plan["fixed"]
                    totals[store] = count + 1, total + payout
            finally:
                db.close()
        winner = min(totals, key=lambda name: (-totals[name][1], name))
        expected = {"1": {key: plan[key] for key in ("feeBps", "fixed")},
                    "2": dict(store=winner, count=totals[winner][0], payout=totals[winner][1],
                              allStores=sum(x[1] for x in totals.values()))}
        for key, (number, route) in trial.RUNS.items():
            row = report["runs"][key]
            prefix = prompts["instructions"].replace("{run}", key).replace("{route}", prompts[route])
            self.assertEqual(row["prompt"], prefix + "\n" + prompts[number])
            self.assertTrue(row["commands"])
            self.assertTrue(any(opt["value"] == "medium" for opt in row["requested"]["options"]))
            for command in row["commands"]:
                self.assertEqual(command["argv"][0] == "bykit", route == "b")
            text = row["output"]
            parsed = json.loads(text.removeprefix("```json").removesuffix("```"))
            self.assertEqual(row["correct"], parsed == expected[number])
            self.assertEqual(row["strictJson"], not text.startswith("```"))
            self.assertEqual(row["providerTokens"], row["usage"]["inputTokens"] + row["usage"]["outputTokens"])
