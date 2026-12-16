# SQL inspection and direct rechecks

[Fixed prompts](../../../choice-v1.json) · [Paired results](sessions.md) · [New observations](runs.json) · [Control and previous candidate](../2026-12-15-choice/README.md)

## Six fresh sessions

Each model ran the two prompts once at medium effort with free tool choice on
Windows. The physical uninstall measurements were reused to limit spending.
The report checks those controls against the original prompt and dataset
hashes. The project location and fixtures were unchanged. Sessions may have
overlapped. No failed tool event was removed, and no session was retried.

All six answers were correct. The three simple tasks used ordinary reads.
For settlement, all three models made four model calls. Their earlier candidate
sessions also took four calls each. **This run shows no reduction in model calls
against that candidate.** Only Sonnet and Hydrogen invoked Bykit. Both used
the SQL CLI. No model executed a Bykit MCP tool or requested `changes_only`.

- Terra used Python. After a PowerShell quoting error, it sent the script as
  multiline input. The lower total versus the uninstalled session therefore
  cannot be attributed to Bykit.
- Sonnet spent one model turn looking up MCP tools and then used the CLI.
  It read definitions and profiles in one shell event, then checked dates and
  calculated payouts in another. Its increase of 53,633 tokens over the control
  included 52,559 extra cache reads.
- Hydrogen requested `bykit sql ledger.db --schema --inspect sales` first. The
  measured binary rejected that combination. Hydrogen issued the requests
  separately, checked month counts and calculated the totals.

Across all six sessions, raw totals were 563,510 uninstalled, 568,411 with
the previous candidate and 571,620 with this candidate. Subtracting cached
input gives 187,795, 162,875 and 128,273. First-request cache reads alone
increased by 58,819 between the uninstalled and new sessions, close to the
59,522 difference after subtracting cached input. Cache warmth, different
tokenizers, host context and a single trial preclude a savings or billing claim.

## Reproduction

Run `python bench/choice_sessions.py check --archive bench/results/agent-trials/2026-12-15-inspect`.
The provider records and per-call columns use the [original format](../2026-12-15-choice/README.md).
Each event's `observed` entry counts SQL CLI invocations in the command text
and flags inspection and repeat requests. These markers include failed attempts.

The `probe` in runs.json measures only local MCP output in the original candidate.
After this trial, the CLI and MCP gained support for requesting schema and
inspection together. The guidance now qualifies batch use with availability.
The [local replay](../../../choice_probe.py) includes the exact combined argument
order and checks that the CLI, direct MCP and batch responses agree.
The [final local results](final-replay.json) count tool output only. The live
sessions were not rerun after these changes.

## Compact SQL profile experiment

[Local comparison](compact-replay.json) uses the preceding release-mode build
and a debug build with zero counts omitted. Both ran the same synthetic data
and returned the expected settlement. Timings are excluded. Run
`python bench/choice_probe.py PATH_TO_BINARY` to replay the calls and
`python bench/session_probe.py PATH_TO_BINARY` to count the setup block.

The profile alone fell from 184 to 94 output tokens. The batch with both
file reads fell from 661 to 571. The setup block stayed at 88 tokens.
With the compact profile, fetching schema and counts together cost 149 tokens
versus 167 separately, including the serialized requests and response text.
The probe verifies that the combined result contains both outputs.

The scoped settings lookup (53 tokens including request, versus 311 for
the full file) requires a known JSON path and returns less data. The original
prompt does not supply that path. These local counts exclude discovery, model
context, client framing and model replies. No new provider sessions ran.
