# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.23; commit: 24d7070 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 11.0 | 10.4 |
| rg --version | 9.3 | 8.5 |
| git --version | 31.3 | 29.6 |
| python -c pass | 34.8 | 32.6 |
| node -e 0 | 46.8 | 42.2 |
| bash -c : | 23.3 | 21.6 |
| powershell -NoProfile -c 0 | 221 | 200 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 157 | 150 | 160 | — | 91.5 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 154 | 148 | 166 | 1.0× | 91.5 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 278 | 277 | 285 | — | 263 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 408 | 401 | 412 | — | 346 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 19.3 | 18.7 | 21.3 | — | 8.9 | 1.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 63.1 | 57.3 | 63.5 | — | 62.5 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 43.9 | 41.4 | 44.0 | 2.3× | 35.7 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 20.1 | 19.3 | 20.2 | — | 20.1 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 56.4 | 53.7 | 57.1 | — | 46.9 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 77.3 | 71.8 | 77.7 | 3.8× | 78.1 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 47.4 | 44.8 | 48.2 | 2.4× | 40.2 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.6s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 22.3 | 21.1 | 23.4 | — | 29.0 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 20.6 | 17.8 | 21.7 | — | 35.7 | 3.5 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.7 | 17.6 | 19.1 | 0.9× | 17.9 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 37.0 | 36.0 | 37.7 | 1.8× | 46.9 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 45.3 | 40.4 | 47.1 | — | 42.4 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 44.0 | 40.2 | 48.0 | 2.1× | 35.7 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 19.8 | 19.2 | 20.0 | — | 15.6 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 20.2 | 18.0 | 20.3 | — | 17.9 | 4.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 17.1 | 16.6 | 19.2 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 18.0 | 17.3 | 20.0 | — | 13.4 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 11.6 | 10.7 | 12.3 | — | 8.9 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 20.1 | 18.8 | 21.4 | — | 13.4 | 4.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 20.8 | 19.6 | 21.2 | 1.0× | 13.4 | 4.8 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 17.2 | 16.2 | 18.6 | 0.9× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 45.5 | 43.6 | 49.7 | 2.3× | 37.9 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.2 | 10.0 | 12.1 | — | 2.2 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.5 | 10.5 | 12.1 | 1.0× | 13.4 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 44.8 | 40.9 | 48.6 | 4.0× | 35.7 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 51.2 | 47.3 | 52.2 | 4.6× | 40.2 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 11.6 | 10.2 | 12.2 | — | 6.7 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 45.5 | 42.0 | 49.7 | 3.9× | 40.2 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 52.2 | 46.6 | 57.0 | 4.5× | 53.6 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 31.7 | 29.4 | 33.4 | — | 24.6 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 51.9 | 48.0 | 55.0 | 1.6× | 44.6 | 7.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 53.7 | 49.6 | 111 | 1.7× | 42.4 | 18.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 11.9 | 10.8 | 13.7 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 15.2 | 14.0 | 16.1 | 1.3× | 17.9 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 45.6 | 44.8 | 51.2 | 3.8× | 44.6 | 6.1 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 12.6 | 11.0 | 13.8 | — | 4.5 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 31.0 | 28.0 | 32.0 | 2.5× | 20.1 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 45.3 | 41.7 | 46.5 | 3.6× | 31.2 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 96.5 | 86.0 | 113 | — | 103 | 3.0 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 96.0 | 80.3 | 155 | 1.0× | 118 | 3.1 |
| python script | 66 | 0 | 66 | -71% | all files identical | 97.1 | 84.9 | 116 | 1.0× | 80.4 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 297 | 262 | 394 | 3.1× | 156 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 273 | 194 | 334 | 2.8× | 254 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 175 | 129 | 186 | — | 143 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 261 | 175 | 359 | 2.7× | 283 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 112 | 94.0 | 121 | — | 69.2 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 79.6 | 72.5 | 89.5 | 0.7× | 55.8 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 131 | 116 | 137 | — | 127 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 81.5 | 68.3 | 111 | 0.6× | 62.5 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 121 | 93.7 | 199 | — | 143 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 72.9 | 59.8 | 80.2 | 0.6× | 51.3 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 91.4 | 83.9 | 101 | — | 67.0 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 61.4 | 49.9 | 66.6 | — | 31.2 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 141 | 135 | 277 | — | 138 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 142 | 123 | 195 | — | 132 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 90.8 | 76.5 | 106 | — | 67.0 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 62.3 | 46.5 | 65.7 | — | 37.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 140 | 112 | 215 | — | 123 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 195 | 130 | 248 | — | 161 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 27.7s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 160 | 125 | 262 | — | 353 | 5.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 183 | 123 | 194 | — | 402 | 5.3 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 119 | 83.7 | 174 | 0.7× | 388 | 3.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 273 | 201 | 296 | 1.5× | 790 | 35.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 953 | 883 | 1,196 | — | 795 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 1,014 | 845 | 1,267 | 5.5× | 770 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 51.1 | 32.8 | 67.8 | — | 15.6 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 38.9 | 34.9 | 60.8 | — | 24.6 | 5.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 29.2 | 22.1 | 100 | — | 8.9 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 62.1 | 39.9 | 159 | — | 20.1 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 33.8 | 14.8 | 54.3 | — | 8.9 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 80.7 | 28.7 | 105 | — | 17.9 | 5.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 33.9 | 27.0 | 35.2 | 0.4× | 22.3 | 5.1 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 36.8 | 24.4 | 139 | 0.5× | 22.3 | 5.9 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 63.0 | 56.1 | 77.7 | 0.8× | 55.8 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 13.7 | 10.2 | 15.5 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 15.8 | 12.1 | 18.9 | 1.2× | 2.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 60.9 | 51.8 | 70.1 | 4.5× | 49.1 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 67.0 | 53.5 | 88.5 | 4.9× | 60.3 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 16.7 | 14.2 | 17.1 | — | 15.6 | 3.1 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 53.6 | 50.2 | 55.5 | 3.2× | 51.3 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.9 | 56.8 | 62.2 | 3.5× | 67.0 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 43.2 | 39.4 | 44.2 | — | 60.3 | 7.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 62.8 | 60.0 | 66.5 | 1.5× | 60.3 | 7.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 67.6 | 63.6 | 69.4 | 1.6× | 60.3 | 26.4 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 12.2 | 11.7 | 12.7 | — | 17.9 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 15.1 | 13.6 | 15.7 | 1.2× | 11.2 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 46.4 | 42.6 | 46.7 | 3.8× | 40.2 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 29.5 | 28.2 | 31.6 | — | 31.2 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 53.4 | 51.9 | 61.0 | 1.8× | 40.2 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 64.0 | 60.1 | 66.3 | 2.2× | 55.8 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,240 | 1,225 | 1,355 | — | 2,114 | 10.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 1,139 | 1,040 | 1,210 | 0.9× | 2,132 | 10.2 |
| python script | 66 | 0 | 66 | -72% | all files identical | 678 | 596 | 713 | 0.5× | 679 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,190 | 4,073 | 4,846 | 3.4× | 1,812 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 1,987 | 1,873 | 2,070 | 1.6× | 1,944 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 283 | 238 | 331 | — | 652 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,543 | 1,435 | 1,625 | 1.2× | 1,806 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 66.5 | 64.2 | 67.9 | — | 93.8 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 52.2 | 49.1 | 57.3 | 0.8× | 125 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 90.9 | 85.5 | 96.2 | — | 232 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 69.0 | 66.4 | 80.0 | 0.8× | 100 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 53.8 | 49.3 | 55.4 | — | 75.9 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 37.3 | 34.1 | 38.6 | 0.7× | 31.2 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 56.5 | 55.9 | 58.1 | — | 49.1 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 37.8 | 34.5 | 38.4 | — | 29.0 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 123 | 100 | 141 | — | 118 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 150 | 140 | 156 | — | 107 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 55.5 | 51.5 | 58.2 | — | 53.6 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 38.8 | 36.7 | 40.8 | — | 33.5 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 95.6 | 87.8 | 141 | — | 147 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 142 | 122 | 153 | — | 152 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 60967?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 28.1 | 24.7 | 32.1 | — | 20.1 | 2.2 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 991 | 974 | 994 | — | 766 | 127.9 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 44.9 | 43.7 | 47.9 | — | 46.9 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 166 | 165 | 172 | — | 53.6 | 2.2 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,085 | 1,068 | 1,115 | 6.5× | 799 | 127.7 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 50.8 | 34.5 | 66.3 | — | 8.9 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 152 | 130 | 192 | — | 138 | 13.8 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 98.4 | 84.1 | 102 | — | 64.7 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 840 | 792 | 852 | — | 8.9 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,239 | 1,196 | 1,247 | — | 205 | 6.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 907 | 807 | 927 | — | 357 | 6.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,337 | 1,329 | 1,385 | — | 114 | 12.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,244 | 1,228 | 1,266 | — | 123 | 12.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 976 | 958 | 1,040 | — | 2,556 | 115.9 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,959 | 1,916 | 1,966 | — | 4,184 | 130.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 673 | 643 | 685 | — | 2,100 | 85.6 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,168 | 1,137 | 1,190 | — | 2,378 | 107.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
