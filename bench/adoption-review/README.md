# Local Bykit adoption review

Historical window from 2026-12-04 23:25 UTC inclusive to 2026-12-11 23:25 UTC exclusive. One Windows checkout of Bykit. T3 recorded an explicit Bykit MCP tool in **25 of 292 runs (8.6%)**. These are historical observations across mixed versions and tasks. They do not establish how often the latest build would be chosen on eligible tasks.

| Provider | Runs | MCP runs | MCP calls | MCP first | CLI calls | MCP or CLI runs |
|---|---:|---:|---:|---:|---:|---:|
| Antigravity | 138 | 14 (10.1%) | 111 | 6 | 56 | 29 |
| Claude | 111 | 2 (1.8%) | 30 | 0 | 30 | 13 |
| Codex | 43 | 9 (20.9%) | 259 | 3 | 0 | 9 |
| OpenCode | No observations | — | — | — | — | — |

The denominator counts completed T3 runs for the exact project root with at least one completed or failed command execution or dynamic tool. A run can be one turn of an existing thread. Claude provider variants are combined. MCP first means the first recorded event among these two event types, ordered by item ordinal and ID. A batch counts once. CLI counts only shell inputs beginning with `bykit ` or `bykit.exe `. Aliases, wrappers, absolute paths and nested calls can be invisible. These figures include testing Bykit itself, explicit user instructions, reruns and failed calls. They measure recorded invocation, not success, spontaneous preference or savings. OpenCode also had zero sessions for this checkout in its local database.

## Reproduce

From the repository root with Python 3.10+ and a locally built binary, run

```powershell
bykit run -- python bench/adoption-review/review.py target/debug/bykit.exe
bykit run -- python bench/adoption-review/review.py target/debug/bykit.exe --history
```

The first command uses a temporary directory and synthetic inputs. On the local development binary reporting 0.4.19, all four hook adapters rewrote a simple test command and left a compound command alone. The stdio MCP probe returned 255 instruction characters, the eight expected read-only tools and matching batch read and search results. These checks exercise the binary directly. No model call or authenticated host session is needed.

The second command also uses `bykit sql` to read aggregate counters from the local T3 v2 and OpenCode stores if available. No prompts, command contents, session identifiers or transcript excerpts are exported. The default window matches this report. Override with `--start` and `--stop` in UTC without offsets. Counts depend on local history retention and schema. To compare releases, use the same task mix and versions of each host and track task correctness alongside tool use.
