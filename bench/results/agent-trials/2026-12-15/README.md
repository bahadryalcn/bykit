# Single-turn CLI benchmark, 15 December 2026

Twelve fresh T3 Code sessions on Windows 11 ran two tasks at medium effort. Each model ran each task once per arm. Six conventional-tool runs came first, followed by six Bykit CLI runs. Each pair is a single observation. More trials are needed to establish a trend. No model ran an MCP comparison.

[Raw observations](runs.json) include every prompt, final answer, model selection, provider usage and measured command with stdout, stderr, elapsed time, CPU time and peak bytes. The excluded English pilot returned no commands. The Turkish instruction was then used across all twelve runs. Task text was identical between arms. Only the trial ID and tool instructions changed. All 12 answers matched the independent calculation. Opus wrapped the complex reference answer in a Markdown code fence, so 11 answers parse directly as JSON.

## First observations

1 = settings, 2 = settlement. A = conventional CLI, B = Bykit. The baseline for each pair is the same model with the same task. Totals include unsuccessful commands.

| Run | Input | Cache hits | Cache writes | Output | Reasoning | Total | Seconds | Terminal calls | Metered commands | CLI output tokens |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Sol 6.2 1A | 60809 | 30189 | 0 | 130 | 44 | 60939 | 15.313 | 1 | 1 | 161 |
| Sol 6.2 1B | 130429 | 96612 | 0 | 240 | 0 | 130669 | 21.927 | 4 | 2 | 239 |
| Opus 5.5 1A | 93277 | 58876 | 34397 | 173 | 57 | 93450 | 6.523 | 1 | 1 | 161 |
| Opus 5.5 1B | 94120 | 64857 | 29259 | 158 | 40 | 94278 | 6.764 | 1 | 1 | 293 |
| Neon 4 1A | 47127 | 13802 | 0 | 1237 | 1083 | 48364 | 21.513 | 2 | 2 | 62 |
| Neon 4 1B | 30928 | 13006 | 0 | 566 | 490 | 31494 | 10.206 | 1 | 1 | 293 |
| Sol 6.2 2A | 124720 | 92545 | 0 | 375 | 28 | 125095 | 34.174 | 4 | 4 | 851 |
| Sol 6.2 2B | 132557 | 97940 | 0 | 392 | 0 | 132949 | 25.193 | 4 | 2 | 493 |
| Opus 5.5 2A | 197190 | 166580 | 30602 | 800 | 97 | 197990 | 12.131 | 3 | 4 | 785 |
| Opus 5.5 2B | 199821 | 167584 | 32229 | 886 | 212 | 200707 | 12.814 | 3 | 2 | 328 |
| Neon 4 2A | 49139 | 27508 | 0 | 2179 | 1716 | 51318 | 27.809 | 4 | 4 | 609 |
| Neon 4 2B | 67358 | 43086 | 0 | 2708 | 1954 | 70066 | 32.327 | 3 | 3 | 695 |

Bykit reduced total provider tokens in one pair (Neon, settings). Sol and Opus received fewer CLI output tokens on settlement, yet both used more provider tokens. All three agents used a batch on that task. Each agent chose a different mix of commands.

## Local command replay

One warm-up followed by [15 rounds](replay.json) per command sequence, rotating and reversing the run order. The harness replayed the recorded arguments in sequence, including the failed attempt. Every exit code and output matched, allowing line reordering for rg. Durations and CPU times are sums over the commands. Peak is the maximum per sequence. Averages reduce the influence of the coarse CPU timer. The launcher, host and inference are excluded.

| Run | CLI median ms | CPU mean ms | Peak median MiB | Measured tools |
|---|---:|---:|---:|---|
| Sol 6.2 1A | 15.12 | 7.29 | 1.65 | jq |
| Sol 6.2 1B | 27.88 | 25.00 | 1.22 | bykit json, bykit json |
| Opus 5.5 1A | 15.22 | 7.29 | 1.65 | jq |
| Opus 5.5 1B | 12.92 | 11.46 | 1.21 | bykit json |
| Neon 4 1A | 29.67 | 15.62 | 1.65 | jq, jq |
| Neon 4 1B | 13.18 | 9.38 | 1.20 | bykit json |
| Sol 6.2 2A | 73.25 | 54.17 | 2.74 | rg, rg, sqlite3, sqlite3 |
| Sol 6.2 2B | 30.66 | 20.83 | 1.24 | bykit batch, bykit sql |
| Opus 5.5 2A | 80.57 | 51.04 | 5.89 | cat, sqlite3, sqlite3, sqlite3 |
| Opus 5.5 2B | 28.00 | 25.00 | 1.29 | bykit batch, bykit sql |
| Neon 4 2A | 78.16 | 50.00 | 5.89 | cat, cat, sqlite3, sqlite3 |
| Neon 4 2B | 46.53 | 26.04 | 1.30 | bykit batch, bykit batch (failed), bykit batch |

## Measurement

- The same three synthetic files were copied to isolated directories. SHA-256 hashes matched before and after. The Windows release binary was frozen for this experiment while unrelated Git changes continued. Its digest is in the manifest. The fixture includes 404 sales including excluded records, refunds, and cases at and below the threshold.
- Sol 6.2 used the Codex default service tier, Opus 5.5 used Claude Agent and Neon 4 used Antigravity. The host's existing instructions, schemas and skills remained available. The reference arm executed no Bykit commands. CLI data access was constrained to the selected arm by the launcher. Providers could still read instructions and inspect the launcher. This measures agent behavior with explicit routing.
- Each provider total is T3's complete main-agent turn input plus output. Cached reads and cache creation are within input, reasoning within output. Do not add them again. Input accumulates across inference calls within the same user turn, including instructions and tool schemas. It is neither unique context length nor monetary cost. Tokenizers and context policies differ across providers. Compare within each model.
- Elapsed seconds use T3 run start to completion, including inference, agent overhead and terminal latency. The local command meter wraps the child process with a Windows Job Object. It excludes the Python launcher, shell, provider runtime and background processes. CPU is total user plus kernel time. Peak is the largest PeakProcessMemoryUsed across the commands. The remote inference hardware is unobservable.
- Tool output counts use o200k_base on raw stdout and stderr separately, including CRLF, before host formatting or truncation. Argument estimates use space-joined argv excluding the launcher and shell quoting. These local measurements do not imply that every character reached the model.
- The original commands include background load from development work, particularly during the reference arm. A separate local replay measures CLI costs under rotating order. Background tests were active on this machine. It does not rerun inference. A zero CPU reading in one invocation can reflect Windows timer granularity.
- Sol looked up memory and the skill for the simple Bykit task. Sol and Opus inspected the launcher for the complex Bykit task, which contained fixture generation code. Sol also consulted memory. Those actions count toward provider usage and elapsed seconds, but not the metered CLI costs. Neon retried a batch after quoting split the JSON argument. That failed attempt is retained. The two arms had different cache histories.

## Repeat

Use a fresh checkout/output directory. Build a release binary and install the benchmark Python dependencies. Make jq, rg, sed, cat and sqlite3 available. Run `python bench/agent_trial.py prepare` once. [Prompts](../../../agent-prompts.json) combine the instruction with the route and run ID followed by the task on a new line. Use IDs sol, opus or neon followed by 1 (simple) or 2 (complex) and a (ordinary tools) or b (Bykit). Start fresh sessions, pass each expanded prompt once and keep the host settings fixed. Save final answers and per-turn usage separately from the CLI logs under `target/agent-trial`. Only run commands from trusted participants. This local launcher requires trusted input.

The next experiment should counterbalance order, repeat whole model turns and move the fixture generator outside the launcher so inspection cannot reveal the inputs. Keep the first observations for comparison.
