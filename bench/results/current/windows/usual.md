# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.26; commit: 9f0d419; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 18.5 | 14.8 |
| rg --version | 14.0 | 12.1 |
| git --version | 43.3 | 39.1 |
| python -c pass | 39.6 | 38.4 |
| node -e 0 | 52.8 | 49.9 |
| bash -c : | 29.4 | 27.7 |
| powershell -NoProfile -c 0 | 232 | 223 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 162 | 159 | 168 | — | 116 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 161 | 156 | 162 | 1.0× | 98.2 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 316 | 307 | 328 | — | 257 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 482 | 451 | 551 | — | 404 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 20.5 | 19.6 | 21.5 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 66.3 | 63.3 | 68.1 | — | 62.5 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 46.5 | 42.7 | 47.7 | 2.3× | 35.7 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 21.0 | 20.3 | 21.5 | — | 13.4 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 57.9 | 51.0 | 58.7 | — | 42.4 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 73.3 | 71.3 | 83.3 | 3.5× | 67.0 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 48.9 | 46.1 | 49.4 | 2.3× | 37.9 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.8s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 25.9 | 23.9 | 26.5 | — | 29.0 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 25.3 | 24.4 | 27.6 | — | 22.3 | 3.4 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 23.0 | 20.8 | 25.3 | 0.9× | 15.6 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 49.4 | 47.1 | 49.9 | 2.0× | 31.2 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 46.2 | 45.2 | 47.6 | — | 35.7 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 46.1 | 44.6 | 46.7 | 1.8× | 37.9 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 26.0 | 24.7 | 26.3 | — | 20.1 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 25.5 | 24.6 | 26.0 | — | 17.9 | 4.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 23.9 | 22.5 | 25.1 | — | 20.1 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 23.6 | 22.7 | 26.9 | — | 11.2 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 16.6 | 15.9 | 17.5 | — | 13.4 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 26.3 | 24.4 | 27.1 | — | 20.1 | 4.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 26.2 | 24.8 | 29.2 | 1.0× | 20.1 | 4.9 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 24.4 | 21.4 | 24.8 | 0.9× | 20.1 | 6.0 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 47.4 | 45.5 | 49.7 | 1.8× | 37.9 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 16.9 | 16.2 | 17.6 | — | 6.7 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 18.0 | 17.1 | 19.3 | 1.1× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 48.3 | 45.9 | 48.9 | 2.9× | 37.9 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 57.7 | 54.2 | 59.1 | 3.4× | 60.3 | 19.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 17.4 | 16.5 | 18.2 | — | 17.9 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 48.2 | 45.6 | 49.8 | 2.8× | 44.6 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 59.0 | 55.3 | 60.3 | 3.4× | 51.3 | 19.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 31.1 | 28.9 | 32.8 | — | 31.2 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 51.9 | 48.9 | 54.7 | 1.7× | 44.6 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 54.2 | 50.8 | 56.0 | 1.7× | 51.3 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 17.4 | 16.0 | 17.9 | — | 8.9 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 21.3 | 20.3 | 22.2 | 1.2× | 13.4 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 48.4 | 44.8 | 48.6 | 2.8× | 42.4 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 17.0 | 16.8 | 18.0 | — | 8.9 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 41.7 | 40.0 | 43.6 | 2.5× | 26.8 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 46.5 | 44.7 | 49.2 | 2.7× | 40.2 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 65.2 | 60.2 | 67.8 | — | 107 | 3.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 66.6 | 60.5 | 70.2 | 1.0× | 127 | 3.1 |
| python script | 66 | 0 | 66 | -71% | all files identical | 78.4 | 76.7 | 85.9 | 1.2× | 73.7 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 151 | 140 | 156 | 2.3× | 134 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 249 | 181 | 289 | 3.8× | 252 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 203 | 92.9 | 203 | — | 172 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 168 | 162 | 354 | 2.6× | 248 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 75.4 | 69.5 | 165 | — | 80.4 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 53.8 | 50.3 | 57.2 | 0.7× | 46.9 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 83.3 | 79.2 | 86.6 | — | 136 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 54.2 | 51.9 | 56.8 | 0.7× | 46.9 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 80.4 | 75.1 | 98.9 | — | 107 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 57.2 | 47.8 | 161 | 0.7× | 46.9 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 66.8 | 66.4 | 70.6 | — | 62.5 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 44.5 | 42.3 | 45.8 | — | 46.9 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 120 | 95.4 | 201 | — | 156 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 118 | 96.3 | 124 | — | 141 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 73.0 | 64.3 | 187 | — | 98.2 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 45.3 | 43.5 | 45.9 | — | 33.5 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 130 | 101 | 227 | — | 176 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 125 | 93.8 | 154 | — | 154 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 23.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 64.8 | 57.9 | 65.3 | — | 350 | 5.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 53.9 | 53.5 | 58.2 | — | 321 | 6.2 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 54.6 | 52.7 | 56.8 | 1.0× | 359 | 4.4 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 105 | 101 | 107 | 2.0× | 571 | 36.2 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 478 | 471 | 508 | — | 473 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 474 | 444 | 505 | 8.8× | 460 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 27.6 | 26.3 | 29.9 | — | 22.3 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 28.3 | 27.2 | 29.3 | — | 22.3 | 5.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 24.5 | 23.3 | 27.1 | — | 17.9 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 26.8 | 25.5 | 27.6 | — | 15.6 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 17.2 | 15.6 | 18.2 | — | 15.6 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 27.4 | 24.2 | 29.6 | — | 17.9 | 5.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 27.1 | 24.9 | 29.2 | 1.0× | 26.8 | 5.2 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 24.2 | 23.9 | 26.1 | 0.9× | 20.1 | 6.0 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 46.3 | 44.9 | 48.7 | 1.7× | 35.7 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 17.1 | 15.7 | 17.5 | — | 11.2 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 18.3 | 16.8 | 18.4 | 1.1× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 49.3 | 47.6 | 53.1 | 2.9× | 46.9 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 58.3 | 56.2 | 59.2 | 3.4× | 46.9 | 19.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 21.7 | 20.1 | 22.2 | — | 15.6 | 3.2 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 52.0 | 48.8 | 57.3 | 2.4× | 46.9 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 60.9 | 58.6 | 65.0 | 2.8× | 51.3 | 21.2 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 45.1 | 41.9 | 46.3 | — | 33.5 | 7.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 63.8 | 60.2 | 66.9 | 1.4× | 51.3 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 67.5 | 66.5 | 67.5 | 1.5× | 73.7 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 18.6 | 16.1 | 18.9 | — | 6.7 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 22.6 | 20.9 | 23.4 | 1.2× | 13.4 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 46.9 | 44.8 | 52.0 | 2.5× | 37.9 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 34.9 | 34.1 | 37.0 | — | 29.0 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 67.7 | 63.2 | 71.1 | 1.9× | 64.7 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 66.0 | 62.2 | 69.2 | 1.9× | 60.3 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,010 | 925 | 1,062 | — | 1,808 | 10.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 985 | 913 | 1,006 | 1.0× | 1,792 | 10.5 |
| python script | 66 | 0 | 66 | -72% | all files identical | 590 | 565 | 666 | 0.6× | 574 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,248 | 4,191 | 4,348 | 4.2× | 1,672 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 1,921 | 1,707 | 2,001 | 1.9× | 1,819 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 356 | 221 | 407 | — | 643 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,388 | 1,119 | 1,422 | 1.4× | 1,650 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 67.2 | 64.2 | 69.9 | — | 116 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 50.8 | 46.9 | 52.3 | 0.8× | 75.9 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 90.3 | 82.1 | 175 | — | 181 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 64.8 | 62.1 | 66.3 | 0.7× | 62.5 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 59.1 | 55.9 | 62.8 | — | 78.1 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 41.3 | 38.6 | 41.7 | 0.7× | 35.7 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 59.8 | 56.4 | 81.0 | — | 46.9 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 36.4 | 34.0 | 37.0 | — | 26.8 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 105 | 83.2 | 193 | — | 107 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 156 | 140 | 219 | — | 98.2 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 56.4 | 55.4 | 58.0 | — | 69.2 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 39.2 | 36.4 | 40.5 | — | 35.7 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 115 | 93.0 | 131 | — | 96.0 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 154 | 125 | 234 | — | 147 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 64697?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 31.0 | 30.0 | 32.3 | — | 24.6 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,087 | 1,069 | 1,110 | — | 685 | 129.4 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 50.7 | 48.0 | 51.9 | — | 58.0 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 187 | 181 | 196 | — | 64.7 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,305 | 1,288 | 1,351 | 7.0× | 777 | 129.0 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 42 | 51 | — | 200 OK | 47.5 | 32.1 | 49.9 | — | 13.4 | 1.3 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 178 | 140 | 214 | — | 147 | 14.2 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 99.8 | 81.3 | 180 | — | 71.4 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 820 | 792 | 850 | — | 6.7 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,301 | 833 | 1,314 | — | 250 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 925 | 795 | 1,011 | — | 440 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,338 | 1,324 | 1,339 | — | 107 | 12.4 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,242 | 1,226 | 1,261 | — | 116 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 146 | 188 | — | 4/4 PNGs | 1,041 | 964 | 1,080 | — | 2,375 | 117.8 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,945 | 1,906 | 1,999 | — | 4,166 | 130.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 655 | 620 | 732 | — | 1,862 | 91.1 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,147 | 1,133 | 1,193 | — | 2,431 | 106.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
