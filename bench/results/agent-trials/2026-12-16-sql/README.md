# SQL aggregation with three models

[Fixed tasks](../../../choice-v1.json) · [Per-call data, prompts, SQL and answers](runs.json) · [Paired results](sessions.md)

Six fresh Windows sessions, medium effort, one attempt per model and task.
The candidate had the same binary hash as the [last Luna test](../2026-12-16-luna-sql/README.md).
All six answers passed the reference calculation and strict JSON check.
Provider request counts were reconciled with host totals. Queries were replayed
against the unchanged read-only synthetic database. No session requested
individual sales rows.

## Settlement

| Model | Uninstalled | Inspection build | Current | Current excluding cache reads | Model calls, control / current |
|---|---:|---:|---:|---:|---:|
| Sonnet 5.5 | 147,475 | 201,108 | 201,041 | 31,755 | 3 / 4 |
| Terra 6.1 | 148,579 | 118,843 | 148,443 | 30,487 | 5 / 5 |
| Hydrogen | 86,698 | 69,312 | 51,599 | 23,366 | 5 / 3 |

- Sonnet used the CLI for schema, a grouped date and type check (four rows),
  then a one-row answer. Compared with the control, it used 53,566 more total
  tokens, including 53,912 more cache reads. Excluding those reads it used
  346 fewer tokens.
- Terra discovered the SQL tool, fetched the schema over MCP and returned
  the answer with one aggregate query. Its previous inspection-build run
  used Python without calling Bykit. Total tokens fell by 136 versus control.
- Hydrogen used CLI schema and one grouped query returning four stores.
  The control had two shell failures. Total tokens fell by 35,099 and tokens
  excluding cache reads fell by 5,712 versus control.

## Interpretation

All three simple tasks used ordinary file reads. Total tokens on these tasks
increased by 1,593 combined. Across both tasks, total tokens were 563,510 in
the control and 583,434 with this revision. Excluding cache reads the counts
were 187,795 and 182,066. Summed session durations were 83.723 and 74.030 seconds.

Only the current revision ran today. Sources for the first two columns are
the [physical uninstall controls](../2026-12-15-choice/README.md) and the
[inspection build](../2026-12-15-inspect/README.md). The generated sessions
report's “Previous candidate” is the earlier candidate from the original
control archive. The first-request cache totals match the controls but differ
from the inspection build. Per-model counts use different tokenizers. These
single trials cannot establish a general advantage or a billing difference.

Verify offline with
`python bench/choice_sessions.py check --archive bench/results/agent-trials/2026-12-16-sql`.
