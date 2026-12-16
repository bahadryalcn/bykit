# Terra and Hydrogen with SQL profiling available

One new medium-effort session per model on task 2 of [choice-v1](../../../choice-v1.json).
The binary, guide and fixture hashes matched the [Sonnet profile run](../2026-12-16-sonnet-profile/runs.json).
Both models chose their tools freely. Both returned the correct JSON. The
[new records](runs.json) include the prompts, outputs, commands, SQL and per-call
provider usage. SQL replay against the read-only fixture reproduced both answers.

| Model | Condition | Model calls | Total tokens | Cache reads | Total less reads | Seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Hydrogen | Uninstalled | 5 | 86698 | 57620 | 29078 | 18.443 |
| Hydrogen | Previous | 3 | 51599 | 28233 | 23366 | 14.688 |
| Hydrogen | Profile used | 3 | 51593 | 28239 | 23354 | 13.681 |
| Terra | Uninstalled | 5 | 148579 | 117671 | 30908 | 28.174 |
| Terra | Previous | 4 | 118511 | 111795 | 6716 | 23.630 |
| Terra | Profile available, sqlite3 used | 3 | 88627 | 82108 | 6519 | 22.003 |

The [uninstalled sessions](../2026-12-15-choice/runs.json) and previous
[Hydrogen](../2026-12-16-sql/runs.json) and [Terra](../2026-12-16-syntax/runs.json)
sessions are archived comparisons.

Hydrogen read both files, profiled all 404 sales rows and ran two aggregate
queries. The previous Bykit run used only six more tokens. Terra read the files
in PowerShell and sent schema lookup and aggregation to sqlite3 directly. It
did not call Bykit. Terra's first call read 23680 cached tokens in both recent
runs and zero in the uninstalled run. Hydrogen started with zero in all three.
Total tokens include repeated context. Subtracting cache reads does not estimate
billing. These single attempts cannot isolate the effect of profiling.
