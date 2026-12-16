# SQL syntax and tool calls

One new attempt per model at medium effort on task 2 of [choice-v1](../../../choice-v1.json). Both returned the expected JSON. [Uninstalled](../2026-12-15-choice/runs.json) and [previous](../2026-12-16-routing/runs.json) sessions are from the archives. Fixture hashes, prompts, model settings and per-call usage totals were checked against the benchmark and host records. [New runs](runs.json) include the exact tested guide and the SQL statements.

| Model | Setup | Model calls | Total tokens | Cache reads | Total less reads | First call cache reads | Seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Terra 6.1 | Uninstalled | 5 | 148579 | 117671 | 30908 | 0 | 28.174 |
| Terra 6.1 | Previous | 5 | 148979 | 131842 | 17137 | 13696 | 24.068 |
| Terra 6.1 | Positional SQL | 4 | 118511 | 111795 | 6716 | 23680 | 23.630 |
| Sonnet 5.5 | Uninstalled | 3 | 147475 | 115374 | 32101 | 21443 | 11.780 |
| Sonnet 5.5 | Previous | 3 | 147110 | 115285 | 31825 | 21443 | 13.417 |
| Sonnet 5.5 | Positional SQL | 4 | 198727 | 167412 | 31315 | 21443 | 13.095 |

The guide showed the positional SQL syntax. Neither model opened help. Terra still read the files and database schema separately. Its final query returned per-store totals, whose sum matched the answer. Sonnet combined reads with schema lookup but issued a separate validation query before aggregation. Both query sequences were replayed against the read-only fixture.

Totals count input and output across all model calls, including repeated cached context. First-call cache hits varied substantially for Terra. The counts do not measure charges. One observation per cell cannot establish a consistent improvement.

After the two sessions, the guide made the single-query instruction explicit again. A local [combined query](combined.sql) reproduced the payout and all four validation rows from Sonnet's two queries using one CLI invocation. The cross join is specific to this single winning store. This replay validates the SQL only. The revised wording has no new provider measurement.
