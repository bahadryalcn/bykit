# Local SQL profile replay

The development binary ran against the three unchanged files from the
[Sonnet trial](../2026-12-16-sonnet/runs.json). The counts below use
`tiktoken o200k_base` on each stripped CLI response. They exclude commands,
host framing, prompts, model output and cache accounting.

| CLI request against ledger.db | Output tokens |
| --- | ---: |
| `--schema` | 29 |
| `--profile sales` | 36 |
| Archived Sonnet validation SQL | 460 |
| Archived Sonnet payout SQL | 66 |

The profile covered all 404 rows and reported the date shape of `booked`
and the storage types of `gross`, `refunded` and `sandbox`. The validation
query also computes grouped counts, extrema and store counts. Keep that
query if those results matter. The payout query returned elm, 51 qualifying
sales, 473816 in payouts and 1775862 across all stores.

The [offline probe](probe.json) separately counts MCP request and response
tokens. Run `python bench/choice_probe.py path/to/bykit` from the project
root to reproduce that probe. It groups two reads with a profile in one
batch, then runs an aggregate with checks. The expected answer matched.
No model session was run. Whether a model omits a separate validation
call after seeing this profile remains unmeasured.
