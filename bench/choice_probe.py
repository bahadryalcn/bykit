"""Local SQL and MCP replay on the fixed synthetic dataset. No model calls."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from agent_trial import fixture
from mcp_routing import McpServer, batch, direct, encode
from repeat_report import answers
from tokens import LABEL, count


def settlement(plan):
    # Reproduce settle.ts for eligible sales. All amounts here are positive
    # integer minor units, so integer division implements the floor.
    return f"""WITH src AS (
        SELECT *, gross-refunded AS net FROM sales
        WHERE region='TR' AND booked>='2026-02-01' AND booked<'2026-03-01'
    ), eligible AS (
        SELECT store, count(*) AS n,
               sum(net - (net * {plan["feeBps"]} / 10000 + {plan["fixed"]})) AS payout
        FROM src WHERE state='captured' AND sandbox=0 AND net>={plan["minimum"]}
        GROUP BY store
    )
    SELECT store, n, payout, sum(payout) OVER () AS total,
           (SELECT count(*) FROM src WHERE typeof(gross)<>'integer'
            OR typeof(refunded)<>'integer' OR typeof(sandbox)<>'integer'
            OR state IS NULL OR store IS NULL) AS invalid
    FROM eligible ORDER BY payout DESC, store LIMIT 1"""


def probe(binary):
    binary = Path(binary).resolve(strict=True)
    env = dict(os.environ, BYKIT_STATS="off", BYKIT_NO_AUTO_REFRESH="1")
    env.pop("BYKIT_CWD", None)
    with tempfile.TemporaryDirectory() as tmp:
        lab = Path(tmp).resolve() / "fixture"
        fixture(lab)
        config = json.loads((lab / "settings.json").read_text(encoding="utf8"))
        query = settlement(config["production"]["regions"]["TR"])
        expected = answers()["2"]
        row = [str(expected[k]) for k in ("store", "count", "payout", "allStores")] + ["0"]
        inspect = direct("sql", database="ledger.db", query="sales", inspect=True)
        recheck = direct("sql", **inspect["arguments"], changes_only=True)
        first = batch([direct("read", path=f) for f in ("settings.json", "settle.ts")] + [inspect])
        compute = direct("sql", database="ledger.db", query=query)
        cli = subprocess.run(
            [binary, "sql", "ledger.db", "--inspect", "sales"], cwd=lab, env=env,
            text=True, encoding="utf8", capture_output=True, check=True, timeout=15,
        ).stdout.strip()
        if not all(x in cli for x in ("404", "gross", "refunded", "distinct")) or any(
            x in cli for x in ("captured", "2026-02", "elm", "pending")
        ):
            raise ValueError("Missing profile or exposed cell data")
        # Exact CLI spelling used by Hydrogen in the live session.
        combined = subprocess.run(
            [binary, "sql", "ledger.db", "--schema", "--inspect", "sales"],
            cwd=lab, env=env, text=True, encoding="utf8", capture_output=True, check=True, timeout=15,
        ).stdout.strip()
        if not combined.startswith("CREATE TABLE sales") or not combined.endswith(cli):
            raise ValueError("Combined schema and profile lost data")
        profile = direct("sql", database="ledger.db", query="sales", profile=True)
        sample = subprocess.run(
            [binary, "sql", "ledger.db", "--profile", "sales"], cwd=lab, env=env,
            text=True, encoding="utf8", capture_output=True, check=True, timeout=15,
        ).stdout.strip()
        if sample.splitlines() != [
            "sales (all 404 rows)", "id integer", "store text", "region text",
            "booked text(YYYY-MM-DD)", "state text", "gross integer",
            "refunded integer", "sandbox integer",
        ]:
            raise ValueError("Unexpected type/date profile")
        with McpServer(binary, lab, env) as server:
            _, tools = server.initialize()
            if len(tools["tools"]) != 8:
                raise ValueError("Unexpected tool count")
            both = direct("sql", **inspect["arguments"], schema=True)
            standalone, grouped = server.call_plan([both, batch([both])])
            if standalone.text.strip() != combined or combined not in grouped.text:
                raise ValueError("Combined schema and profile differ across CLI and MCP")
            schema = direct("sql", database="ledger.db", schema=True, query="sales")
            scoped = direct("json", file="settings.json", query="production.regions.TR")
            whole = direct("read", path="settings.json", full=True)
            ddl, plan, settings = server.call_plan([schema, scoped, whole])
            if combined != ddl.text.strip() + "\n" + cli:
                raise ValueError("Combined call must match both standalone responses")
            if (json.loads(settings.text) != config
                    or json.loads(plan.text) != config["production"]["regions"]["TR"]):
                raise ValueError("Settings lookup differs from fixture")

            def cost(*pairs):
                sent = sum(count(encode(request)) for request, _ in pairs)
                received = sum(count(result.text) for _, result in pairs)
                return dict(calls=len(pairs), sent=sent, received=received, total=sent + received)

            initial, answer, full, same, again = server.call_plan([first, compute, inspect, recheck, inspect])
            if cli not in initial.text or "Math.floor" not in initial.text or '"feeBps": 163' not in initial.text:
                raise ValueError("Batch omitted a prerequisite")
            if answer.text.splitlines()[1].split(" | ") != row:
                raise ValueError("Incorrect settlement or unexpected data quality issue")
            if full.text.strip() != cli or again.text != full.text:
                raise ValueError("Default response was shortened or differs from CLI")
            # These modes answer different questions. Compare tool costs only,
            # never claim the profile reproduces DDL or distinct counts.
            read_profile = batch([direct("read", path=f) for f in ("settings.json", "settle.ts")] + [profile])
            observed, inputs, result = server.call_plan([profile, read_profile, compute])
            if (observed.text.strip() != sample or sample not in inputs.text
                    or "Math.floor" not in inputs.text or '"feeBps": 163' not in inputs.text
                    or result.text != answer.text):
                raise ValueError("Profile flow lost a prerequisite or changed the result")
            local = {
                "schema": cost((schema, ddl)),
                "profile": cost((profile, observed)),
                "profileFlow": cost((read_profile, inputs), (compute, result)),
                "separate": cost((schema, ddl), (inspect, full)),
                "combined": cost((both, standalone)),
                "wholeSettings": cost((whole, settings)),
                "knownPathOnly": cost((scoped, plan)),
            }
            if "unchanged" not in same.text.lower() or count(same.text) >= count(full.text):
                raise ValueError("Unchanged response was not shortened")
            # Change only the private copy. The server must recheck the database.
            db = sqlite3.connect(lab / "ledger.db")
            try:
                with db:
                    db.execute("UPDATE sales SET refunded=NULL WHERE id=1")
            finally:
                db.close()
            changed, = server.call_plan([recheck])
            if changed.text == full.text or "refunded" not in changed.text:
                raise ValueError("Changed counts were hidden")
        return {
            "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "tokenizer": LABEL,
            "localMcpCalls": local,
            "toolOutputTokens": {
                "readsAndInspection": count(initial.text),
                "calculationWithChecks": count(answer.text),
                "inspection": count(full.text),
                "schemaAndInspection": count(combined),
                "unchangedRecheck": count(same.text),
                "changedRecheck": count(changed.text),
            },
            "answer": expected,
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    print(json.dumps(probe(parser.parse_args().binary), indent=2))
