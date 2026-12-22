# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.34; commit: 98ef765; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 11.0 | 10.3 |
| rg --version | 8.8 | 8.4 |
| git --version | 23.7 | 22.8 |
| python -c pass | 28.4 | 26.9 |
| node -e 0 | 41.5 | 40.0 |
| bash -c : | 25.0 | 19.2 |
| powershell -NoProfile -c 0 | 193 | 188 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 396 | 121 | 435 | — | 78.1 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 407 | 106 | 438 | 1.0× | 80.4 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 498 | 485 | 507 | — | 163 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 648 | 344 | 665 | — | 306 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 13.3 | 11.9 | 14.2 | — | 4.5 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 43.8 | 42.2 | 47.0 | — | 35.7 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 32.4 | 30.2 | 35.0 | 2.4× | 22.3 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 13.9 | 13.3 | 15.0 | — | 6.7 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 40.4 | 38.6 | 41.9 | — | 35.7 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 54.4 | 48.9 | 55.7 | 3.9× | 44.6 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 32.0 | 31.2 | 32.1 | 2.3× | 26.8 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.9s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 19.7 | 18.7 | 349 | — | 22.3 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.4 | 18.4 | 351 | — | 24.6 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 19.4 | 16.5 | 24.1 | 1.0× | 6.7 | 2.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 30.8 | 29.9 | 365 | 1.6× | 69.2 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 39.2 | 37.0 | 343 | — | 31.2 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 36.9 | 35.5 | 328 | 1.9× | 29.0 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 12.6 | 10.4 | 13.2 | — | 8.9 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.9 | 10.6 | 12.4 | — | 2.2 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 16.5 | 15.4 | 16.9 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 16.2 | 15.0 | 17.0 | — | 8.9 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 12.6 | 10.7 | 13.2 | — | 4.5 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 12.0 | 11.2 | 12.7 | — | 2.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 11.2 | 9.7 | 11.4 | 0.9× | 6.7 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 11.4 | 9.0 | 13.8 | 1.0× | 15.6 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 15.1 | 13.5 | 15.9 | 1.3× | 11.2 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 33.5 | 32.2 | 34.5 | 2.8× | 29.0 | 6.2 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.9 | 10.4 | 11.4 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.0 | 9.5 | 12.7 | 1.0× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 34.0 | 30.7 | 34.4 | 3.1× | 31.2 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 47.0 | 44.2 | 48.1 | 4.3× | 35.7 | 19.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 11.8 | 10.5 | 12.4 | — | 2.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 35.3 | 33.6 | 35.8 | 3.0× | 31.2 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 45.4 | 44.7 | 48.3 | 3.9× | 44.6 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 22.4 | 21.9 | 23.9 | — | 17.9 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 38.6 | 37.0 | 38.8 | 1.7× | 29.0 | 7.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 45.9 | 44.5 | 46.9 | 2.0× | 40.2 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 11.1 | 10.8 | 11.3 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 13.3 | 12.6 | 15.1 | 1.2× | 4.5 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 32.0 | 31.4 | 34.6 | 2.9× | 22.3 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 11.7 | 10.6 | 12.2 | — | 2.2 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 26.3 | 25.2 | 26.6 | 2.3× | 17.9 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 32.6 | 32.1 | 34.0 | 2.8× | 33.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 47.8 | 44.1 | 52.5 | — | 46.9 | 3.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 46.3 | 44.5 | 47.3 | 1.0× | 109 | 3.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 60.0 | 56.5 | 61.3 | 1.3× | 51.3 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 110 | 108 | 115 | 2.3× | 80.4 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 150 | 123 | 426 | 3.1× | 272 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 90.3 | 84.1 | 628 | — | 190 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 134 | 123 | 139 | 2.8× | 165 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 46.0 | 43.3 | 46.9 | — | 42.4 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 44.2 | 41.3 | 46.7 | 1.0× | 42.4 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 33.8 | 32.3 | 35.7 | 0.7× | 26.8 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 52.6 | 46.3 | 334 | — | 116 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 35.9 | 33.5 | 36.2 | 0.7× | 31.2 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.1 | 37.6 | 48.8 | — | 40.2 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 310 | 40.3 | 329 | 7.5× | 71.4 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.4 | 25.7 | 304 | 0.7× | 31.2 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 40.9 | 38.2 | 325 | — | 116 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 26.3 | 25.5 | 27.1 | — | 13.4 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 84.3 | 60.9 | 86.0 | — | 89.3 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 62.2 | 59.0 | 349 | — | 194 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 41.5 | 37.6 | 43.8 | — | 71.4 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 27.6 | 25.4 | 28.2 | — | 22.3 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 67.3 | 58.8 | 356 | — | 163 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 63.3 | 60.3 | 94.3 | — | 129 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 10.9s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 332 | 50.6 | 519 | — | 259 | 3.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 41.5 | 39.5 | 43.5 | — | 261 | 4.1 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 44.7 | 39.2 | 295 | 1.1× | 254 | 3.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 360 | 79.7 | 361 | 8.7× | 478 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 402 | 391 | 702 | — | 379 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 676 | 378 | 757 | 16.3× | 379 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.3 | 11.7 | 13.9 | — | 13.4 | 2.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.6 | 11.3 | 13.0 | — | 11.2 | 2.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 15.1 | 14.8 | 16.7 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 15.3 | 14.7 | 16.0 | — | 8.9 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 11.6 | 11.0 | 12.3 | — | 2.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.2 | 12.5 | 13.4 | — | 0.0 | 2.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 13.1 | 11.1 | 14.9 | 1.0× | 8.9 | 2.1 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 12.9 | 12.6 | 13.3 | 1.0× | 4.5 | 2.2 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 16.3 | 15.3 | 17.4 | 1.2× | 8.9 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 34.2 | 31.5 | 35.4 | 2.6× | 29.0 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.7 | 9.9 | 11.8 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.5 | 11.2 | 11.8 | 1.1× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 35.7 | 32.5 | 37.1 | 3.4× | 31.2 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 49.4 | 43.4 | 57.6 | 4.6× | 37.9 | 19.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 13.3 | 12.7 | 14.4 | — | 8.9 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 35.7 | 34.8 | 38.1 | 2.7× | 31.2 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 48.0 | 45.0 | 49.3 | 3.6× | 46.9 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 28.2 | 26.9 | 28.6 | — | 31.2 | 4.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 46.0 | 43.6 | 46.9 | 1.6× | 44.6 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 53.5 | 52.8 | 54.7 | 1.9× | 46.9 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 11.2 | 10.1 | 11.9 | — | 8.9 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 13.2 | 11.9 | 13.8 | 1.2× | 4.5 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 31.4 | 30.8 | 32.8 | 2.8× | 26.8 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 26.3 | 24.8 | 28.0 | — | 17.9 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 47.6 | 44.5 | 49.2 | 1.8× | 31.2 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 48.1 | 44.6 | 50.9 | 1.8× | 42.4 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 669 | 514 | 961 | — | 1,297 | 7.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 643 | 537 | 830 | 1.0× | 1,536 | 7.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 495 | 432 | 545 | 0.7× | 471 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,886 | 1,356 | 3,996 | 2.8× | 1,183 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,359 | 1,276 | 1,461 | 2.0× | 1,295 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 194 | 176 | 447 | — | 558 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,239 | 958 | 2,953 | 1.9× | 1,527 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 44.6 | 43.5 | 47.0 | — | 78.1 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 45.1 | 42.4 | 46.3 | 1.0× | 49.1 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 35.5 | 33.5 | 35.9 | 0.8× | 67.0 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 62.9 | 59.0 | 66.1 | — | 138 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 46.4 | 45.5 | 46.6 | 0.7× | 35.7 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 40.9 | 34.7 | 322 | — | 107 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 38.6 | 34.4 | 41.9 | 0.9× | 31.2 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 25.4 | 24.4 | 27.3 | 0.6× | 22.3 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 46.6 | 41.4 | 47.0 | — | 37.9 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 30.0 | 26.2 | 300 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 96.9 | 86.8 | 123 | — | 118 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 140 | 139 | 421 | — | 152 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 46.0 | 41.6 | 260 | — | 37.9 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 27.4 | 26.1 | 29.4 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 97.9 | 80.6 | 101 | — | 158 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 140 | 109 | 144 | — | 73.7 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 58472?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 31.3 | 27.1 | 32.6 | — | 22.3 | 2.2 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 1,192 | 1,111 | 1,405 | — | 674 | 127.3 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 44.6 | 43.3 | 205 | — | 51.3 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 179 | 166 | 218 | — | 55.8 | 2.2 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,265 | 1,206 | 1,433 | 7.0× | 650 | 127.3 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 45.6 | 34.4 | 65.6 | — | 4.5 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 134 | 93.9 | 151 | — | 98.2 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 79.4 | 65.6 | 93.9 | — | 55.8 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 777 | 764 | 791 | — | 15.6 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,196 | 878 | 1,320 | — | 275 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 887 | 777 | 1,020 | — | 337 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,308 | 1,295 | 1,318 | — | 87.1 | 12.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,216 | 891 | 1,226 | — | 82.6 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 1,030 | 768 | 1,131 | — | 2,334 | 119.4 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,699 | 1,426 | 1,918 | — | 3,794 | 128.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 657 | 413 | 997 | — | 1,634 | 43.4 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,855 | 914 | 2,025 | — | 3,047 | 106.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
