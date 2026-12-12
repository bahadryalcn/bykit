# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.22; commit: c77e3d8 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.8 | 8.9 |
| rg --version | 7.8 | 6.7 |
| git --version | 25.4 | 22.6 |
| python -c pass | 28.9 | 26.4 |
| node -e 0 | 41.5 | 38.2 |
| bash -c : | 19.4 | 17.4 |
| powershell -NoProfile -c 0 | 194 | 183 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 135 | 122 | 175 | — | 62.5 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 135 | 124 | 147 | 1.0× | 84.8 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 247 | 230 | 320 | — | 217 | 5.8 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 385 | 345 | 389 | — | 315 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 17.1 | 15.4 | 18.6 | — | 4.5 | 1.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 56.4 | 54.1 | 61.7 | — | 58.0 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 37.2 | 34.6 | 38.8 | 2.2× | 31.2 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 17.7 | 15.9 | 18.8 | — | 4.5 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 47.3 | 45.9 | 61.0 | — | 49.1 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 67.1 | 60.4 | 72.2 | 3.8× | 64.7 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 39.2 | 35.9 | 39.5 | 2.2× | 33.5 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.6 | 16.9 | 20.6 | — | 33.5 | 2.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 18.3 | 17.0 | 20.3 | — | 31.2 | 3.2 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 16.4 | 15.0 | 17.9 | 0.9× | 49.1 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 33.7 | 25.6 | 77.4 | 1.8× | 29.0 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 38.1 | 35.9 | 38.7 | — | 31.2 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 38.4 | 35.8 | 41.4 | 2.1× | 44.6 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 17.5 | 16.3 | 21.1 | — | 11.2 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 17.3 | 15.8 | 18.2 | — | 11.2 | 4.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 15.3 | 13.5 | 15.7 | — | 6.7 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 16.6 | 14.5 | 61.8 | — | 8.9 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.8 | 9.1 | 10.5 | — | 6.7 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 19.5 | 16.9 | 71.1 | — | 13.4 | 4.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 19.5 | 17.8 | 20.4 | 1.0× | 15.6 | 4.7 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 16.5 | 15.3 | 17.0 | 0.8× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 43.1 | 38.8 | 95.4 | 2.2× | 35.7 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 12.1 | 8.5 | 16.8 | — | 6.7 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 15.1 | 11.3 | 16.4 | 1.3× | 8.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 47.1 | 40.2 | 59.4 | 3.9× | 42.4 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.8 | 45.8 | 69.4 | 5.0× | 49.1 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 12.7 | 9.9 | 16.4 | — | 6.7 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 58.2 | 40.5 | 63.8 | 4.6× | 58.0 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 63.3 | 50.3 | 65.5 | 5.0× | 49.1 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 51.9 | 40.0 | 52.9 | — | 44.6 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 74.2 | 55.9 | 78.3 | 1.4× | 62.5 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 76.9 | 61.2 | 79.6 | 1.5× | 60.3 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 18.1 | 15.1 | 20.9 | — | 13.4 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 23.7 | 19.5 | 26.8 | 1.3× | 15.6 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 60.2 | 50.9 | 70.0 | 3.3× | 53.6 | 6.1 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 18.3 | 14.3 | 20.7 | — | 13.4 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 48.3 | 40.7 | 60.5 | 2.6× | 26.8 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 69.9 | 63.9 | 73.0 | 3.8× | 62.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 120 | 113 | 150 | — | 161 | 2.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 128 | 110 | 131 | 1.1× | 96.0 | 3.1 |
| python script | 66 | 0 | 66 | -71% | all files identical | 95.9 | 75.4 | 107 | 0.8× | 87.1 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 275 | 240 | 332 | 2.3× | 143 | 7.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 183 | 157 | 189 | 1.5× | 183 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 190 | 82.5 | 228 | — | 181 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 163 | 147 | 324 | 1.4× | 210 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 59.6 | 57.2 | 108 | — | 55.8 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 44.1 | 42.5 | 52.3 | 0.7× | 40.2 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 76.5 | 60.3 | 92.5 | — | 100 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 48.8 | 40.1 | 75.3 | 0.6× | 40.2 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 48.3 | 40.3 | 89.2 | — | 84.8 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.9 | 30.1 | 73.9 | 0.7× | 31.2 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 46.3 | 39.7 | 66.3 | — | 58.0 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 31.7 | 27.9 | 63.8 | — | 26.8 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 81.2 | 55.5 | 118 | — | 98.2 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 85.3 | 77.2 | 91.7 | — | 82.6 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 44.5 | 40.2 | 53.0 | — | 35.7 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 29.1 | 27.5 | 33.7 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 86.1 | 65.4 | 132 | — | 103 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 69.6 | 61.6 | 107 | — | 89.3 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 23.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 55.2 | 50.6 | 58.8 | — | 288 | 5.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 52.6 | 45.7 | 63.3 | — | 393 | 5.9 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 47.4 | 44.5 | 53.0 | 0.9× | 348 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 105 | 89.1 | 137 | 2.0× | 525 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 477 | 455 | 506 | — | 467 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 468 | 425 | 495 | 8.9× | 462 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 21.2 | 18.8 | 22.3 | — | 13.4 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 19.9 | 17.8 | 24.2 | — | 22.3 | 5.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 17.3 | 15.9 | 18.7 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 17.2 | 15.4 | 19.4 | — | 8.9 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 11.8 | 9.5 | 12.7 | — | 4.5 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 19.4 | 18.4 | 20.1 | — | 17.9 | 5.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 19.2 | 18.1 | 21.1 | 1.0× | 22.3 | 5.1 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 17.4 | 15.4 | 18.2 | 0.9× | 15.6 | 5.9 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 40.3 | 35.8 | 42.9 | 2.1× | 35.7 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.3 | 9.6 | 11.5 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 10.8 | 9.8 | 11.7 | 1.0× | 8.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 39.1 | 36.2 | 40.3 | 3.8× | 33.5 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 46.7 | 43.8 | 51.7 | 4.5× | 42.4 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 13.2 | 11.3 | 13.6 | — | 6.7 | 3.1 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 39.3 | 37.1 | 41.8 | 3.0× | 33.5 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 52.0 | 46.9 | 56.5 | 3.9× | 49.1 | 20.6 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 40.8 | 38.0 | 48.3 | — | 35.7 | 7.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 51.7 | 48.7 | 55.3 | 1.3× | 44.6 | 8.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 55.6 | 53.7 | 57.6 | 1.4× | 53.6 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 10.7 | 8.9 | 11.2 | — | 15.6 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 11.5 | 11.2 | 12.6 | 1.1× | 4.5 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 37.0 | 35.3 | 38.6 | 3.5× | 31.2 | 6.1 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 26.8 | 24.9 | 28.5 | — | 20.1 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 47.2 | 45.6 | 51.9 | 1.8× | 49.1 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 53.4 | 50.8 | 55.9 | 2.0× | 51.3 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,875 | 1,658 | 2,047 | — | 1,917 | 10.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 1,698 | 1,537 | 1,755 | 0.9× | 1,835 | 10.4 |
| python script | 66 | 0 | 66 | -72% | all files identical | 599 | 523 | 613 | 0.3× | 578 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,255 | 3,804 | 4,286 | 2.3× | 1,645 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 1,762 | 1,665 | 2,056 | 0.9× | 1,752 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 246 | 213 | 250 | — | 576 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,443 | 1,186 | 1,883 | 0.8× | 1,676 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 66.0 | 58.6 | 71.8 | — | 96.0 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 53.2 | 48.7 | 54.3 | 0.8× | 105 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 86.8 | 82.1 | 98.1 | — | 201 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 71.5 | 59.7 | 74.1 | 0.8× | 84.8 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 47.9 | 44.8 | 48.5 | — | 69.2 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 32.4 | 30.0 | 32.8 | 0.7× | 22.3 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 53.7 | 50.2 | 54.4 | — | 49.1 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 37.2 | 34.8 | 47.0 | — | 33.5 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 105 | 83.4 | 125 | — | 96.0 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 155 | 139 | 168 | — | 100 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 58.4 | 49.5 | 63.3 | — | 44.6 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 39.4 | 36.0 | 41.9 | — | 35.7 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 107 | 96.8 | 132 | — | 103 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 155 | 141 | 158 | — | 93.8 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 51627?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 30.8 | 29.8 | 35.6 | — | 31.2 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,297 | 1,153 | 1,388 | — | 786 | 102.7 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 48.1 | 40.4 | 50.3 | — | 53.6 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 181 | 166 | 183 | — | 67.0 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,352 | 1,315 | 1,393 | 7.5× | 714 | 102.1 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 44.7 | 33.5 | 64.2 | — | 13.4 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 150 | 128 | 169 | — | 134 | 14.0 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 93.4 | 69.3 | 109 | — | 75.9 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 848 | 790 | 859 | — | 13.4 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,164 | 1,137 | 1,216 | — | 154 | 6.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 842 | 810 | 876 | — | 299 | 6.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,331 | 1,319 | 1,350 | — | 125 | 12.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,228 | 1,211 | 1,238 | — | 112 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 778 | 753 | 800 | — | 2,191 | 118.8 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,577 | 1,501 | 1,589 | — | 3,484 | 129.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 656 | 545 | 664 | — | 1,769 | 89.6 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,084 | 924 | 1,110 | — | 2,175 | 107.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
