# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.36; commit: 869656d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 12.7 | 11.2 |
| rg --version | 13.4 | 9.6 |
| git --version | 34.0 | 26.7 |
| python -c pass | 33.5 | 29.5 |
| node -e 0 | 48.2 | 46.5 |
| bash -c : | 24.3 | 19.7 |
| powershell -NoProfile -c 0 | 229 | 196 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 99.8 | 97.7 | 102 | — | 53.6 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 100 | 93.3 | 106 | 1.0× | 51.3 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 211 | 197 | 223 | — | 163 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 348 | 332 | 350 | — | 301 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 14.9 | 13.7 | 16.1 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 51.5 | 47.1 | 59.9 | — | 44.6 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 35.7 | 33.8 | 36.7 | 2.4× | 29.0 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 16.2 | 14.8 | 17.0 | — | 8.9 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 45.4 | 40.8 | 45.9 | — | 33.5 | 7.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 59.8 | 55.8 | 60.4 | 3.7× | 46.9 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 36.3 | 31.9 | 37.5 | 2.2× | 31.2 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 19.6 | 16.7 | 20.3 | — | 20.1 | 1.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.6 | 18.8 | 20.3 | — | 11.2 | 1.9 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.5 | 16.7 | 19.3 | 0.9× | 2.2 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 30.4 | 29.6 | 31.9 | 1.5× | 29.0 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 38.5 | 36.8 | 40.8 | — | 29.0 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 37.8 | 35.0 | 38.2 | 1.9× | 33.5 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 13.0 | 12.0 | 13.8 | — | 4.5 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.1 | 11.2 | 13.9 | — | 8.9 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 15.4 | 14.9 | 17.2 | — | 6.7 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 16.6 | 16.0 | 17.6 | — | 8.9 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 12.1 | 11.8 | 13.8 | — | 4.5 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 13.6 | 12.6 | 15.1 | — | 6.7 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 13.1 | 12.5 | 13.5 | 1.0× | 4.5 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 12.7 | 12.4 | 13.8 | 0.9× | 4.5 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 16.4 | 15.8 | 17.7 | 1.2× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 36.7 | 32.9 | 39.0 | 2.7× | 29.0 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.5 | 9.2 | 12.0 | — | 11.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.0 | 9.9 | 12.2 | 1.0× | 0.0 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 35.5 | 31.3 | 39.5 | 3.4× | 26.8 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 45.3 | 41.4 | 55.0 | 4.3× | 44.6 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 12.0 | 10.1 | 12.1 | — | 2.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 33.7 | 31.1 | 39.5 | 2.8× | 29.0 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 43.0 | 41.3 | 45.9 | 3.6× | 33.5 | 19.4 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 21.7 | 20.0 | 22.9 | — | 20.1 | 1.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 37.3 | 35.1 | 40.4 | 1.7× | 31.2 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.3 | 38.8 | 45.7 | 2.0× | 29.0 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 10.7 | 10.3 | 11.6 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 12.1 | 11.3 | 13.6 | 1.1× | 11.2 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 30.3 | 29.5 | 30.9 | 2.8× | 24.6 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 12.6 | 11.2 | 13.8 | — | 4.5 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 27.5 | 26.6 | 28.8 | 2.2× | 11.2 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 33.1 | 31.1 | 34.7 | 2.6× | 26.8 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 47.5 | 42.4 | 48.5 | — | 73.7 | 3.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 46.2 | 42.7 | 49.1 | 1.0× | 84.8 | 3.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 63.7 | 58.3 | 64.7 | 1.3× | 58.0 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 111 | 108 | 117 | 2.3× | 93.8 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 140 | 127 | 153 | 2.9× | 156 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 93.9 | 81.0 | 99.4 | — | 98.2 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 137 | 126 | 141 | 2.9× | 181 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 45.9 | 41.0 | 49.5 | — | 40.2 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 43.7 | 42.4 | 48.9 | 1.0× | 49.1 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 34.3 | 31.3 | 41.9 | 0.7× | 26.8 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 51.4 | 46.7 | 56.3 | — | 73.7 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 34.4 | 30.5 | 37.4 | 0.7× | 29.0 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.8 | 38.2 | 43.1 | — | 37.9 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 39.5 | 36.7 | 43.2 | 0.9× | 29.0 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.1 | 25.9 | 31.8 | 0.7× | 24.6 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 40.8 | 37.2 | 45.0 | — | 40.2 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 26.9 | 24.1 | 27.4 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 86.8 | 73.0 | 88.5 | — | 80.4 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 83.3 | 61.6 | 90.8 | — | 129 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 39.9 | 37.3 | 41.6 | — | 29.0 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 25.5 | 23.9 | 28.1 | — | 15.6 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 76.7 | 61.0 | 85.5 | — | 69.2 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 63.1 | 60.7 | 69.1 | — | 71.4 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 10.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 46.8 | 44.8 | 49.1 | — | 237 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 41.3 | 38.1 | 42.7 | — | 210 | 4.2 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 41.1 | 39.4 | 42.1 | 1.0× | 250 | 4.1 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 79.2 | 76.8 | 81.3 | 1.9× | 458 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 416 | 402 | 418 | — | 400 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 396 | 382 | 403 | 9.6× | 377 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.5 | 10.2 | 12.7 | — | 6.7 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.9 | 10.8 | 12.4 | — | 2.2 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 14.5 | 12.8 | 15.1 | — | 6.7 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 15.1 | 13.6 | 15.6 | — | 8.9 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 11.1 | 9.2 | 11.9 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.5 | 12.5 | 16.0 | — | 13.4 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 12.8 | 11.5 | 14.0 | 1.0× | 11.2 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 12.2 | 10.3 | 13.6 | 0.9× | 4.5 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 15.9 | 13.5 | 16.5 | 1.2× | 8.9 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 32.4 | 29.0 | 33.5 | 2.4× | 29.0 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.5 | 10.8 | 11.8 | — | 0.0 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.1 | 10.1 | 12.2 | 1.0× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 33.5 | 31.7 | 35.7 | 2.9× | 26.8 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 44.5 | 40.5 | 47.4 | 3.9× | 33.5 | 19.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 13.4 | 12.5 | 15.8 | — | 6.7 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 35.0 | 34.4 | 37.3 | 2.6× | 24.6 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 45.0 | 42.0 | 46.1 | 3.4× | 44.6 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 27.9 | 26.4 | 30.0 | — | 35.7 | 4.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 49.7 | 44.0 | 50.4 | 1.8× | 42.4 | 7.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.5 | 49.6 | 53.9 | 1.8× | 51.3 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 11.0 | 9.3 | 11.5 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 12.0 | 10.8 | 13.3 | 1.1× | 4.5 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 29.8 | 28.9 | 31.4 | 2.7× | 24.6 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 26.5 | 24.9 | 28.5 | — | 24.6 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 44.8 | 42.4 | 45.5 | 1.7× | 33.5 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 45.2 | 43.6 | 46.7 | 1.7× | 42.4 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 768 | 565 | 887 | — | 1,295 | 8.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 731 | 586 | 785 | 1.0× | 1,493 | 7.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 517 | 472 | 557 | 0.7× | 487 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,691 | 1,447 | 4,553 | 2.2× | 1,254 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,634 | 1,426 | 1,762 | 2.1× | 1,473 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 247 | 204 | 583 | — | 674 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,153 | 974 | 1,529 | 1.5× | 1,379 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 51.8 | 50.5 | 54.0 | — | 105 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 52.3 | 49.9 | 67.7 | 1.0× | 51.3 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 41.0 | 38.5 | 41.6 | 0.8× | 71.4 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 72.6 | 68.8 | 73.6 | — | 143 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 53.5 | 50.8 | 58.4 | 0.7× | 62.5 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 48.9 | 43.9 | 51.7 | — | 44.6 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 51.3 | 43.8 | 56.7 | 1.0× | 96.0 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 36.0 | 30.3 | 38.8 | 0.7× | 44.6 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 56.1 | 53.0 | 58.6 | — | 42.4 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 35.9 | 31.6 | 42.2 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 113 | 86.2 | 118 | — | 96.0 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 146 | 139 | 157 | — | 91.5 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 49.4 | 46.3 | 58.9 | — | 42.4 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 31.6 | 30.9 | 32.9 | — | 26.8 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 91.3 | 75.6 | 109 | — | 147 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 139 | 134 | 141 | — | 107 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 61927?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 35.5 | 31.2 | 36.5 | — | 31.2 | 2.1 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 829 | 813 | 856 | — | 708 | 124.6 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 42.9 | 41.7 | 44.2 | — | 51.3 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 185 | 180 | 197 | — | 69.2 | 2.1 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 929 | 910 | 964 | 5.0× | 708 | 124.0 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 34.7 | 32.4 | 42.2 | — | 6.7 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 123 | 120 | 129 | — | 98.2 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 78.8 | 76.8 | 80.2 | — | 67.0 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 781 | 771 | 785 | — | 15.6 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,193 | 1,175 | 1,206 | — | 181 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 919 | 779 | 932 | — | 384 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,312 | 1,019 | 1,329 | — | 103 | 12.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,208 | 1,201 | 1,223 | — | 91.5 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 778 | 767 | 798 | — | 2,181 | 119.2 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,610 | 1,537 | 1,912 | — | 4,303 | 128.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 430 | 411 | 448 | — | 1,566 | 44.2 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,052 | 949 | 1,636 | — | 2,853 | 106.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
