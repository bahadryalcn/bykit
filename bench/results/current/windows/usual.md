# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.4 | 9.2 |
| rg --version | 7.6 | 6.5 |
| git --version | 25.2 | 22.0 |
| python -c pass | 26.0 | 24.7 |
| node -e 0 | 39.6 | 35.9 |
| bash -c : | 19.3 | 17.3 |
| powershell -NoProfile -c 0 | 178 | 175 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 470 | 138 | 638 | — | 96.0 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 551 | 137 | 644 | 1.2× | 114 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 359 | 345 | 633 | — | 292 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 984 | 599 | 1,419 | — | 473 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 18.0 | 16.3 | 20.9 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 63.3 | 54.0 | 64.7 | — | 55.8 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 44.2 | 40.4 | 45.6 | 2.5× | 35.7 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 21.8 | 17.7 | 23.2 | — | 13.4 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 60.8 | 50.1 | 63.5 | — | 51.3 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 78.5 | 66.9 | 82.4 | 3.6× | 67.0 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 49.6 | 46.7 | 54.8 | 2.3× | 37.9 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 30.8 | 25.4 | 31.4 | — | 15.6 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 28.1 | 25.0 | 28.8 | — | 20.1 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 24.3 | 23.0 | 26.9 | 0.9× | 15.6 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 52.4 | 43.5 | 54.2 | 1.9× | 71.4 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 58.4 | 53.7 | 63.0 | — | 42.4 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 60.4 | 54.0 | 62.4 | 2.1× | 44.6 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 18.2 | 14.8 | 29.1 | — | 11.2 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 17.8 | 13.8 | 20.5 | — | 8.9 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 25.1 | 18.9 | 25.7 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 26.7 | 20.0 | 32.6 | — | 15.6 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 17.3 | 12.9 | 20.0 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 15.2 | 13.6 | 17.4 | — | 6.7 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 13.9 | 13.4 | 16.9 | 0.9× | 8.9 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 16.7 | 14.4 | 19.0 | 1.1× | 20.1 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 20.9 | 18.1 | 22.5 | 1.4× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 41.6 | 34.8 | 42.9 | 2.7× | 40.2 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 14.7 | 13.5 | 16.3 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 15.6 | 12.6 | 17.2 | 1.1× | 13.4 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 43.6 | 36.4 | 48.2 | 3.0× | 35.7 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.8 | 49.4 | 71.6 | 3.8× | 40.2 | 19.0 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 16.1 | 14.5 | 16.5 | — | 11.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 51.9 | 45.1 | 53.1 | 3.2× | 44.6 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 65.7 | 58.3 | 69.4 | 4.1× | 49.1 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 31.1 | 28.2 | 33.9 | — | 37.9 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 49.0 | 45.3 | 51.9 | 1.6× | 40.2 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 59.0 | 53.2 | 59.9 | 1.9× | 46.9 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 13.6 | 11.8 | 15.9 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 18.0 | 15.0 | 20.4 | 1.3× | 13.4 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 43.1 | 39.3 | 47.4 | 3.2× | 33.5 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 16.5 | 15.4 | 17.7 | — | 13.4 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 41.3 | 35.6 | 44.2 | 2.5× | 26.8 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 47.2 | 40.2 | 48.5 | 2.9× | 31.2 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 55.2 | 51.4 | 57.8 | — | 107 | 3.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 53.7 | 50.2 | 54.4 | 1.0× | 93.8 | 3.4 |
| python script | 66 | 0 | 66 | +230% | all files identical | 64.7 | 59.8 | 68.9 | 1.2× | 53.6 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 118 | 114 | 120 | 2.1× | 84.8 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 147 | 136 | 160 | 2.7× | 161 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 95.2 | 86.5 | 330 | — | 192 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 149 | 135 | 370 | 2.7× | 225 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 38.5 | 34.6 | 39.9 | — | 31.2 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 40.2 | 35.9 | 42.9 | 1.0× | 37.9 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 36.6 | 35.0 | 36.9 | 1.0× | 26.8 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 262 | 39.9 | 294 | — | 138 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 41.9 | 35.0 | 48.2 | 0.2× | 62.5 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.4 | 27.5 | 530 | — | 15.6 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 28.2 | 26.5 | 31.0 | 0.9× | 17.9 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.7 | 26.2 | 270 | 1.0× | 55.8 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 38.9 | 37.5 | 40.4 | — | 29.0 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 26.5 | 25.4 | 29.1 | — | 20.1 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 70.4 | 64.2 | 87.0 | — | 91.5 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 70.7 | 61.8 | 92.6 | — | 105 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 40.2 | 37.9 | 42.1 | — | 73.7 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 27.7 | 23.7 | 28.0 | — | 26.8 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 85.6 | 72.9 | 88.1 | — | 82.6 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 77.2 | 57.0 | 78.7 | — | 75.9 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 11.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 50.2 | 43.7 | 51.7 | — | 203 | 3.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 41.1 | 38.2 | 42.4 | — | 232 | 4.0 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 41.4 | 38.6 | 44.4 | 1.0× | 263 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 80.3 | 75.4 | 84.6 | 2.0× | 489 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 398 | 392 | 419 | — | 386 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 405 | 386 | 422 | 9.9× | 391 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.8 | 10.9 | 13.7 | — | 8.9 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.1 | 10.2 | 13.9 | — | 8.9 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 15.1 | 14.3 | 15.9 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 15.8 | 15.1 | 18.0 | — | 13.4 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 10.5 | 9.8 | 11.8 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 11.8 | 10.8 | 14.1 | — | 8.9 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 12.0 | 11.1 | 12.9 | 1.0× | 8.9 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 11.3 | 10.3 | 11.4 | 1.0× | 8.9 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 15.3 | 14.5 | 16.8 | 1.3× | 11.2 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 32.0 | 29.8 | 36.4 | 2.7× | 24.6 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.5 | 9.6 | 11.4 | — | 13.4 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.6 | 10.0 | 11.7 | 1.1× | 8.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 36.8 | 32.9 | 38.3 | 3.5× | 31.2 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 46.1 | 42.5 | 48.6 | 4.4× | 40.2 | 19.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.4 | 11.0 | 15.1 | — | 8.9 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 36.1 | 34.2 | 267 | 2.9× | 22.3 | 7.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 45.6 | 41.8 | 51.9 | 3.7× | 37.9 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 28.9 | 27.9 | 649 | — | 20.1 | 4.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 46.8 | 43.3 | 51.7 | 1.6× | 42.4 | 8.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 58.3 | 49.5 | 254 | 2.0× | 46.9 | 26.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 9.9 | 9.7 | 21.1 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 12.1 | 11.7 | 14.1 | 1.2× | 6.7 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 32.1 | 28.4 | 34.1 | 3.2× | 26.8 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 25.9 | 24.7 | 27.0 | — | 22.3 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 48.2 | 46.1 | 51.7 | 1.9× | 33.5 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 49.4 | 44.6 | 51.4 | 1.9× | 44.6 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 568 | 531 | 577 | — | 1,424 | 7.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 575 | 532 | 600 | 1.0× | 1,158 | 8.1 |
| python script | 66 | 0 | 66 | +214% | all files identical | 453 | 423 | 496 | 0.8× | 442 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,588 | 1,385 | 1,627 | 2.8× | 1,056 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,431 | 1,310 | 1,590 | 2.5× | 1,371 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 390 | 184 | 408 | — | 574 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 995 | 974 | 1,538 | 1.8× | 1,364 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 49.5 | 38.5 | 263 | — | 123 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 40.0 | 36.7 | 465 | 0.8× | 87.1 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 250 | 39.3 | 263 | 5.0× | 91.5 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 264 | 56.6 | 293 | — | 138 | 12.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 56.6 | 50.2 | 471 | 0.2× | 174 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.3 | 26.6 | 30.9 | — | 29.0 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 29.8 | 28.2 | 33.0 | 1.0× | 51.3 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.2 | 26.6 | 31.0 | 0.9× | 22.3 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 42.2 | 39.8 | 43.3 | — | 37.9 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 27.1 | 25.3 | 29.2 | — | 20.1 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 82.3 | 69.6 | 99.7 | — | 80.4 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 137 | 124 | 138 | — | 105 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 40.2 | 39.5 | 43.8 | — | 40.2 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 27.8 | 26.1 | 28.8 | — | 29.0 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 84.8 | 81.6 | 106 | — | 123 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 126 | 109 | 129 | — | 73.7 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 52169?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 10 | 16 | — | PID found | 25.7 | 22.6 | 33.2 | — | 24.6 | 2.0 |
| PowerShell Get-NetTCPConnection | 49 | 39 | 88 | — | PID found | 1,031 | 990 | 1,041 | — | 580 | 124.9 |
| netstat -ano | findstr ¹ | 10 | 102 | 112 | — | PID found | 42.3 | 37.8 | 233 | — | 49.1 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 170 | 156 | 230 | — | 58.0 | 2.1 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,207 | 1,097 | 1,303 | 7.1× | 667 | 124.4 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 66.8 | 35.2 | 268 | — | 2.2 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 139 | 125 | 315 | — | 109 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 87.7 | 75.4 | 94.9 | — | 67.0 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 772 | 769 | 795 | — | 15.6 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 844 | 817 | 1,149 | — | 299 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 883 | 789 | 1,830 | — | 402 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,307 | 835 | 1,314 | — | 87.1 | 12.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,204 | 1,190 | 1,211 | — | 78.1 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 983 | 759 | 998 | — | 2,156 | 118.6 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,891 | 1,557 | 1,901 | — | 4,416 | 131.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 537 | 383 | 546 | — | 1,356 | 43.2 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 992 | 899 | 1,114 | — | 2,644 | 107.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
