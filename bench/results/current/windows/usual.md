# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.30; commit: 11015bf + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 16.5 | 15.4 |
| rg --version | 13.8 | 11.2 |
| git --version | 38.8 | 37.5 |
| python -c pass | 34.1 | 32.1 |
| node -e 0 | 53.0 | 48.4 |
| bash -c : | 28.0 | 25.6 |
| powershell -NoProfile -c 0 | 218 | 216 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 206 | 188 | 357 | — | 112 | 1.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 229 | 190 | 341 | 1.1× | 87.1 | 1.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 292 | 284 | 296 | — | 239 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 453 | 438 | 499 | — | 406 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 25.5 | 23.8 | 51.9 | — | 15.6 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 62.4 | 58.4 | 64.3 | — | 49.1 | 7.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 44.2 | 41.3 | 45.7 | 1.7× | 37.9 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 25.5 | 24.6 | 27.5 | — | 17.9 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 55.8 | 52.7 | 57.5 | — | 46.9 | 7.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 72.0 | 67.6 | 74.0 | 2.8× | 62.5 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 147 | 43.6 | 189 | 5.8× | 42.4 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 27.6 | 25.1 | 34.6 | — | 26.8 | 1.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 26.8 | 22.1 | 27.9 | — | 26.8 | 1.9 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 22.5 | 21.8 | 23.0 | 0.8× | 33.5 | 3.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 47.5 | 46.2 | 51.7 | 1.8× | 105 | 4.9 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 47.2 | 46.2 | 59.0 | — | 40.2 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 50.1 | 43.6 | 59.3 | 1.9× | 49.1 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 18.8 | 17.1 | 19.6 | — | 13.4 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 19.1 | 17.3 | 20.6 | — | 15.6 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 25.8 | 23.8 | 27.0 | — | 20.1 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 25.7 | 23.8 | 28.2 | — | 26.8 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 17.7 | 16.8 | 21.6 | — | 13.4 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 18.5 | 17.4 | 19.1 | — | 11.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 18.1 | 16.7 | 18.3 | 1.0× | 20.1 | 1.8 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 18.7 | 17.2 | 20.6 | 1.0× | 20.1 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 23.9 | 23.1 | 25.7 | 1.3× | 20.1 | 6.0 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 42.2 | 41.6 | 42.9 | 2.3× | 33.5 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 17.1 | 16.1 | 18.9 | — | 8.9 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 17.3 | 17.0 | 18.7 | 1.0× | 8.9 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 45.6 | 43.0 | 46.6 | 2.7× | 40.2 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 61.0 | 56.5 | 62.3 | 3.6× | 58.0 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 17.0 | 15.7 | 17.3 | — | 8.9 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 44.0 | 41.7 | 44.9 | 2.6× | 37.9 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 56.7 | 53.5 | 57.7 | 3.3× | 55.8 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 35.7 | 34.4 | 38.1 | — | 33.5 | 1.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 47.8 | 46.8 | 48.2 | 1.3× | 37.9 | 7.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 55.4 | 54.4 | 55.8 | 1.6× | 55.8 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 16.1 | 15.6 | 17.0 | — | 8.9 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 19.9 | 18.9 | 20.3 | 1.2× | 11.2 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 43.7 | 40.7 | 53.1 | 2.7× | 33.5 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 17.3 | 14.8 | 17.5 | — | 6.7 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 40.4 | 38.2 | 40.7 | 2.3× | 22.3 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 42.4 | 41.7 | 43.4 | 2.4× | 37.9 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 86.4 | 76.7 | 151 | — | 112 | 3.5 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 84.7 | 81.1 | 132 | 1.0× | 98.2 | 3.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 78.0 | 72.8 | 79.9 | 0.9× | 62.5 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 257 | 240 | 1,032 | 3.0× | 141 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 340 | 171 | 419 | 3.9× | 259 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 110 | 106 | 135 | — | 230 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 167 | 155 | 181 | 1.9× | 228 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 53.9 | 51.5 | 60.3 | — | 37.9 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 52.1 | 51.6 | 54.0 | 1.0× | 40.2 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 55.3 | 51.9 | 57.0 | 1.0× | 42.4 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 64.9 | 60.1 | 66.3 | — | 80.4 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 55.7 | 52.7 | 173 | 0.9× | 37.9 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 55.3 | 42.3 | 226 | — | 84.8 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 48.1 | 47.4 | 71.5 | 0.9× | 51.3 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 46.5 | 40.6 | 199 | 0.8× | 73.7 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 60.0 | 55.4 | 68.4 | — | 69.2 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 37.5 | 33.6 | 41.4 | — | 31.2 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 90.8 | 88.2 | 104 | — | 141 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 96.6 | 89.0 | 249 | — | 161 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 58.5 | 52.5 | 60.9 | — | 46.9 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 35.2 | 34.8 | 190 | — | 26.8 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 90.0 | 81.6 | 246 | — | 170 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 108 | 94.0 | 110 | — | 114 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 32.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 120 | 57.4 | 170 | — | 362 | 4.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 51.7 | 47.5 | 56.0 | — | 337 | 4.3 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 53.4 | 47.1 | 157 | 1.0× | 342 | 4.3 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 104 | 97.5 | 226 | 2.0× | 665 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 616 | 501 | 661 | — | 509 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 535 | 511 | 664 | 10.3× | 513 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 17.7 | 16.3 | 17.9 | — | 11.2 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 18.1 | 15.7 | 19.2 | — | 15.6 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 21.2 | 18.6 | 21.7 | — | 15.6 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 21.3 | 18.7 | 22.0 | — | 15.6 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 15.3 | 12.1 | 16.5 | — | 4.5 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 16.6 | 13.4 | 16.8 | — | 4.5 | 2.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 16.6 | 13.3 | 16.9 | 1.0× | 8.9 | 2.4 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 17.3 | 14.8 | 17.6 | 1.0× | 8.9 | 2.4 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 21.6 | 19.7 | 26.2 | 1.3× | 15.6 | 6.0 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 37.5 | 33.6 | 39.5 | 2.3× | 37.9 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 14.4 | 13.7 | 16.3 | — | 4.5 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 15.8 | 12.4 | 16.7 | 1.1× | 6.7 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 43.0 | 40.4 | 49.1 | 3.0× | 37.9 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 52.0 | 46.7 | 54.7 | 3.6× | 37.9 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 21.8 | 15.8 | 120 | — | 15.6 | 3.0 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 48.9 | 42.6 | 56.7 | 2.2× | 37.9 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.1 | 50.7 | 62.0 | 2.7× | 53.6 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 48.8 | 41.0 | 52.5 | — | 35.7 | 4.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 60.8 | 54.0 | 69.1 | 1.2× | 46.9 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 73.4 | 61.7 | 228 | 1.5× | 62.5 | 26.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 16.7 | 14.6 | 171 | — | 11.2 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 23.2 | 19.7 | 23.3 | 1.4× | 22.3 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 46.0 | 41.8 | 49.9 | 2.7× | 40.2 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 35.8 | 29.8 | 39.5 | — | 26.8 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 63.3 | 53.3 | 66.8 | 1.8× | 46.9 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 58.1 | 52.0 | 59.0 | 1.6× | 53.6 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 765 | 738 | 795 | — | 1,600 | 7.9 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 839 | 765 | 968 | 1.1× | 1,632 | 8.0 |
| python script | 66 | 0 | 66 | +214% | all files identical | 575 | 487 | 750 | 0.8× | 538 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 3,834 | 3,606 | 4,143 | 5.0× | 1,277 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,662 | 1,531 | 1,827 | 2.2× | 1,627 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 244 | 216 | 342 | — | 580 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,308 | 1,136 | 1,355 | 1.7× | 1,533 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 49.3 | 47.3 | 51.3 | — | 69.2 | 12.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 50.1 | 45.9 | 53.4 | 1.0× | 71.4 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 50.3 | 45.2 | 56.3 | 1.0× | 98.2 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 71.8 | 69.4 | 73.3 | — | 129 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 65.8 | 60.9 | 67.4 | 0.9× | 107 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.1 | 37.1 | 49.2 | — | 44.6 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 42.1 | 38.6 | 48.5 | 1.0× | 40.2 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 38.4 | 33.3 | 43.5 | 0.9× | 40.2 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 53.2 | 49.5 | 54.8 | — | 42.4 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 33.5 | 31.1 | 34.7 | — | 24.6 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 107 | 93.0 | 122 | — | 112 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 150 | 140 | 155 | — | 98.2 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 52.9 | 46.5 | 54.2 | — | 60.3 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 33.1 | 31.8 | 42.1 | — | 35.7 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 99.9 | 77.1 | 125 | — | 91.5 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 141 | 137 | 158 | — | 125 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 53230?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 32.4 | 28.1 | 33.7 | — | 17.9 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,097 | 1,046 | 1,183 | — | 719 | 124.2 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 48.3 | 44.2 | 55.4 | — | 46.9 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 181 | 167 | 182 | — | 53.6 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,184 | 1,155 | 1,270 | 6.5× | 721 | 123.8 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 37.3 | 34.1 | 48.3 | — | 4.5 | 1.3 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 144 | 111 | 163 | — | 107 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 80.9 | 72.1 | 86.8 | — | 51.3 | 53.1 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 782 | 773 | 800 | — | 20.1 | 1.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,197 | 1,181 | 1,204 | — | 185 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 882 | 847 | 902 | — | 330 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,321 | 1,310 | 1,334 | — | 96.0 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,226 | 1,201 | 1,237 | — | 98.2 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 931 | 873 | 1,006 | — | 2,231 | 115.4 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,799 | 1,635 | 1,799 | — | 4,166 | 127.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 626 | 578 | 707 | — | 1,819 | 83.7 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,263 | 1,071 | 1,285 | — | 3,034 | 107.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
