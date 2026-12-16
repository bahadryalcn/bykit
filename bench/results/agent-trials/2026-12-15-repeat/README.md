# Repeated single-prompt CLI trial, 15 December 2026

**Scope: CLI routing with Bykit installed in both arms.** This trial cannot measure the overhead of installing Bykit or its effect on unprompted tool choice. The launcher restricted the executable list and disabled Bykit statistics and file caching for child processes. Global instructions, skills, MCP registrations and hooks stayed in place.

### Startup context audit

- Sol 6.2 had the managed Bykit instruction block and a Bykit skill entry in the initial messages of all 20 standard and 20 Bykit sessions.
- Opus 5.5 loaded Bykit instructions from the user-level CLAUDE.md, MCP instructions, deferred tool names and a skill listing in all 20 sessions per arm.
- All 40 Neon 4 sessions referenced the same provider GEMINI.md. At audit time it was byte-identical to the global file containing Bykit guidance. The saved metadata cannot confirm the exact text sent with each request.
- The workspace itself was the Bykit repository. A clean installation comparison needs a neutral workspace, identical prompts without tool hints, fresh provider sessions and a verified baseline without Bykit binaries, instructions, skills, MCP or hooks.

Three models ran the same settings lookup and settlement calculation on Windows. Each model had ten attempts per task with conventional tools (A) and ten with Bykit CLI (B). All sessions requested medium effort. Task text and fixture bytes matched across arms. Only the launcher key and route instructions changed within a pair.

**56 of 60 pairs** had two correct answers, metered commands, the expected models, verified usage and no flagged extra actions. **49 pairs** also had no reports of missing executables. The tables keep agent mistakes, retries, and tool discovery costs in the measured sessions.

[Raw runs](runs.json) contain the exact prompts, final answers, command arguments, stdout, stderr, process measurements and numeric usage records. [Summary](summary.json) includes per-session scores, paired differences, order splits and exclusions. The [first experiment](../2026-12-15/README.md) used different instructions and remains separate.

## All attempts

| Model | Task | Arm | Correct | Correct bare JSON | Verified usage | Missing executable | Model calls | CLI attempts | Nonzero exits |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | A | 7 | 7 | 10 | 0 | 25 | 15 | 0 |
| Sol 6.2 | Settings | B | 10 | 10 | 10 | 0 | 26 | 16 | 4 |
| Sol 6.2 | Settlement | A | 9 | 9 | 10 | 0 | 32 | 30 | 0 |
| Sol 6.2 | Settlement | B | 10 | 10 | 10 | 0 | 33 | 23 | 0 |
| Opus 5.5 | Settings | A | 10 | 10 | 10 | 3 | 23 | 11 | 0 |
| Opus 5.5 | Settings | B | 10 | 10 | 10 | 0 | 27 | 18 | 3 |
| Opus 5.5 | Settlement | A | 10 | 5 | 10 | 0 | 44 | 51 | 0 |
| Opus 5.5 | Settlement | B | 10 | 7 | 10 | 0 | 50 | 44 | 4 |
| Neon 4 | Settings | A | 10 | 10 | 10 | 4 | 33 | 19 | 0 |
| Neon 4 | Settings | B | 10 | 10 | 10 | 0 | 21 | 11 | 0 |
| Neon 4 | Settlement | A | 10 | 10 | 10 | 0 | 38 | 51 | 0 |
| Neon 4 | Settlement | B | 10 | 10 | 10 | 0 | 57 | 65 | 18 |

### Full session totals

All attempts, including sessions with no answer. These totals include cached input. Compare arms within a model, since providers use different tokenizers and host contexts.

| Model | Task | Arm | Input | Cache hits | Cache writes | Output | Total | Seconds |
|---|---|---|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | A | 761,717 | 544,851 | 0 | 2,067 | 763,784 | 189.11 |
| Sol 6.2 | Settings | B | 794,960 | 664,397 | 0 | 1,487 | 796,447 | 179.73 |
| Sol 6.2 | Settlement | A | 991,082 | 735,681 | 0 | 3,504 | 994,586 | 228.19 |
| Sol 6.2 | Settlement | B | 1,022,799 | 795,812 | 0 | 4,021 | 1,026,820 | 235.60 |
| Opus 5.5 | Settings | A | 1,085,991 | 796,378 | 289,567 | 1,748 | 1,087,739 | 80.72 |
| Opus 5.5 | Settings | B | 1,288,544 | 997,015 | 291,475 | 2,179 | 1,290,723 | 89.42 |
| Opus 5.5 | Settlement | A | 2,174,369 | 1,866,384 | 307,897 | 8,135 | 2,182,504 | 164.54 |
| Opus 5.5 | Settlement | B | 2,483,401 | 2,170,589 | 312,712 | 10,442 | 2,493,843 | 180.44 |
| Neon 4 | Settings | A | 516,018 | 263,687 | 0 | 9,341 | 525,359 | 191.70 |
| Neon 4 | Settings | B | 325,393 | 138,502 | 0 | 7,198 | 332,591 | 118.10 |
| Neon 4 | Settlement | A | 623,478 | 342,812 | 0 | 16,574 | 640,052 | 261.83 |
| Neon 4 | Settlement | B | 970,774 | 663,191 | 0 | 28,769 | 999,543 | 413.74 |

### Tool choices

Counts include failed processes. A batch is one CLI process. Terminal calls can launch multiple processes.

| Model | Task | Standard | Bykit |
|---|---|---|---|
| Sol 6.2 | Settings | jq × 10, rg × 4, cat × 1 | bykit json × 8, bykit find × 7, bykit read × 1 |
| Sol 6.2 | Settlement | sqlite3 × 17, cat × 11, rg × 2 | bykit batch × 20, bykit sql × 3 |
| Opus 5.5 | Settings | jq × 9, cat × 2 | bykit find × 8, bykit json × 7, bykit read × 3 |
| Opus 5.5 | Settlement | sqlite3 × 34, cat × 17 | bykit batch × 26, bykit sql × 11, bykit find × 7 |
| Neon 4 | Settings | jq × 19 | bykit json × 8, bykit batch × 3 |
| Neon 4 | Settlement | sqlite3 × 31, cat × 20 | bykit batch × 29, bykit sql × 17, bykit read × 11, bykit find × 7, bykit json × 1 |

### Missing programs and nonzero exits

Counts are per occurrence across all attempts. A search can exit nonzero on a valid empty result. A split JSON argument reaches the launcher in multiple pieces, before Bykit parses the plan.

- Sol 6.2 · no matches × 4
- Opus 5.5 · missing rg × 3, no matches × 3, find * as regex × 2, find JSON as regex × 2
- Neon 4 · read --full × 7, batch array split across arguments × 6, missing rg × 4, find * as regex × 4, multiple SQL statements × 1

## Paired results

Each cell shows A / B. Values are medians across included attempts except for mean CPU time. Percentages compare arm medians. Wins count pairs where B used fewer provider tokens. A single extra model call can repeat most of the context, even when its tool output is tiny.

### Provider usage and elapsed time

| Model | Task | Pairs | Total tokens | Excluding cache hits | Model calls | Seconds | Total Δ | Wins |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | 7 | 61,468 / 61,040 | 30,953 / 1,273 | 2 / 2 | 19.82 / 17.09 | -0.7% | 4 |
| Sol 6.2 | Settlement | 9 | 93,677 / 93,444 | 31,954 / 31,951 | 3 / 3 | 23.4 / 23.9 | -0.2% | 5 |
| Opus 5.5 | Settings | 10 | 94,178.0 / 94,228.0 | 29,214.0 / 29,426.5 | 2.0 / 2.0 | 7.42 / 7.56 | +0.1% | 5 |
| Opus 5.5 | Settlement | 10 | 198,109.5 / 249,076.5 | 31,503.0 / 32,219.0 | 4.0 / 5.0 | 16.44 / 16.9 | +25.7% | 3 |
| Neon 4 | Settings | 10 | 47,810.5 / 31,752.0 | 21,698.0 / 19,258.5 | 3.0 / 2.0 | 16.32 / 11.32 | -33.6% | 8 |
| Neon 4 | Settlement | 10 | 67,377.5 / 77,380.0 | 25,728.5 / 28,773.5 | 4.0 / 4.5 | 25.53 / 31.25 | +14.8% | 1 |

### Sensitivity check excluding missing executables

| Model | Task | Pairs | Total tokens | Excluding cache hits | Model calls | Seconds | Total Δ | Wins |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | 7 | 61,468 / 61,040 | 30,953 / 1,273 | 2 / 2 | 19.82 / 17.09 | -0.7% | 4 |
| Sol 6.2 | Settlement | 9 | 93,677 / 93,444 | 31,954 / 31,951 | 3 / 3 | 23.4 / 23.9 | -0.2% | 5 |
| Opus 5.5 | Settings | 7 | 93,990 / 94,314 | 29,210 / 29,512 | 2 / 2 | 6.73 / 7.85 | +0.3% | 2 |
| Opus 5.5 | Settlement | 10 | 198,109.5 / 249,076.5 | 31,503.0 / 32,219.0 | 4.0 / 5.0 | 16.44 / 16.9 | +25.7% | 3 |
| Neon 4 | Settings | 6 | 39,810.5 / 31,663.5 | 21,515.0 / 19,169.0 | 2.5 / 2.0 | 15.46 / 11.17 | -20.5% | 4 |
| Neon 4 | Settlement | 10 | 67,377.5 / 77,380.0 | 25,728.5 / 28,773.5 | 4.0 / 4.5 | 25.53 / 31.25 | +14.8% | 1 |

### Local resources

| Model | Task | Pairs | Commands | Output tokens | CLI ms | CPU ms | Peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | 7 | 1 / 1 | 156 / 293 | 22.26 / 17.62 | 26.79 / 15.62 | 1.94 / 1.2 |
| Sol 6.2 | Settlement | 9 | 3 / 2 | 501 / 549 | 88.14 / 33.65 | 45.14 / 26.04 | 5.89 / 1.28 |
| Opus 5.5 | Settings | 10 | 1.0 / 1.0 | 292.5 / 293.0 | 21.01 / 18.11 | 15.62 / 15.62 | 1.66 / 1.21 |
| Opus 5.5 | Settlement | 10 | 5.0 / 4.0 | 764.0 / 958.0 | 123.21 / 107.16 | 84.38 / 43.75 | 5.9 / 1.86 |
| Neon 4 | Settings | 10 | 2.0 / 1.0 | 66.0 / 293.0 | 34.63 / 17.09 | 26.56 / 12.5 | 1.66 / 1.2 |
| Neon 4 | Settlement | 10 | 5.0 / 3.5 | 612.5 / 893.0 | 106.98 / 177.67 | 67.19 / 82.81 | 5.9 / 1.92 |

### Context and cache

| Model | Task | Pairs | First input | Final input | Cache hits | Cache writes | Output |
|---|---|---:|---:|---:|---:|---:|---:|
| Sol 6.2 | Settings | 7 | 30,116 / 30,123 | 30,951 / 30,784 | 59,937 / 59,944 | 0 / 0 | 278 / 133 |
| Sol 6.2 | Settlement | 9 | 30,182 / 30,189 | 31,703 / 31,639 | 91,045 / 91,189 | 0 / 0 | 385 / 390 |
| Opus 5.5 | Settings | 10 | 43,936.0 / 43,931.5 | 49,927.5 / 50,127.0 | 64,805.5 / 64,807.0 | 29,054.5 / 29,254.0 | 174.0 / 168.5 |
| Opus 5.5 | Settlement | 10 | 44,041.5 / 44,056.0 | 51,512.0 / 52,060.5 | 166,606.5 / 217,058.0 | 30,639.0 / 31,187.5 | 814.5 / 974.0 |
| Neon 4 | Settings | 10 | 14,980.5 / 14,986.0 | 16,023.5 / 16,007.0 | 26,185.0 / 12,498.0 | 0.0 / 0.0 | 909.0 / 759.5 |
| Neon 4 | Settlement | 10 | 15,043.5 / 15,047.5 | 17,432.5 / 18,497.5 | 34,419.0 / 53,765.5 | 0.0 / 0.0 | 1,650.0 / 2,748.0 |

### First-call cache imbalance

A fresh session can reuse cached input from another session. The last column restricts the calculation to pairs with exactly equal first-call hit counts. The remaining context and later cache hits may still differ.

| Model | Task | First-call hits above zero A / B | Equal-hit pairs | Median tokens excluding hits A / B |
|---|---|---:|---:|---:|
| Sol 6.2 | Settings | 2 / 5 | 4 | 16,328.5 / 16,077.5 |
| Sol 6.2 | Settlement | 2 / 3 | 6 | 32,111.0 / 31,982.0 |
| Opus 5.5 | Settings | 10 / 10 | 10 | 29,214.0 / 29,426.5 |
| Opus 5.5 | Settlement | 10 / 10 | 10 | 31,503.0 / 32,219.0 |
| Neon 4 | Settings | 0 / 0 | 10 | 21,698.0 / 19,258.5 |
| Neon 4 | Settlement | 0 / 1 | 9 | 25,731 / 30,004 |

### Model calls and token differences

Within each pair, group by the number of model calls in B relative to A. These counts describe correlations. Agents chose their own commands and recovery steps.

| Model calls with Bykit | Pairs | Bykit lower total | Median paired change in total tokens |
|---|---:|---:|---:|
| Fewer | 20 | 20 | -33.57% |
| Same | 18 | 6 | +0.19% |
| More | 18 | 0 | +50.33% |

## Interpretation and reproducibility

- The provider total adds input and output over every inference in one session. Input includes cache reads and writes. Reasoning is already included in output where reported. Subtracting cache hits leaves new input, writes and output. Neither count measures the bill.
- Numeric per-call records in `nativeRows` use [input including cache, cache read, cache write, output]. The sums were compared with T3 usage. Codex uses distinct cumulative token events, Claude uses unique message IDs, and Antigravity uses generation metadata.
- Each session had a fresh conversation and a separate copy of the same data. The task prohibited other reads, skills and MCP. Host instructions, tool schemas and provider caches remained active. The experiment measures CLI choice in this setup. An installation with Bykit fully removed or an MCP session could produce different results.
- Elapsed time spans T3 run start to completion. Different models ran concurrently. Session timing includes host and network delays. Local time and CPU sum the metered CLI processes. Peak memory is the highest single process peak per session. CPU has coarse timer granularity. The shell, Python launcher, host and remote inference hardware are outside the process measurements.
- CLI token estimates use o200k_base on recorded arguments and output before shell processing. Shell pipelines and redirection can change what reaches the agent. Failed launches before a child started have terminal events but no CLI process sample. A missing executable counts once per affected session.
- The same model ran A first in five planned repetitions per task and B first in five. See `aFirst` for observed order and `byOrder` for the splits. Ten repetitions on one fixture per task do not establish general model rankings.
- To reproduce the summary, run `python bench/repeat_report.py` from the repository root. The script scores the saved sessions without calling providers. For a new run use `bench/agent_trial.py prepare` in a fresh build, then `bench/prepare_repeat.py`. Use the prompts from `prepare_repeat.plan` in order, one session per key. Check that every offered executable is on each provider's PATH before collecting new data.
