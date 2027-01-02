# bykit vs the usual tools: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; sqlite3: 3.51.1 2025-11-28 17:28:25 281fc0e9afc38674b9b0991943b9e9d1e64c6cbdb133d35f6f5c87ff6af38a88 (64-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.5 | 6.8 |
| rg --version | 5.1 | 4.8 |
| git --version | 18.1 | 17.9 |
| python -c pass | 19.5 | 18.9 |
| node -e 0 | 43.5 | 42.0 |
| bash -c : | 21.0 | 20.2 |
| powershell -NoProfile -c 0 | 142 | 139 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 143 | 125 | 184 | — | 62.5 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 127 | 121 | 135 | 0.9× | 73.7 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 164 | 160 | 166 | — | 150 | 5.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 390 | 375 | 390 | — | 393 | 15.8 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 14.9 | 13.8 | 15.8 | — | 15.6 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 46.7 | 45.4 | 48.6 | — | 46.9 | 7.4 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 28.6 | 28.0 | 29.8 | 1.9× | 31.2 | 6.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 15.6 | 14.2 | 16.8 | — | 8.9 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 38.4 | 37.5 | 38.7 | — | 44.6 | 7.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 54.9 | 53.9 | 55.8 | 3.5× | 49.1 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 28.6 | 28.0 | 29.0 | 1.8× | 26.8 | 6.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 3.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 14.6 | 13.1 | 14.9 | — | 17.9 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 14.7 | 12.5 | 15.2 | — | 11.2 | 1.7 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 13.2 | 12.0 | 13.9 | 0.9× | 26.8 | 1.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 24.2 | 23.8 | 24.6 | 1.6× | 24.6 | 3.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 39.0 | 38.1 | 40.9 | — | 35.7 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 38.0 | 37.2 | 39.8 | 2.6× | 35.7 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 9.1 | 9.0 | 9.3 | — | 4.5 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.8 | 8.6 | 9.4 | — | 13.4 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 11.4 | 10.9 | 11.6 | — | 2.2 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 22.4 | 21.2 | 23.9 | — | 15.6 | 6.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 8.0 | 7.5 | 8.3 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 9.4 | 9.0 | 9.8 | — | 8.9 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 8.9 | 8.5 | 9.3 | 0.9× | 8.9 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 8.8 | 8.3 | 9.3 | 0.9× | 11.2 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 11.8 | 11.3 | 12.5 | 1.3× | 8.9 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 27.1 | 26.4 | 28.8 | 2.9× | 20.1 | 6.0 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.0 | 7.6 | 8.2 | — | 6.7 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 8.2 | 7.9 | 8.7 | 1.0× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 28.5 | 27.7 | 28.8 | 3.6× | 31.2 | 6.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 47.1 | 46.1 | 48.0 | 5.9× | 46.9 | 15.9 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.4 | 8.3 | 8.7 | — | 2.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 30.1 | 28.9 | 31.3 | 3.6× | 24.6 | 6.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 49.0 | 48.4 | 49.8 | 5.8× | 55.8 | 15.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 62.1 | 41.7 | 73.1 | — | 17.9 | 1.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.6 | 32.8 | 34.1 | 0.5× | 31.2 | 6.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.3 | 46.8 | 48.6 | 0.8× | 49.1 | 15.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 8.8 | 8.2 | 9.1 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 6.5 | 6.2 | 7.1 | 0.7× | 2.2 | 0.8 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 28.3 | 27.2 | 29.3 | 3.2× | 26.8 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 8.6 | 8.4 | 8.8 | — | 4.5 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 12.8 | 12.5 | 13.1 | 1.5× | 4.5 | 0.8 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 27.3 | 27.0 | 28.4 | 3.2× | 29.0 | 6.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 372 | 292 | 501 | — | 69.2 | 1.8 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 390 | 311 | 490 | 1.0× | 98.2 | 1.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 58.2 | 56.9 | 59.0 | 0.2× | 58.0 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 323 | 265 | 396 | 0.9× | 103 | 7.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 253 | 225 | 299 | 0.7× | 150 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 76.4 | 74.4 | 76.9 | — | 105 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 283 | 220 | 379 | 0.8× | 143 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 34.3 | 33.1 | 35.5 | — | 31.2 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 34.4 | 32.9 | 34.6 | 1.0× | 35.7 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 25.9 | 25.1 | 25.9 | 0.8× | 20.1 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 44.2 | 42.2 | 45.1 | — | 71.4 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 27.4 | 26.9 | 27.8 | 0.6× | 24.6 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.5 | 29.6 | 31.1 | — | 33.5 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 29.9 | 29.4 | 30.6 | 1.0× | 24.6 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 21.2 | 21.1 | 21.6 | 0.7× | 20.1 | 4.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 128 | 136 | — | 100% | 31.9 | 31.7 | 33.3 | — | 31.2 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 20.2 | 19.5 | 22.2 | — | 22.3 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 55.3 | 52.8 | 57.5 | — | 73.7 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 53.4 | 51.8 | 55.2 | — | 80.4 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 33.3 | 31.6 | 34.0 | — | 35.7 | 5.6 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 20.9 | 19.5 | 21.1 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 62.4 | 53.4 | 75.6 | — | 69.2 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 54.1 | 51.9 | 58.9 | — | 75.9 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 42.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 58.4 | 56.7 | 59.0 | — | 181 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 55.7 | 53.9 | 58.2 | — | 170 | 2.4 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 65.4 | 64.6 | 72.4 | 1.2× | 203 | 2.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 101 | 100 | 107 | 1.8× | 301 | 34.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 344 | 340 | 348 | — | 342 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 329 | 319 | 342 | 5.9× | 319 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.6 | 10.1 | 10.7 | — | 6.7 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.4 | 9.8 | 10.5 | — | 11.2 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 12.4 | 12.0 | 12.5 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 23.2 | 21.4 | 23.5 | — | 24.6 | 6.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.3 | 7.9 | 8.4 | — | 6.7 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 10.4 | 10.1 | 10.7 | — | 8.9 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 10.1 | 9.9 | 10.6 | 1.0× | 6.7 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 9.9 | 9.8 | 10.0 | 1.0× | 8.9 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 12.4 | 12.1 | 12.4 | 1.2× | 6.7 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 27.5 | 26.8 | 28.2 | 2.7× | 24.6 | 7.4 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.9 | 7.4 | 8.1 | — | 11.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 8.3 | 8.1 | 8.9 | 1.1× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 28.9 | 28.1 | 29.5 | 3.7× | 35.7 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 46.8 | 45.8 | 47.6 | 5.9× | 46.9 | 15.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 11.7 | 11.3 | 11.7 | — | 11.2 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 31.4 | 30.4 | 33.1 | 2.7× | 29.0 | 7.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 50.6 | 49.3 | 52.0 | 4.3× | 53.6 | 16.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 79.3 | 57.7 | 82.7 | — | 29.0 | 4.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 49.5 | 48.4 | 51.7 | 0.6× | 49.1 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 64.2 | 62.1 | 68.4 | 0.8× | 62.5 | 22.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.8 | 7.5 | 9.3 | — | 13.4 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 6.3 | 5.8 | 6.7 | 0.7× | 0.0 | 0.8 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 26.7 | 26.0 | 27.2 | 3.0× | 31.2 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 23.1 | 22.3 | 23.6 | — | 22.3 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 34.9 | 33.2 | 35.1 | 1.5× | 31.2 | 3.0 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 41.5 | 40.9 | 42.0 | 1.8× | 37.9 | 8.2 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, GitHub-hosted runner**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 7,101 | 6,325 | 9,933 | — | 1,279 | 4.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 7,853 | 5,588 | 13,289 | 1.1× | 1,342 | 4.3 |
| python script | 66 | 0 | 66 | +214% | all files identical | 520 | 507 | 699 | 0.1× | 507 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 8,018 | 5,200 | 10,273 | 1.1× | 1,170 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 5,056 | 3,509 | 6,689 | 0.7× | 1,471 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 301 | 280 | 304 | — | 478 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 4,934 | 3,336 | 5,758 | 0.7× | 1,395 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 45.1 | 43.8 | 45.4 | — | 64.7 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 44.9 | 43.8 | 45.2 | 1.0× | 58.0 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 36.7 | 35.6 | 37.6 | 0.8× | 53.6 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 68.9 | 63.3 | 72.2 | — | 138 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 48.0 | 47.9 | 48.6 | 0.7× | 71.4 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 32.7 | 32.3 | 33.7 | — | 29.0 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 32.5 | 31.8 | 33.0 | 1.0× | 40.2 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 23.6 | 23.4 | 24.0 | 0.7× | 22.3 | 6.4 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 138 | 146 | — | 100% | 40.0 | 39.2 | 40.8 | — | 49.1 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 24.0 | 23.7 | 24.4 | — | 17.9 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 87.1 | 69.8 | 94.6 | — | 80.4 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 96.7 | 79.1 | 111 | — | 89.3 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 39.5 | 39.3 | 40.4 | — | 51.3 | 5.6 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 23.7 | 23.5 | 24.2 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 93.4 | 71.5 | 101 | — | 75.9 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 96.0 | 77.6 | 110 | — | 91.5 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57452?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 10.5 | 9.6 | 11.2 | — | 8.9 | 1.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 924 | 917 | 929 | — | 929 | 148.0 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 22.2 | 20.6 | 23.1 | — | 24.6 | 3.4 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 119 | 115 | 122 | — | 15.6 | 1.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,051 | 1,018 | 1,073 | 8.9× | 929 | 147.5 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 44 | 53 | — | 200 OK | 40.8 | 27.7 | 47.2 | — | 6.7 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 126 | 101 | 127 | — | 91.5 | 12.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 76.6 | 68.2 | 82.2 | — | 62.5 | 48.4 |

#### Wait until a server answers

**Windows x64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 798 | 774 | 810 | — | 17.9 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,121 | 1,117 | 1,126 | — | 154 | 6.4 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 876 | 866 | 881 | — | 306 | 6.4 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,395 | 1,199 | 1,399 | — | 185 | 15.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,299 | 1,281 | 1,307 | — | 185 | 15.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 148 | 190 | — | 4/4 PNGs | 1,690 | 1,387 | 1,794 | — | 1,669 | 40.6 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 2,235 | 2,058 | 2,330 | — | 3,744 | 115.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,548 | 1,375 | 1,692 | — | 1,406 | 39.2 |
| Python Playwright script ¹ | 143 | 23 | 166 | — | 100% | 2,035 | 1,712 | 2,094 | — | 1,972 | 106.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
