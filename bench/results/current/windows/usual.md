# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.29; commit: 773de2b + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 81.2 | 15.0 |
| rg --version | 11.7 | 9.6 |
| git --version | 36.8 | 34.5 |
| python -c pass | 38.2 | 29.8 |
| node -e 0 | 46.5 | 44.3 |
| bash -c : | 24.8 | 22.0 |
| powershell -NoProfile -c 0 | 218 | 201 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 310 | 179 | 337 | — | 103 | 1.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 231 | 178 | 327 | 0.7× | 96.0 | 1.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 277 | 252 | 404 | — | 212 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 407 | 383 | 547 | — | 377 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 28.4 | 24.2 | 29.0 | — | 13.4 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 59.8 | 56.1 | 62.9 | — | 46.9 | 7.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 40.1 | 38.7 | 42.9 | 1.4× | 31.2 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 26.1 | 24.3 | 29.4 | — | 6.7 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 49.6 | 44.9 | 51.1 | — | 46.9 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 59.9 | 57.8 | 63.9 | 2.3× | 58.0 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 40.0 | 37.7 | 40.5 | 1.5× | 42.4 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 24.8 | 23.7 | 26.7 | — | 31.2 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 23.8 | 21.9 | 25.2 | — | 22.3 | 1.9 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 25.3 | 20.1 | 147 | 1.1× | 26.8 | 3.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 41.4 | 40.6 | 45.2 | 1.7× | 71.4 | 4.9 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 44.4 | 43.3 | 46.3 | — | 40.2 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 48.1 | 40.4 | 48.8 | 2.0× | 33.5 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 17.5 | 16.6 | 17.7 | — | 11.2 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 19.3 | 16.0 | 22.3 | — | 13.4 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 23.0 | 21.7 | 23.4 | — | 13.4 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 23.8 | 20.8 | 170 | — | 15.6 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 16.2 | 14.4 | 16.8 | — | 6.7 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 17.3 | 16.4 | 18.0 | — | 11.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 17.5 | 15.8 | 18.6 | 1.0× | 13.4 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 17.4 | 15.4 | 20.6 | 1.0× | 13.4 | 1.8 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 22.7 | 20.2 | 27.1 | 1.3× | 13.4 | 6.0 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 42.7 | 39.2 | 44.0 | 2.5× | 37.9 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 23.0 | 14.5 | 131 | — | 4.5 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 22.7 | 16.2 | 28.3 | 1.0× | 6.7 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 55.0 | 46.9 | 64.8 | 2.4× | 44.6 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 69.0 | 57.6 | 82.5 | 3.0× | 69.2 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 17.8 | 16.0 | 18.5 | — | 6.7 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 48.1 | 41.7 | 54.1 | 2.7× | 33.5 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 62.2 | 60.1 | 71.7 | 3.5× | 46.9 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 37.2 | 34.4 | 39.8 | — | 42.4 | 1.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 50.7 | 46.7 | 57.0 | 1.4× | 44.6 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 57.7 | 55.5 | 61.8 | 1.6× | 49.1 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 18.8 | 16.6 | 20.6 | — | 15.6 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 21.3 | 20.3 | 26.2 | 1.1× | 13.4 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 42.5 | 40.1 | 47.2 | 2.3× | 42.4 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 17.2 | 15.8 | 18.8 | — | 8.9 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 42.3 | 40.0 | 45.9 | 2.5× | 22.3 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 44.4 | 40.2 | 46.0 | 2.6× | 33.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 79.9 | 74.5 | 89.2 | — | 75.9 | 3.5 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 80.4 | 74.8 | 84.7 | 1.0× | 152 | 3.4 |
| python script | 66 | 0 | 66 | +230% | all files identical | 78.0 | 72.9 | 83.0 | 1.0× | 71.4 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 272 | 245 | 279 | 3.4× | 118 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 183 | 157 | 326 | 2.3× | 232 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 113 | 108 | 122 | — | 154 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 170 | 165 | 180 | 2.1× | 205 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 76.2 | 67.6 | 246 | — | 84.8 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 72.0 | 60.5 | 74.9 | 0.9× | 64.7 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 53.2 | 45.5 | 61.0 | 0.7× | 44.6 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 77.9 | 75.7 | 82.3 | — | 109 | 2.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 54.4 | 50.4 | 57.0 | 0.7× | 62.5 | 2.3 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 59.6 | 53.6 | 60.3 | — | 46.9 | 3.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 57.7 | 54.9 | 60.6 | 1.0× | 49.1 | 3.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 39.6 | 38.9 | 42.9 | 0.7× | 37.9 | 3.3 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 57.6 | 53.7 | 59.6 | — | 53.6 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 37.1 | 34.9 | 44.2 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 108 | 83.7 | 109 | — | 114 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 107 | 78.9 | 249 | — | 152 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 60.0 | 56.3 | 62.0 | — | 40.2 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 35.7 | 33.0 | 37.5 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 96.3 | 84.4 | 114 | — | 100 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 105 | 78.7 | 107 | — | 134 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 27.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 64.2 | 55.3 | 77.0 | — | 346 | 4.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 57.5 | 48.9 | 171 | — | 328 | 3.8 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 57.4 | 50.5 | 61.1 | 1.0× | 321 | 3.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 102 | 98.4 | 121 | 1.8× | 623 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 535 | 461 | 641 | — | 478 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 501 | 442 | 516 | 8.7× | 458 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 22.6 | 20.0 | 24.3 | — | 22.3 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 21.6 | 19.8 | 27.2 | — | 13.4 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 26.8 | 24.2 | 31.3 | — | 17.9 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 27.1 | 25.8 | 30.8 | — | 17.9 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 18.6 | 15.8 | 23.6 | — | 8.9 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 20.4 | 18.7 | 21.4 | — | 13.4 | 2.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 20.1 | 17.4 | 21.3 | 1.0× | 11.2 | 2.4 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 19.2 | 17.3 | 21.8 | 0.9× | 13.4 | 2.4 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 25.0 | 22.5 | 26.2 | 1.2× | 20.1 | 6.0 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 47.0 | 43.5 | 49.0 | 2.3× | 44.6 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 17.6 | 14.8 | 20.4 | — | 8.9 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 16.7 | 15.7 | 18.8 | 0.9× | 6.7 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 46.7 | 43.1 | 51.2 | 2.7× | 33.5 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.7 | 56.8 | 60.9 | 3.4× | 64.7 | 19.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 21.4 | 18.9 | 21.8 | — | 20.1 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 52.2 | 40.9 | 52.8 | 2.4× | 37.9 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 61.4 | 57.9 | 66.6 | 2.9× | 46.9 | 20.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 46.3 | 43.8 | 48.4 | — | 29.0 | 4.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 67.6 | 60.6 | 70.1 | 1.5× | 55.8 | 8.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 74.2 | 69.0 | 81.1 | 1.6× | 67.0 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 17.3 | 15.7 | 21.1 | — | 11.2 | 1.3 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 22.1 | 20.4 | 22.9 | 1.3× | 15.6 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 43.8 | 40.4 | 44.8 | 2.5× | 40.2 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 35.1 | 29.5 | 38.5 | — | 31.2 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 65.1 | 60.6 | 70.6 | 1.9× | 55.8 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 60.0 | 54.9 | 61.2 | 1.7× | 53.6 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 707 | 685 | 803 | — | 1,560 | 8.3 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 704 | 657 | 735 | 1.0× | 1,413 | 8.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 497 | 458 | 539 | 0.7× | 489 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 3,847 | 3,683 | 4,035 | 5.4× | 1,344 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,555 | 1,402 | 1,758 | 2.2× | 1,484 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 212 | 189 | 342 | — | 583 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,130 | 1,070 | 1,281 | 1.6× | 1,377 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 58.7 | 56.4 | 61.5 | — | 109 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 60.5 | 55.5 | 61.2 | 1.0× | 87.1 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 43.2 | 42.0 | 44.4 | 0.7× | 71.4 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 94.7 | 77.8 | 97.6 | — | 165 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 60.4 | 54.3 | 62.9 | 0.6× | 60.3 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 62.6 | 55.3 | 110 | — | 53.6 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 64.2 | 53.3 | 98.8 | 1.0× | 60.3 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 58.0 | 39.7 | 71.2 | 0.9× | 42.4 | 5.9 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 60.0 | 55.6 | 62.4 | — | 73.7 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 35.9 | 35.2 | 36.7 | — | 26.8 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 104 | 99.9 | 111 | — | 91.5 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 156 | 139 | 159 | — | 103 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 158 | 166 | — | 100% | 53.0 | 48.9 | 55.5 | — | 49.1 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 31.9 | 29.4 | 36.7 | — | 26.8 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 104 | 86.7 | 112 | — | 107 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 140 | 120 | 145 | — | 112 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 55272?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 34.8 | 31.1 | 39.3 | — | 31.2 | 2.5 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 1,355 | 1,317 | 1,369 | — | 663 | 102.4 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 52.6 | 44.6 | 59.7 | — | 51.3 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 182 | 180 | 186 | — | 67.0 | 2.5 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,535 | 1,433 | 1,550 | 8.5× | 661 | 102.3 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 42 | 51 | — | 200 OK | 39.0 | 36.7 | 52.0 | — | 15.6 | 1.3 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 142 | 114 | 146 | — | 114 | 14.2 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 79.1 | 74.8 | 100 | — | 64.7 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 783 | 770 | 794 | — | 26.8 | 1.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,212 | 1,189 | 1,228 | — | 192 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 919 | 818 | 920 | — | 384 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,324 | 1,294 | 1,327 | — | 91.5 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,210 | 1,195 | 1,236 | — | 91.5 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 803 | 792 | 806 | — | 2,181 | 117.3 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,697 | 1,652 | 1,727 | — | 4,362 | 128.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 623 | 602 | 629 | — | 1,784 | 83.5 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,112 | 1,036 | 1,169 | — | 2,838 | 107.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
