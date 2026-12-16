# GPT-6 Luna on the two fixed tasks

[Requests, answers and usage](runs.json) · [Original task definitions](../../../choice-v1.json)

Four native Codex subagents on Windows, fresh context, medium effort, one
attempt per task and setup. Only the two prompts and synthetic fixture were
reused from the original plan. Luna is an additional model outside that plan.
The prompts are recorded from the launch requests. Codex rollouts confirm
model, effort, final answers, elapsed time, tool calls and per-request usage.
All four final JSON answers matched the independent reference calculation.

| Task | Setup | Total | Cache reads | Excluding reads | Output | Calls | Seconds |
|---|---|---:|---:|---:|---:|---:|---:|
| Fees | Control | 51,772 | 25,501 | 26,271 | 96 | 2 | 8.327 |
| Fees | Candidate | 52,100 | 38,445 | 13,655 | 116 | 2 | 8.926 |
| Settlement | Control | 194,873 | 190,254 | 4,619 | 958 | 7 | 30.851 |
| Settlement | Candidate | 183,086 | 170,958 | 12,128 | 669 | 6 | 21.587 |

Total includes cached input. Output is already included in total. Calls count
model requests. Records ending in `a` are controls and `b` are candidate runs.
The two tasks together used 246,645 and 235,186 tokens respectively. Summed
durations were 39.178 and 30.513 seconds. No billing comparison is possible
from these four observations.

## What changed

- Both fee lookups used native PowerShell. The candidate had 12,800 first-request
  cache reads, versus zero for the control. This exceeds the entire 12,616
  reduction in tokens excluding cache reads on that task.
- The settlement control searched local memory, listed the fixture, encountered
  two Python quoting errors, then inspected the schema and calculated with Python.
  It made no Bykit calls. These extra steps affect both timing and token totals.
- With the candidate, Luna read the two files, checked for the CLI, discovered
  the MCP tools, fetched the schema via a one-item batch, retrieved 302 rows
  and finally aggregated to four rows via SQL. It never used the new inspection
  option. The model request after the detail query contained 36,509 input tokens
  with 28,401 cached. The difference of 8,108 includes framing and other context.
  The task used 7,509 more tokens excluding cache reads despite one fewer turn.

## Limits

Codex instructions, skill files, hook, CLI and MCP registration were temporarily
removed for the control. The T3 project override disabled Bykit, but a host
binary reappeared and the settlement control still saw an MCP description.
Treat this as an observed no-use control with incomplete isolation. Both
candidate sessions saw the short guidance. The candidate was a local debug
build. The exact version of the resident MCP worker was not captured.
The on-disk installation, configuration and project override were restored.
Results do not establish a general saving or an effect of the new profile format.
