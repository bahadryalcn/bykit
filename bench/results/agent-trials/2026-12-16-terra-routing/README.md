# Terra 6.1 SQLite routing check

One new medium-effort run with free tool choice. The prompt, expected answer and three fixture hashes match the [uninstalled control](../2026-12-15-choice/runs.json) (t2a) and [previous installed trial](../2026-12-16-terra-hydrogen-profile/runs.json) (t2b). The latter used sqlite3. Only the [new t2b](runs.json) ran in this check.

Terra grouped two native reads and `bykit sql ledger.db --profile sales` in one shell call, then ran the aggregate with `bykit sql`. Both calls completed successfully. Replaying the SQL read-only confirmed the four store totals and the expected JSON. The local Codex app server reported the Bash hook as modified before the run. Trust settings were unchanged. The observed commands show direct CLI use. This run did not verify a live hook redirect or MCP usage.

The new run used 88,532 provider tokens across three model calls in 22.362 s. The previous installed run used 88,627 across three calls in 22.003 s. Both first requests had 28,877 input tokens, with 13,696 cached now and 23,680 previously. Excluding cache reads gives 16,423 and 6,519 tokens respectively. These counts do not measure billing. The uninstalled control used 148,579 tokens across five calls, with no first-request cache hit. One observation per configuration cannot establish a savings rate.
