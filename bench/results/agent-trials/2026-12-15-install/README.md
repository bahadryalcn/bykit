# Installation trial on Windows, 15 December 2026

Three models at medium effort received identical Turkish prompts for a fee lookup and a synthetic SQLite settlement. No prompt named a tool. [All 17 attempts](runs.json) include the prompts, answers, observed tools, model settings, usage and context checks. Five task pairs yielded two correct answers. This is a single observation per successful condition.

## Results

Each cell shows the uninstalled run first and the restored run second. The last column records actual Bykit calls during the restored run.

| Model | Task | Total tokens | Change | Excluding hits | Seconds | Model calls | Used Bykit |
|---|---|---:|---:|---:|---:|---:|---|
| Opus 5.5 | Fees | 92907 / 248440 | +167.4% | 28695 / 32231 | 8.293 / 12.642 | 2 / 5 | Yes |
| Neon 4 | Fees | 29984 / 31383 | +4.7% | 17990 / 18883 | 6.549 / 8.303 | 2 / 2 | No |
| Sol 6.2 | Settlement | 123438 / 158813 | +28.7% | 2838 / 33209 | 32.612 / 33.933 | 4 / 5 | Yes |
| Opus 5.5 | Settlement | 195372 / 198515 | +1.6% | 32056 / 32500 | 15.836 / 14.184 | 4 / 4 | No |
| Neon 4 | Settlement | 85945 / 111197 | +29.4% | 30063 / 34151 | 28.026 / 37.153 | 5 / 6 | Yes |

- Sol refused the restored fee lookup three times. Those refusals do not count as token savings. It also refused the initial baseline settlement request. The identical retry succeeded. The retry had substantial cache reuse.
- Opus searched for tools, tried a file search that returned no matches, used the shell and then queried JSON. Its settlement runs used the shell in both configurations.
- Neon used native Read for fees. For settlement it read two tool schemas, made two batches and tried SQL twice after `no such function: floor`. Two earlier Neon runs with MCP restored but a stale provider instruction file remain in the archive as excluded controls.
- In all five comparable cases the installed session used more total tokens. Three of the five used Bykit directly. The sample cannot establish a general effect or a billing difference.

## Controls and limitations

The baseline used the global uninstall command. The two installed binaries, PowerShell routing, skills and project MCP registration were moved out of discovery paths. The T3 MCP registration was removed. Existing sessions were left running. New shells could not resolve the command. The saved setup was restored before the second arm. The global instruction files, hooks, skill directories, aliases and binaries were checked against the originals. Claude's live state changed during the test, so its MCP entry was merged back without overwriting those updates.

Sol and Opus startup markers come from initial messages and attachments. Neon markers describe the provider files checked during the corresponding phase. They cannot prove the exact system prompt. T3 required the parent project as the launch workspace. The synthetic fixture was in a separate folder and its three SHA-256 hashes matched before and after. The project name could still appear in context.

All baseline sessions ran before the restored ones. Providers could cache inputs. Models ran concurrently for some tasks. Times include host and network delays. CPU and peak memory could not be attributed reliably across native reads, shell and persistent MCP processes and are omitted.

Each native row lists input including cached tokens, cache reads, cache writes and output. Their sums matched the corresponding T3 totals. Total tokens add input and output across all model calls. Excluding hits subtracts cached reads once. The benchmark makes no assumptions about provider pricing.
