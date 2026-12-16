# Fixed single-prompt trials on Windows

[Plan and prompts](../../../choice-v1.json) · [Results and paired differences](sessions.md) · [Per-call data and final answers](runs.json)

All 12 answers passed the independent integer calculation and strict JSON check.
These six pairs **do not establish general token savings**. Each model ran each task
once per setup. The only two sessions that invoked Bykit used its SQL CLI.

## What the models chose

- **Fees.** All three used one ordinary file read and two model calls per setup.
  No discovery step was observed in either setup. First-request input grew by
  135 tokens for Terra, 420 for Sonnet and 143 for Hydrogen. Sonnet started the
  candidate trial with 21,443 cache reads versus zero in the control. This alone
  accounts for most of its 22,042-token decrease after subtracting cached input.
- **Settlement, Hydrogen.** Two file reads and four successful Bykit SQL calls
  covered schema, month, store totals and overall total. The control made two
  failed Python attempts before two successful commands. Five model calls in the
  control and four with the candidate. Total tokens fell by 18,076 and net by 3,241.
- **Settlement, Terra.** Used PowerShell and Python in both setups. Both had a
  quoting failure. The second run combined schema inspection and aggregation.
  The 29,510-token drop includes one fewer model call. No Bykit command ran.
- **Settlement, Sonnet.** Both setups read the files and schema in the first
  shell event. With Bykit the model then inspected sample rows and distributions
  before the final calculation. Four SQL invocations in three shell events.
  One additional model call increased total tokens by 52,027 and net by 29.

Across the six tasks the raw sums were 563,510 and 568,411 tokens, respectively.
After subtracting cache reads they were 187,795 and 162,875. These sums mix
tokenizers and different cache states. They cannot establish an invoice change.
No model used Bykit MCP directly. No paid replay of the released version was run.

## Protocol

Fresh T3 sessions in the same project, medium effort, uninstalled first and candidate
second. No tool instructions in the task itself. Models could overlap in time.
No retries of a session. Failed shell steps remain in the record. Both conditions
used the same three files. SHA-256 checks preceded and followed the run.
The project folder kept its name. Global setup, skill directories, shell routing,
installed binaries, project MCP and T3 registration were temporarily removed for
the control. The project source and release build remained on disk. The Sonnet
control marker for `bykit/SKILL` comes from file names in Git status.
For Terra and Sonnet the context markers describe startup messages or attachments.
For Hydrogen they describe the active guide and MCP configuration files. Their
presence cannot establish what the model read.

Each `nativeRows` entry contains input including cache, cache reads, cache writes
and output in that order. The four column sums match the provider record.
Net counts input and output minus cache reads, including cache writes once.
Seconds cover each T3 run from start to completion. A tool event may contain
several commands. Discovery counts explicit tool lookup steps. Fixture reads,
SQL schema queries and internal provider work are excluded from that count.
Run `python bench/choice_sessions.py check` from the repository root to verify
the frozen data offline. The check reads the archive and regenerates the
reference answers without opening private logs or starting model sessions.

## Separate local checks

The `costs` entries compare installed 0.4.28 with the candidate using
`bench/session_probe.py` and o200k_base. The managed guide block shrank from
428 to 88 tokens. Serialized initialization and tool metadata decreased from
1,362 to 1,222 with eight tools and from 585 to 502 in batch-only mode.
Provider startup costs depend on the host. These are separate measurements.

`bench/choice_daemon.ps1` on the candidate verified equal results and worker PID
in one PowerShell process with a 1,024 MiB recycle threshold. For schema, CLI
and warm worker medians were 14.760 and 2.983 ms. For aggregation they were
16.698 and 3.223 ms. The first worker requests took 162.651 and 31.138 ms
respectively. The medians use 21 alternating samples. Startup has one sample
per query. Worker reuse across the live model commands was not verified.
