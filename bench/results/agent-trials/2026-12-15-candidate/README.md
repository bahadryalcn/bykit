# Agent sessions on Windows, 15 December 2026

[All conditions](sessions.md) · [Prompts, outputs, tool events and native usage](runs.json) · [Installation controls](../2026-12-15-install/README.md) · [RTK controls](../2026-12-15-rtk/README.md)

**The SQL guide reduced total tokens in all five comparable sessions versus the installed release. All five still used more total tokens than the successful runs without Bykit.** Each condition has only one successful observation at most. The largest improvement came from avoiding discovery on a small file, where Opus used the shell. This does not establish general token savings.

## What changed

Sol 6.2, Opus 5.5 and Neon 4 ran at medium effort. Each received the same two Turkish prompts as in the earlier installation and RTK trials. They could choose tools freely. The fee lookup and SQLite settlement used the same three synthetic files, verified by SHA-256. No model was asked to use Bykit in the task prompt.

The **Short** guide used 98 tokens. None of its five successful sessions called Bykit. The **SQL guide** used 104 tokens and recommended Bykit for SQLite. All three settlement sessions used it. Sol called MCP twice, Opus ran six CLI queries across two shell events, and Neon read one schema and made five MCP calls. All three first Bykit calls succeeded. Sol passed the table name in schema mode. The two completed fee lookups used native tools. Sol refused the fee lookup with both guides. Both candidates produced five correct JSON answers in six first attempts.

| Settlement | Without Bykit | Installed | Short | SQL guide | SQL guide vs without |
|---|---:|---:|---:|---:|---:|
| Sol 6.2 | 123,438 | 158,813 | 124,677 | 155,691 | +26.1% |
| Opus 5.5 | 195,372 | 198,515 | 199,130 | 198,118 | +1.4% |
| Neon 4 | 85,945 | 111,197 | 69,544 | 86,088 | +0.2% |

The SQL guide is retained for predictable SQLite routing. Compared with Short, Sol and Neon each took one more model call. Opus took the same number. Excluding cache reads, Opus and Neon spent slightly fewer tokens with the SQL guide than without Bykit. Sol's successful uninstalled retry reused most of its input.

## Measurement

- The [offline report](../../../agent_sessions.py) checks prompts, model and effort, native usage sums, fixture identity and answers against an independent calculation. It covers 34 attempts in 30 conditions. The two stale Neon controls from the installation archive are excluded. Refusals remain in attempt costs. No prescribed CLI runs are pooled.
- Total is provider input including cache reads plus output across model calls. Net subtracts cache reads once. Neither metric estimates money. Native rows hold input, cached input, cache creation and output in that order. First input includes host context. Tool events count shell commands once even when a command includes several operations.
- Both local builds used the same version label as 0.4.28. Binary digests and the two guides are recorded in the JSON. Each phase temporarily replaced two binaries, four instruction blocks and three skill files. All nine original file hashes were verified after each phase. Sol and Opus startup messages contained the guide marker. Neon checks cover its provider files only. Tools already in memory may outlive an installation change.
- The earlier controls ran first, followed by Short, then SQL guide. Cache state, host context, parallel runs, local tests and network delay can affect results. Times are descriptive. The project setup change that omits the starter budget was made after the measured binary builds and is checked separately.
- Fixed text uses tiktoken o200k_base. The installed guidance block was 428 tokens. The compact serialized initialize and tools/list results went from 1,362 to 1,251 tokens for eight tools and from 585 to 512 in batch-only mode. Clients can defer or transform these surfaces. Do not add these estimates to provider totals.

## Reproduce offline

Run `python bench/agent_sessions.py --check` to verify the table or omit `--check` to regenerate it. Run `python bench/session_probe.py OLD_BINARY NEW_BINARY` to compare setup text, MCP metadata, a filename-shaped content miss, a misplaced SQL statement in schema mode and the original floor query on a fresh synthetic fixture. Schema mode must never execute the supplied statement. These checks do not launch model sessions.
