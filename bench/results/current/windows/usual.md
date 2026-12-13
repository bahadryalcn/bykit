# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 17.5 | 15.0 |
| rg --version | 15.2 | 11.8 |
| git --version | 43.6 | 39.9 |
| python -c pass | 39.8 | 36.2 |
| node -e 0 | 55.6 | 51.1 |
| bash -c : | 29.7 | 27.6 |
| powershell -NoProfile -c 0 | 237 | 230 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 210 | 200 | 281 | — | 98.2 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 283 | 199 | 292 | 1.3× | 114 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 329 | 297 | 416 | — | 263 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 537 | 449 | 562 | — | 440 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 28.5 | 22.6 | 31.2 | — | 15.6 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 71.1 | 65.7 | 71.7 | — | 58.0 | 7.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 56.0 | 44.4 | 96.6 | 2.0× | 46.9 | 6.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 23.9 | 22.1 | 106 | — | 13.4 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 57.9 | 54.9 | 58.9 | — | 49.1 | 7.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 73.7 | 70.9 | 76.3 | 3.1× | 64.7 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 48.0 | 43.8 | 49.0 | 2.0× | 44.6 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.6s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 25.9 | 24.1 | 31.3 | — | 35.7 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 27.3 | 23.3 | 30.2 | — | 33.5 | 3.5 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 25.7 | 20.4 | 29.6 | 0.9× | 84.8 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 49.7 | 47.1 | 56.6 | 1.8× | 123 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 46.1 | 43.8 | 50.4 | — | 40.2 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 49.7 | 45.7 | 50.9 | 1.8× | 42.4 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 25.6 | 21.5 | 27.9 | — | 17.9 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 26.1 | 22.4 | 29.3 | — | 22.3 | 4.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 23.2 | 21.7 | 23.5 | — | 15.6 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 24.6 | 23.2 | 25.4 | — | 20.1 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 18.4 | 15.0 | 19.2 | — | 11.2 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 26.8 | 22.4 | 28.8 | — | 20.1 | 4.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 27.0 | 22.0 | 28.1 | 1.0× | 20.1 | 4.9 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 24.3 | 21.2 | 25.3 | 0.9× | 15.6 | 6.0 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 50.1 | 47.2 | 51.1 | 1.9× | 40.2 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 17.3 | 15.3 | 21.8 | — | 11.2 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 17.7 | 16.1 | 18.6 | 1.0× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 49.7 | 47.7 | 50.6 | 2.9× | 42.4 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 58.8 | 54.2 | 60.2 | 3.4× | 55.8 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 18.0 | 15.4 | 18.0 | — | 11.2 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 50.3 | 45.7 | 51.0 | 2.8× | 40.2 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 64.0 | 56.0 | 67.5 | 3.6× | 44.6 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 39.8 | 35.9 | 41.7 | — | 29.0 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 59.3 | 57.6 | 131 | 1.5× | 51.3 | 7.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 63.1 | 58.2 | 73.2 | 1.6× | 60.3 | 18.4 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 16.7 | 14.5 | 18.1 | — | 6.7 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 24.1 | 19.3 | 24.6 | 1.4× | 22.3 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 45.1 | 42.4 | 134 | 2.7× | 37.9 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 15.9 | 15.4 | 21.2 | — | 11.2 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 41.2 | 39.8 | 140 | 2.6× | 29.0 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 47.6 | 45.7 | 54.3 | 3.0× | 37.9 | 6.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 84.8 | 79.4 | 87.8 | — | 93.8 | 3.0 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 81.9 | 76.8 | 88.5 | 1.0× | 103 | 3.0 |
| python script | 66 | 0 | 66 | -71% | all files identical | 84.5 | 82.0 | 88.8 | 1.0× | 82.6 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 270 | 251 | 270 | 3.2× | 147 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 197 | 166 | 273 | 2.3× | 241 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 116 | 102 | 204 | — | 205 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 178 | 151 | 257 | 2.1× | 237 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 73.5 | 69.3 | 83.6 | — | 87.1 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 56.0 | 51.8 | 61.5 | 0.8× | 51.3 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 79.6 | 75.3 | 84.4 | — | 132 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 58.3 | 54.1 | 142 | 0.7× | 49.1 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 66.7 | 63.5 | 151 | — | 125 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 47.3 | 44.5 | 131 | 0.7× | 62.5 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 60.8 | 56.3 | 64.1 | — | 49.1 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 39.0 | 37.1 | 40.8 | — | 33.5 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 106 | 83.0 | 188 | — | 132 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 108 | 86.3 | 170 | — | 105 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 54.9 | 52.5 | 60.7 | — | 53.6 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 36.8 | 35.6 | 40.6 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 108 | 92.2 | 192 | — | 129 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 109 | 105 | 121 | — | 129 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 26.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 69.5 | 63.9 | 150 | — | 391 | 6.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 59.2 | 56.0 | 61.2 | — | 449 | 6.3 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 60.3 | 53.8 | 61.5 | 1.0× | 429 | 4.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 114 | 106 | 116 | 1.9× | 730 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 533 | 508 | 542 | — | 516 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 508 | 482 | 532 | 8.6× | 493 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 28.7 | 27.5 | 30.4 | — | 17.9 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 88.1 | 28.1 | 116 | — | 20.1 | 5.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 26.6 | 23.7 | 107 | — | 15.6 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 25.4 | 23.7 | 26.3 | — | 22.3 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 17.4 | 16.0 | 18.3 | — | 8.9 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 26.5 | 25.6 | 27.6 | — | 17.9 | 5.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 28.0 | 25.2 | 31.6 | 1.1× | 22.3 | 5.2 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 23.0 | 20.9 | 24.8 | 0.9× | 13.4 | 6.0 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 48.3 | 46.3 | 50.9 | 1.8× | 40.2 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 18.4 | 14.9 | 19.7 | — | 11.2 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 17.4 | 16.1 | 20.1 | 0.9× | 13.4 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 56.0 | 48.6 | 59.3 | 3.0× | 49.1 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 60.6 | 57.6 | 68.4 | 3.3× | 62.5 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 21.0 | 19.2 | 21.6 | — | 8.9 | 3.2 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 52.7 | 49.8 | 56.2 | 2.5× | 44.6 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 63.7 | 59.0 | 66.1 | 3.0× | 55.8 | 21.5 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 47.3 | 44.9 | 51.9 | — | 24.6 | 7.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 68.6 | 65.2 | 70.6 | 1.5× | 60.3 | 8.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 72.2 | 69.5 | 134 | 1.5× | 64.7 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 18.3 | 17.2 | 19.6 | — | 13.4 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 22.7 | 20.9 | 23.7 | 1.2× | 13.4 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 52.0 | 48.3 | 139 | 2.8× | 42.4 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 38.1 | 34.4 | 38.1 | — | 29.0 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 73.0 | 71.5 | 80.1 | 1.9× | 51.3 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 73.9 | 68.7 | 75.0 | 1.9× | 69.2 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 901 | 825 | 1,033 | — | 1,719 | 10.2 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 930 | 791 | 948 | 1.0× | 1,475 | 10.3 |
| python script | 66 | 0 | 66 | -72% | all files identical | 592 | 501 | 625 | 0.7× | 547 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,100 | 3,571 | 4,244 | 4.6× | 1,438 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 1,635 | 1,485 | 1,755 | 1.8× | 1,614 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 275 | 238 | 341 | — | 679 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,270 | 1,124 | 1,565 | 1.4× | 1,585 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 71.9 | 66.5 | 121 | — | 100 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 52.5 | 51.6 | 53.8 | 0.7× | 51.3 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 126 | 94.2 | 169 | — | 203 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 71.6 | 63.2 | 150 | 0.6× | 84.8 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 61.5 | 58.5 | 63.7 | — | 107 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 42.8 | 41.8 | 44.2 | 0.7× | 60.3 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 62.9 | 54.2 | 66.9 | — | 55.8 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 36.7 | 33.7 | 38.7 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 121 | 96.8 | 192 | — | 121 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 154 | 139 | 158 | — | 116 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 62.0 | 56.7 | 102 | — | 60.3 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 39.2 | 37.2 | 41.1 | — | 35.7 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 107 | 101 | 115 | — | 114 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 156 | 139 | 234 | — | 150 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 56358?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 39.5 | 35.5 | 39.9 | — | 31.2 | 2.5 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,404 | 1,308 | 1,432 | — | 799 | 112.6 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 58.1 | 54.7 | 64.2 | — | 64.7 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 198 | 196 | 212 | — | 82.6 | 2.6 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,525 | 1,477 | 1,641 | 7.7× | 850 | 112.6 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 39 | 48 | — | 200 OK | 34.9 | 31.9 | 57.2 | — | 13.4 | 1.3 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 175 | 138 | 190 | — | 141 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 104 | 85.9 | 115 | — | 62.5 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 797 | 794 | 800 | — | 13.4 | 1.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,205 | 825 | 1,284 | — | 194 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 876 | 847 | 984 | — | 420 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,343 | 1,330 | 1,359 | — | 118 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,246 | 1,227 | 1,263 | — | 121 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 143 | 185 | — | 4/4 PNGs | 1,013 | 995 | 1,015 | — | 2,766 | 119.1 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 2,115 | 1,965 | 2,149 | — | 4,428 | 131.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 524 | 504 | 603 | — | 1,759 | 43.6 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,136 | 1,089 | 1,228 | — | 2,369 | 107.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
