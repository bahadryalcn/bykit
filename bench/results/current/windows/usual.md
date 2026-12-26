# bykit vs the usual tools: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 731ba0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; sqlite3: 3.51.1 2025-11-28 17:28:25 281fc0e9afc38674b9b0991943b9e9d1e64c6cbdb133d35f6f5c87ff6af38a88 (64-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 8.8 | 8.5 |
| rg --version | 6.0 | 5.9 |
| git --version | 22.8 | 22.2 |
| python -c pass | 23.5 | 22.8 |
| node -e 0 | 50.1 | 47.8 |
| bash -c : | 25.3 | 24.2 |
| powershell -NoProfile -c 0 | 175 | 172 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 134 | 130 | 137 | — | 103 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 135 | 129 | 135 | 1.0× | 64.7 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 191 | 181 | 194 | — | 181 | 5.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 448 | 435 | 449 | — | 482 | 15.8 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 16.7 | 14.8 | 29.5 | — | 13.4 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 55.1 | 54.4 | 58.7 | — | 55.8 | 7.4 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 33.2 | 31.7 | 33.4 | 2.0× | 42.4 | 6.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 17.3 | 16.2 | 17.5 | — | 6.7 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 46.7 | 45.7 | 48.8 | — | 51.3 | 7.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 66.3 | 65.7 | 67.6 | 3.8× | 69.2 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 33.9 | 33.4 | 34.3 | 2.0× | 29.0 | 6.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.8s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.9 | 16.4 | 18.7 | — | 53.6 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.4 | 15.7 | 18.1 | — | 42.4 | 1.7 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 15.5 | 15.2 | 16.7 | 0.9× | 37.9 | 1.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 31.6 | 30.8 | 31.6 | 1.8× | 40.2 | 3.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 54.0 | 53.1 | 55.1 | — | 49.1 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 52.0 | 51.0 | 53.6 | 3.0× | 49.1 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 11.0 | 10.6 | 12.0 | — | 15.6 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.5 | 10.4 | 11.0 | — | 4.5 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 13.5 | 13.3 | 14.0 | — | 8.9 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 26.7 | 25.5 | 30.0 | — | 20.1 | 6.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.3 | 8.8 | 10.2 | — | 2.2 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 11.1 | 10.7 | 11.2 | — | 6.7 | 1.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.7 | 10.5 | 11.0 | 1.0× | 17.9 | 1.8 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.5 | 10.3 | 10.9 | 1.0× | 13.4 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 14.1 | 13.7 | 14.3 | 1.3× | 6.7 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 32.7 | 32.3 | 33.0 | 3.0× | 35.7 | 6.1 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.2 | 8.7 | 9.3 | — | 8.9 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 9.6 | 9.4 | 9.9 | 1.0× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 34.7 | 34.5 | 35.2 | 3.8× | 40.2 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.5 | 53.7 | 56.9 | 6.1× | 51.3 | 15.7 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.5 | 8.9 | 10.0 | — | 4.5 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 35.2 | 35.0 | 35.6 | 3.7× | 31.2 | 6.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 55.4 | 53.7 | 58.6 | 5.8× | 58.0 | 15.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 69.0 | 61.1 | 76.4 | — | 22.3 | 1.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 39.8 | 39.2 | 44.3 | 0.6× | 37.9 | 6.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 53.6 | 52.0 | 53.9 | 0.8× | 51.3 | 15.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 9.5 | 9.0 | 9.6 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 7.2 | 6.9 | 7.3 | 0.8× | 6.7 | 0.8 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 31.8 | 31.3 | 34.3 | 3.4× | 31.2 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 9.5 | 9.4 | 9.9 | — | 13.4 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 14.6 | 14.0 | 16.1 | 1.5× | 13.4 | 0.8 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 32.0 | 31.0 | 32.6 | 3.4× | 31.2 | 6.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 361 | 295 | 373 | — | 118 | 1.6 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 343 | 311 | 344 | 0.9× | 82.6 | 1.6 |
| python script | 66 | 0 | 66 | +230% | all files identical | 75.6 | 74.4 | 75.9 | 0.2× | 73.7 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 271 | 259 | 275 | 0.8× | 109 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 265 | 251 | 270 | 0.7× | 181 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 89.1 | 83.9 | 91.4 | — | 98.2 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 234 | 228 | 244 | 0.6× | 176 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 41.2 | 41.0 | 42.1 | — | 44.6 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 41.6 | 40.5 | 42.4 | 1.0× | 42.4 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 32.4 | 31.7 | 33.2 | 0.8× | 40.2 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 51.4 | 50.3 | 57.3 | — | 93.8 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 35.1 | 33.8 | 35.2 | 0.7× | 37.9 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 36.0 | 35.2 | 36.9 | — | 33.5 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 35.6 | 35.1 | 36.1 | 1.0× | 44.6 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.1 | 25.4 | 26.2 | 0.7× | 15.6 | 4.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 147 | 155 | — | 100% | 37.6 | 37.1 | 38.1 | — | 33.5 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 22.8 | 22.6 | 23.2 | — | 20.1 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 72.1 | 58.5 | 80.5 | — | 87.1 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 65.4 | 61.6 | 67.8 | — | 100 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 37.9 | 36.7 | 38.4 | — | 35.7 | 5.6 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 23.8 | 22.7 | 24.0 | — | 22.3 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 73.4 | 64.9 | 87.0 | — | 87.1 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 64.9 | 62.1 | 69.8 | — | 98.2 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 28.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 86.4 | 81.6 | 87.5 | — | 275 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 78.9 | 76.1 | 80.3 | — | 252 | 2.5 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 99.7 | 95.2 | 105 | 1.3× | 317 | 2.4 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 147 | 145 | 149 | 1.9× | 444 | 34.5 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 553 | 526 | 569 | — | 547 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 519 | 497 | 527 | 6.6× | 500 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.9 | 12.3 | 13.9 | — | 11.2 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.5 | 12.4 | 13.3 | — | 13.4 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 14.9 | 14.6 | 15.0 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 27.5 | 26.5 | 28.2 | — | 31.2 | 6.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.7 | 9.3 | 9.7 | — | 6.7 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.1 | 12.4 | 13.4 | — | 11.2 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 12.5 | 12.3 | 12.9 | 1.0× | 8.9 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 12.4 | 12.1 | 12.7 | 1.0× | 17.9 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 15.3 | 15.1 | 15.8 | 1.2× | 13.4 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 33.9 | 33.9 | 34.3 | 2.6× | 31.2 | 7.5 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.4 | 8.9 | 9.6 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 9.8 | 9.6 | 10.0 | 1.0× | 11.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 36.0 | 35.0 | 36.6 | 3.8× | 31.2 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 57.6 | 54.9 | 57.7 | 6.1× | 51.3 | 15.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 13.4 | 12.8 | 14.1 | — | 13.4 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 37.3 | 36.7 | 38.0 | 2.8× | 31.2 | 7.6 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 59.3 | 58.8 | 60.6 | 4.4× | 67.0 | 16.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 59.6 | 55.2 | 72.5 | — | 44.6 | 4.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 59.0 | 58.2 | 60.1 | 1.0× | 55.8 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 74.8 | 72.8 | 76.2 | 1.3× | 78.1 | 23.1 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 9.5 | 9.3 | 10.0 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 7.2 | 7.0 | 7.5 | 0.8× | 6.7 | 0.8 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 32.0 | 31.6 | 32.5 | 3.4× | 33.5 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 25.7 | 25.1 | 26.2 | — | 20.1 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 40.1 | 39.3 | 40.6 | 1.6× | 40.2 | 3.0 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 48.2 | 47.7 | 49.5 | 1.9× | 46.9 | 8.2 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, GitHub-hosted runner**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 5,756 | 5,656 | 6,060 | — | 1,848 | 4.2 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 7,096 | 5,839 | 7,354 | 1.2× | 1,855 | 4.1 |
| python script | 66 | 0 | 66 | +214% | all files identical | 755 | 747 | 790 | 0.1× | 768 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 5,167 | 4,735 | 5,361 | 0.9× | 1,520 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 3,849 | 3,557 | 4,017 | 0.7× | 1,944 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 406 | 401 | 430 | — | 688 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 3,448 | 3,275 | 3,608 | 0.6× | 1,806 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 58.4 | 57.2 | 62.6 | — | 105 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 57.7 | 57.1 | 58.1 | 1.0× | 96.0 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 49.5 | 48.0 | 51.6 | 0.8× | 75.9 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 94.4 | 85.8 | 96.0 | — | 185 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 67.5 | 67.2 | 67.8 | 0.7× | 103 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 38.5 | 37.5 | 39.6 | — | 42.4 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 38.8 | 38.1 | 38.9 | 1.0× | 33.5 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.3 | 28.2 | 29.2 | 0.7× | 24.6 | 6.4 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | — | 100% | 47.1 | 46.9 | 48.0 | — | 51.3 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.1 | 27.6 | 28.2 | — | 26.8 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 109 | 82.9 | 115 | — | 91.5 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 112 | 93.1 | 113 | — | 112 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 47.2 | 46.3 | 48.0 | — | 49.1 | 5.6 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 27.8 | 27.6 | 28.7 | — | 31.2 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 101 | 79.1 | 113 | — | 96.0 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 111 | 79.3 | 125 | — | 109 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 50486?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 11.9 | 10.6 | 12.2 | — | 11.2 | 1.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,168 | 1,151 | 1,172 | — | 1,179 | 148.1 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 28.3 | 25.9 | 28.8 | — | 35.7 | 3.4 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 121 | 119 | 122 | — | 15.6 | 1.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,245 | 1,228 | 1,249 | 10.3× | 1,156 | 147.4 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 42 | 51 | — | 200 OK | 33.3 | 30.2 | 55.4 | — | 20.1 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 162 | 116 | 186 | — | 134 | 12.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 103 | 97.8 | 110 | — | 89.3 | 48.4 |

#### Wait until a server answers

**Windows x64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 807 | 790 | 821 | — | 17.9 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,150 | 1,145 | 1,154 | — | 147 | 6.4 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 925 | 915 | 929 | — | 324 | 6.4 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,460 | 1,250 | 1,464 | — | 232 | 15.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,352 | 1,250 | 1,355 | — | 237 | 15.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 146 | 188 | — | 4/4 PNGs | 1,632 | 1,510 | 1,666 | — | 2,512 | 38.8 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 2,527 | 2,386 | 2,572 | — | 5,519 | 115.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,340 | 1,201 | 1,377 | — | 2,106 | 39.0 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,799 | 1,778 | 1,820 | — | 2,916 | 106.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
