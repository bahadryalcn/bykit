# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 8.4 | 6.5 |
| rg --version | 5.7 | 5.5 |
| git --version | 27.0 | 26.0 |
| python -c pass | 20.8 | 19.4 |
| node -e 0 | 32.7 | 32.3 |
| bash -c : | 15.4 | 14.7 |
| powershell -NoProfile -c 0 | 149 | 143 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 74.5 | 72.0 | 76.7 | — | 37.9 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 72.8 | 67.7 | 75.0 | 1.0× | 46.9 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 170 | 160 | 174 | — | 134 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 299 | 294 | 308 | — | 272 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 9.7 | 9.2 | 10.5 | — | 4.5 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 37.2 | 36.3 | 38.1 | — | 33.5 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 26.1 | 24.8 | 27.7 | 2.7× | 22.3 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 10.4 | 9.9 | 10.9 | — | 8.9 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 32.4 | 30.8 | 33.6 | — | 29.0 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 42.7 | 41.9 | 43.6 | 4.1× | 42.4 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 25.7 | 24.4 | 25.8 | 2.5× | 17.9 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 14.1 | 11.9 | 14.2 | — | 17.9 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 13.8 | 12.2 | 15.4 | — | 13.4 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 14.5 | 12.9 | 14.7 | 1.0× | 6.7 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 32.2 | 31.4 | 33.8 | 2.3× | 49.1 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 29.2 | 27.7 | 32.2 | — | 22.3 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 29.5 | 27.9 | 31.0 | 2.1× | 26.8 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 8.2 | 7.2 | 8.4 | — | 0.0 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.2 | 7.0 | 7.9 | — | 0.0 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 11.3 | 11.1 | 11.4 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 10.7 | 10.2 | 11.0 | — | 13.4 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 7.0 | 6.8 | 7.6 | — | 2.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 8.4 | 7.8 | 9.5 | — | 2.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 7.9 | 7.0 | 8.2 | 0.9× | 6.7 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 7.9 | 7.5 | 8.2 | 0.9× | 4.5 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 11.2 | 10.9 | 11.7 | 1.3× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 25.7 | 25.0 | 27.3 | 3.1× | 26.8 | 6.2 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.9 | 7.0 | 8.6 | — | 2.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 7.8 | 7.1 | 8.5 | 1.0× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 26.4 | 25.8 | 26.8 | 3.4× | 24.6 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 37.2 | 35.2 | 37.7 | 4.7× | 40.2 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.5 | 7.2 | 9.6 | — | 4.5 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 29.4 | 28.4 | 32.4 | 3.5× | 22.3 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 39.8 | 36.3 | 46.0 | 4.7× | 37.9 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.6 | 18.0 | 19.3 | — | 33.5 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 32.4 | 29.6 | 35.8 | 1.7× | 24.6 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 38.4 | 35.7 | 42.9 | 2.1× | 33.5 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 7.8 | 7.0 | 8.5 | — | 2.2 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 9.3 | 8.3 | 11.5 | 1.2× | 13.4 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 25.8 | 24.8 | 27.7 | 3.3× | 20.1 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 7.9 | 6.8 | 8.4 | — | 6.7 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 19.8 | 17.5 | 22.4 | 2.5× | 11.2 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 26.9 | 25.3 | 29.5 | 3.4× | 20.1 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 42.7 | 41.0 | 43.3 | — | 64.7 | 3.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 42.4 | 39.2 | 44.2 | 1.0× | 64.7 | 3.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 54.6 | 52.2 | 59.1 | 1.3× | 49.1 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 103 | 99.0 | 107 | 2.4× | 71.4 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 114 | 109 | 116 | 2.7× | 154 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 80.3 | 76.1 | 80.9 | — | 80.4 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 113 | 109 | 282 | 2.6× | 179 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 38.9 | 37.9 | 41.6 | — | 33.5 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 39.9 | 37.3 | 42.5 | 1.0× | 33.5 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 36.5 | 35.5 | 40.0 | 0.9× | 26.8 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 43.2 | 40.9 | 45.3 | — | 64.7 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 38.3 | 36.2 | 40.1 | 0.9× | 33.5 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 36.3 | 33.4 | 37.8 | — | 33.5 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 34.7 | 34.0 | 38.3 | 1.0× | 35.7 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 37.5 | 31.6 | 185 | 1.0× | 53.6 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 35.6 | 34.2 | 38.6 | — | 33.5 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 23.5 | 22.9 | 24.2 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 73.6 | 57.5 | 78.1 | — | 62.5 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 78.6 | 52.0 | 219 | — | 91.5 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 34.3 | 32.0 | 35.7 | — | 42.4 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 22.0 | 21.1 | 23.4 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 69.0 | 46.6 | 76.1 | — | 75.9 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 53.4 | 45.9 | 75.2 | — | 62.5 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 8.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 44.2 | 41.5 | 48.3 | — | 183 | 4.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 36.1 | 34.6 | 37.2 | — | 234 | 3.5 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 40.2 | 35.1 | 43.2 | 1.1× | 228 | 4.1 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 83.6 | 79.5 | 86.5 | 2.3× | 359 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 411 | 393 | 415 | — | 391 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 382 | 365 | 387 | 10.6× | 371 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 8.7 | 8.1 | 9.2 | — | 6.7 | 2.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 9.0 | 8.2 | 9.2 | — | 4.5 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 11.4 | 10.7 | 12.8 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 11.4 | 10.6 | 12.3 | — | 6.7 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 7.5 | 7.4 | 7.7 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 9.5 | 8.5 | 9.9 | — | 11.2 | 2.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 9.4 | 8.3 | 9.5 | 1.0× | 2.2 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 8.9 | 8.4 | 10.0 | 0.9× | 4.5 | 2.1 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 12.0 | 11.5 | 13.5 | 1.3× | 6.7 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 27.1 | 26.2 | 28.2 | 2.9× | 31.2 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.8 | 7.5 | 8.2 | — | 2.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 7.8 | 7.6 | 8.9 | 1.0× | 8.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 27.0 | 26.3 | 28.1 | 3.5× | 17.9 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 37.6 | 36.3 | 42.9 | 4.8× | 42.4 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 10.5 | 10.2 | 10.8 | — | 2.2 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 31.2 | 29.0 | 33.0 | 3.0× | 26.8 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 41.5 | 39.8 | 44.3 | 4.0× | 40.2 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 25.5 | 24.0 | 26.1 | — | 33.5 | 4.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 40.7 | 38.7 | 46.7 | 1.6× | 31.2 | 8.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.2 | 46.5 | 48.8 | 1.9× | 35.7 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.2 | 7.1 | 8.4 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 10.0 | 8.9 | 10.5 | 1.2× | 6.7 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 27.2 | 25.5 | 28.3 | 3.3× | 24.6 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 22.0 | 20.6 | 23.2 | — | 26.8 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 40.4 | 37.9 | 41.6 | 1.8× | 24.6 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 40.6 | 39.7 | 42.5 | 1.8× | 33.5 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 518 | 500 | 579 | — | 1,174 | 7.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 513 | 494 | 526 | 1.0× | 1,127 | 7.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 414 | 407 | 419 | 0.8× | 406 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,317 | 1,279 | 1,319 | 2.5× | 940 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,206 | 1,180 | 1,220 | 2.3× | 1,210 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 175 | 157 | 313 | — | 373 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 922 | 884 | 1,047 | 1.8× | 1,136 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 40.8 | 39.6 | 42.9 | — | 107 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 40.6 | 38.9 | 42.1 | 1.0× | 60.3 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 40.4 | 37.2 | 40.7 | 1.0× | 46.9 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 59.0 | 57.9 | 60.1 | — | 112 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 51.1 | 49.3 | 53.6 | 0.9× | 55.8 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 33.3 | 31.3 | 33.4 | — | 29.0 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 31.9 | 30.7 | 34.1 | 1.0× | 51.3 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 30.4 | 29.5 | 31.8 | 0.9× | 22.3 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 56.1 | 54.9 | 57.0 | — | 51.3 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 34.1 | 32.7 | 35.0 | — | 37.9 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 69.4 | 62.9 | 73.0 | — | 105 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 62.8 | 60.2 | 69.9 | — | 91.5 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 54.7 | 53.1 | 57.0 | — | 51.3 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 33.8 | 32.1 | 35.7 | — | 29.0 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 69.4 | 58.3 | 70.7 | — | 87.1 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 64.3 | 61.5 | 67.7 | — | 80.4 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 64468?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 17.2 | 16.3 | 18.0 | — | 13.4 | 1.9 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 1,091 | 1,085 | 1,098 | — | 578 | 114.8 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 32.2 | 30.8 | 34.5 | — | 26.8 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 150 | 140 | 260 | — | 31.2 | 2.0 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,198 | 1,182 | 1,229 | 8.0× | 574 | 114.3 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 48.1 | 32.9 | 53.0 | — | 2.2 | 1.2 |
| python -m http.server | 11 | 65 | 76 | — | 200 OK | 112 | 86.5 | 126 | — | 80.4 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 81.3 | 65.8 | 82.1 | — | 44.6 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 775 | 765 | 788 | — | 44.6 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,138 | 760 | 1,303 | — | 163 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 881 | 756 | 891 | — | 283 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,302 | 1,284 | 1,311 | — | 75.9 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,192 | 1,184 | 1,209 | — | 62.5 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 672 | 665 | 686 | — | 1,922 | 117.9 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,475 | 1,287 | 1,490 | — | 3,712 | 129.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 351 | 340 | 437 | — | 1,300 | 43.4 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 759 | 751 | 772 | — | 2,297 | 106.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
