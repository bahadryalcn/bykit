# SQL routing follow-up

Two fresh sessions ran the complex task from [choice-v1](../../../choice-v1.json) at medium effort. Each model chose its tools. The [uninstalled control](../2026-12-15-choice/runs.json) and [previous candidate](../2026-12-16-sql/runs.json) are archived sessions. This follow-up covers only these two models and one task. No other cells were rerun.

| Model | Setup | Calls | Total tokens | Cache reads | Total less reads | First call cache reads | Seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sonnet 5.5 | Uninstalled | 3 | 147475 | 115374 | 32101 | 21443 | 11.780 |
| Sonnet 5.5 | Previous | 4 | 201041 | 169286 | 31755 | 21443 | 13.060 |
| Sonnet 5.5 | Follow-up | 3 | 147110 | 115285 | 31825 | 21443 | 13.417 |
| Terra 6.1 | Uninstalled | 5 | 148579 | 117671 | 30908 | 0 | 28.174 |
| Terra 6.1 | Previous | 5 | 148443 | 117956 | 30487 | 0 | 23.062 |
| Terra 6.1 | Follow-up | 5 | 148979 | 131842 | 17137 | 13696 | 24.068 |

Total tokens sum provider input and output across model calls and include repeated context. Subtracting cached reads leaves cache writes in the count. Neither measure estimates the bill. Terra started with 13696 cached tokens only in the follow-up. This accounts for most of its apparent improvement after subtracting reads.

Sonnet combined file reads and schema lookup in one shell action. It put validation and aggregation in the same SQL statement, saving one model call against the previous candidate. Terra skipped tool discovery but read the files, inspected the schema, opened `bykit sql --help` and queried in four separate actions. Both models returned the expected JSON. The totals were within 0.3% of the uninstalled controls in both cases. A single observation per condition cannot establish a repeatable saving.

[Run data](runs.json) includes the exact tested guide, executable hash, prompts, answers, provider counts per call and SQL. The fixture hashes, prompts, model settings, answers and native usage totals were checked against the archived plan and host records. Both queries also returned the expected four values in a read-only SQLite replay. The later guide edit showing positional SQL syntax received local tests only. These sessions predate that edit.
