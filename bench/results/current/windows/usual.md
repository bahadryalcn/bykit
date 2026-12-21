# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.3 | 8.5 |
| rg --version | 7.4 | 6.8 |
| git --version | 23.1 | 21.1 |
| python -c pass | 23.4 | 21.3 |
| node -e 0 | 37.8 | 34.9 |
| bash -c : | 18.7 | 17.1 |
| powershell -NoProfile -c 0 | 171 | 165 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 93.7 | 86.4 | 94.6 | — | 60.3 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 99.6 | 85.6 | 110 | 1.1× | 37.9 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 201 | 196 | 214 | — | 170 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 332 | 321 | 566 | — | 290 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 12.4 | 11.7 | 12.8 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 42.7 | 41.3 | 46.1 | — | 40.2 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 30.1 | 28.6 | 31.6 | 2.4× | 29.0 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 12.8 | 12.0 | 12.8 | — | 6.7 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 36.9 | 34.8 | 40.3 | — | 29.0 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 51.9 | 49.8 | 53.5 | 4.1× | 51.3 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 31.1 | 29.8 | 31.8 | 2.4× | 29.0 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.6s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.0 | 15.3 | 18.6 | — | 24.6 | 1.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 15.6 | 14.3 | 16.9 | — | 6.7 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 15.7 | 15.0 | 16.0 | 1.0× | 31.2 | 2.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 28.6 | 25.7 | 29.4 | 1.8× | 60.3 | 4.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 35.3 | 32.3 | 39.3 | — | 33.5 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 32.8 | 32.5 | 35.1 | 2.1× | 26.8 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 10.7 | 10.2 | 12.4 | — | 4.5 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.1 | 9.6 | 12.4 | — | 8.9 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 14.8 | 13.3 | 15.5 | — | 17.9 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 15.3 | 13.7 | 15.8 | — | 11.2 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.9 | 9.8 | 11.1 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 11.0 | 9.6 | 11.4 | — | 6.7 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.3 | 9.3 | 11.0 | 0.9× | 4.5 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.3 | 9.2 | 10.8 | 0.9× | 2.2 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 13.3 | 12.4 | 14.2 | 1.2× | 6.7 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 29.1 | 27.9 | 32.3 | 2.6× | 24.6 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.4 | 8.7 | 10.0 | — | 2.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 10.3 | 9.2 | 10.6 | 1.1× | 2.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 31.1 | 29.4 | 32.9 | 3.3× | 29.0 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 39.5 | 37.2 | 41.8 | 4.2× | 42.4 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.4 | 8.8 | 9.8 | — | 2.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 30.6 | 29.1 | 31.4 | 3.3× | 31.2 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 41.2 | 39.6 | 45.1 | 4.4× | 35.7 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 20.6 | 19.1 | 21.0 | — | 26.8 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.8 | 32.2 | 34.1 | 1.6× | 29.0 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 40.3 | 38.4 | 42.1 | 2.0× | 31.2 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 9.2 | 8.8 | 9.9 | — | 0.0 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 11.3 | 10.7 | 11.8 | 1.2× | 2.2 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 29.6 | 27.5 | 31.5 | 3.2× | 24.6 | 6.1 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.0 | 8.9 | 10.3 | — | 8.9 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 24.5 | 21.3 | 26.7 | 2.4× | 8.9 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 31.7 | 28.0 | 33.0 | 3.2× | 29.0 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 46.8 | 43.1 | 47.6 | — | 98.2 | 3.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 47.7 | 42.8 | 48.4 | 1.0× | 80.4 | 3.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 58.6 | 54.7 | 59.6 | 1.3× | 49.1 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 107 | 102 | 126 | 2.3× | 80.4 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 139 | 127 | 361 | 3.0× | 150 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 88.5 | 75.5 | 102 | — | 136 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 136 | 109 | 154 | 2.9× | 172 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 36.4 | 34.4 | 40.3 | — | 37.9 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 36.7 | 35.2 | 38.1 | 1.0× | 29.0 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 36.1 | 33.8 | 36.5 | 1.0× | 26.8 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 40.7 | 38.5 | 41.3 | — | 55.8 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 35.6 | 33.0 | 36.7 | 0.9× | 29.0 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 29.1 | 28.3 | 30.6 | — | 29.0 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 29.3 | 27.7 | 31.8 | 1.0× | 17.9 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 27.2 | 24.0 | 28.5 | 0.9× | 20.1 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 39.4 | 34.9 | 42.7 | — | 29.0 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.8 | 22.5 | 25.7 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 59.3 | 52.5 | 70.4 | — | 109 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 63.6 | 54.1 | 79.6 | — | 98.2 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 36.6 | 32.9 | 40.9 | — | 60.3 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 24.7 | 21.9 | 26.5 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 58.3 | 52.6 | 80.4 | — | 73.7 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 78.5 | 57.8 | 267 | — | 121 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 9.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 109 | 43.3 | 241 | — | 259 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 38.5 | 35.7 | 261 | — | 201 | 4.1 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 39.0 | 36.3 | 41.6 | 1.0× | 279 | 4.4 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 79.8 | 75.8 | 81.8 | 2.1× | 415 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 409 | 398 | 438 | — | 408 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 407 | 373 | 433 | 10.6× | 388 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.9 | 10.0 | 12.6 | — | 6.7 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.3 | 10.2 | 11.8 | — | 8.9 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 15.0 | 13.2 | 15.7 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 16.3 | 14.0 | 17.6 | — | 8.9 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 10.0 | 8.7 | 11.5 | — | 2.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 11.3 | 10.3 | 12.1 | — | 2.2 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 10.9 | 9.8 | 11.5 | 1.0× | 8.9 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.4 | 9.7 | 11.6 | 0.9× | 6.7 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 14.4 | 13.7 | 19.1 | 1.3× | 2.2 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 30.1 | 28.3 | 32.1 | 2.7× | 22.3 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.7 | 9.4 | 9.9 | — | 6.7 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 10.3 | 9.0 | 14.5 | 1.1× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 31.4 | 29.7 | 32.8 | 3.2× | 26.8 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 44.0 | 39.9 | 45.6 | 4.5× | 33.5 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.6 | 12.2 | 13.1 | — | 2.2 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 33.0 | 31.6 | 37.1 | 2.6× | 29.0 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 44.0 | 42.7 | 44.3 | 3.5× | 40.2 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 28.8 | 25.6 | 29.4 | — | 46.9 | 4.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 44.7 | 40.9 | 51.4 | 1.6× | 44.6 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.1 | 49.3 | 55.3 | 1.7× | 53.6 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 9.2 | 9.0 | 9.8 | — | 0.0 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 10.9 | 10.1 | 11.9 | 1.2× | 6.7 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 28.5 | 27.5 | 30.5 | 3.1× | 22.3 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 24.0 | 22.8 | 24.8 | — | 20.1 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 41.8 | 40.9 | 42.5 | 1.7× | 29.0 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 46.1 | 43.3 | 52.6 | 1.9× | 37.9 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 533 | 453 | 604 | — | 1,324 | 7.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 543 | 485 | 583 | 1.0× | 1,353 | 7.8 |
| python script | 66 | 0 | 66 | +214% | all files identical | 491 | 474 | 552 | 0.9× | 478 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,426 | 1,394 | 1,509 | 2.7× | 946 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,512 | 1,243 | 1,757 | 2.8× | 1,397 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 219 | 185 | 443 | — | 509 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,079 | 972 | 1,549 | 2.0× | 1,433 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 42.3 | 38.3 | 43.9 | — | 89.3 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 45.4 | 38.3 | 285 | 1.1× | 84.8 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 39.8 | 39.1 | 44.3 | 0.9× | 44.6 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 61.3 | 57.9 | 290 | — | 203 | 12.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 56.0 | 49.4 | 257 | 0.9× | 103 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.3 | 28.5 | 34.4 | — | 55.8 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 32.3 | 29.5 | 34.4 | 1.1× | 20.1 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 29.5 | 27.7 | 31.5 | 1.0× | 17.9 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 43.0 | 40.9 | 43.2 | — | 42.4 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.4 | 28.0 | 28.7 | — | 22.3 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 97.8 | 78.9 | 101 | — | 112 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 139 | 124 | 146 | — | 71.4 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 41.4 | 40.2 | 43.2 | — | 31.2 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 27.9 | 26.2 | 29.9 | — | 22.3 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 86.8 | 70.3 | 94.5 | — | 78.1 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 139 | 123 | 333 | — | 132 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 63683?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 25.0 | 24.0 | 26.3 | — | 22.3 | 2.0 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,151 | 1,144 | 1,179 | — | 665 | 125.0 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 43.0 | 39.7 | 46.8 | — | 46.9 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 167 | 166 | 181 | — | 51.3 | 2.1 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,263 | 1,238 | 1,320 | 7.6× | 699 | 124.4 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 40.1 | 30.7 | 55.4 | — | 6.7 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 113 | 95.8 | 135 | — | 82.6 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 80.2 | 65.3 | 92.2 | — | 55.8 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 772 | 768 | 783 | — | 13.4 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,168 | 847 | 1,319 | — | 179 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 880 | 784 | 951 | — | 413 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,308 | 858 | 1,317 | — | 84.8 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,203 | 1,191 | 1,229 | — | 87.1 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 737 | 722 | 744 | — | 2,006 | 117.7 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,478 | 1,432 | 1,681 | — | 4,037 | 128.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 515 | 373 | 535 | — | 1,516 | 43.4 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 837 | 811 | 1,031 | — | 2,553 | 107.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
