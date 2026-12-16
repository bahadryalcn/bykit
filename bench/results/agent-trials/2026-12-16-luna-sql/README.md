# GPT-6 Luna and SQL aggregation

[Previous runs](../2026-12-16-luna/README.md) · [Three new sessions](runs.json) · [Prompts](../../../choice-v1.json)

All sessions used fresh native Codex subagents at medium effort on Windows.
The two original prompts and the hashes of the three synthetic files match
the previous archive. The model chose its tools. Each answer passed the
independent integer calculation and strict JSON check.

| Settlement | Total tokens | Cache reads | Excluding reads | Model calls | Seconds |
|---|---:|---:|---:|---:|---:|
| Archived control (2a) | 194,873 | 190,254 | 4,619 | 7 | 30.851 |
| Archived Bykit (2b) | 183,086 | 170,958 | 12,128 | 6 | 21.587 |
| First revision (2c) | 181,619 | 172,106 | 9,513 | 6 | 26.587 |
| Second revision (2d) | 138,221 | 131,070 | 7,151 | 5 | 21.966 |

The control made two Python quoting errors and had a residual MCP description
but no Bykit call. The previous Bykit run retrieved 302 details and then four
aggregates through MCP. Neither archived condition was rerun.

The first revision advised SQL aggregation in the setup guide, skills and MCP
descriptions. Luna read CLI help, requested 302 detailed rows with `--all`,
hit a JavaScript wrapper syntax error, then returned the correct totals.
The simple settings task (1c) took two model calls and 52,100 total tokens,
the same as 1b. Both used a native file read.

The second revision moved the aggregation guidance to the first line, told
agents to skip previews for totals and added a grouped SQL example to CLI help.
Only the settlement task ran again. Luna listed files, discovered tools, read
settings, source and schema together via `bykit_batch`, then ran one
`bykit_sql` query returning four groups. It did not open CLI help in this run.
Its SQL is recorded in 2d. No runtime row cap or SQL rewrite was introduced.

Compared with 2b, 2d used 24.50% fewer total tokens and 41.04% fewer after
subtracting cache reads. Elapsed time increased by 0.379 seconds. The control
used fewer tokens excluding cache reads than 2d. The first request alone
had 25,525 cached tokens in 2a and 22,784 in 2d. Cache state, tool choice and
errors varied. One run per revision cannot establish billing savings or
attribute the improvement to a single change. Hashes describe the temporary
local debug builds. The version of an already running MCP worker was not
independently verified. The installed version and user settings were restored.
