# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: 37fd5ab; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.7 | 8.2 |
| rg --version | 7.2 | 6.5 |
| git --version | 22.3 | 22.0 |
| python -c pass | 24.2 | 21.1 |
| node -e 0 | 37.4 | 34.4 |
| bash -c : | 19.3 | 17.0 |
| powershell -NoProfile -c 0 | 170 | 162 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 126 | 117 | 346 | — | 82.6 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 127 | 116 | 152 | 1.0× | 42.4 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 191 | 188 | 196 | — | 154 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 350 | 319 | 559 | — | 288 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 17.2 | 15.2 | 224 | — | 8.9 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 47.5 | 43.2 | 52.9 | — | 42.4 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 33.5 | 29.2 | 34.8 | 1.9× | 31.2 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 16.2 | 15.5 | 16.5 | — | 6.7 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 39.2 | 36.5 | 40.8 | — | 37.9 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 51.5 | 47.8 | 54.7 | 3.2× | 44.6 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 32.2 | 28.6 | 32.6 | 2.0× | 29.0 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 15.4 | 14.9 | 16.0 | — | 24.6 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 15.1 | 14.3 | 16.8 | — | 8.9 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 15.3 | 14.5 | 16.0 | 1.0× | 13.4 | 2.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 27.0 | 25.8 | 28.6 | 1.8× | 37.9 | 4.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 32.5 | 30.6 | 34.2 | — | 24.6 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 32.1 | 31.0 | 33.2 | 2.1× | 24.6 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 9.7 | 8.8 | 10.7 | — | 13.4 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.6 | 8.9 | 10.2 | — | 13.4 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 13.1 | 12.3 | 14.4 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 14.1 | 12.6 | 14.6 | — | 8.9 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.6 | 8.4 | 10.9 | — | 2.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.0 | 9.4 | 10.7 | — | 8.9 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.0 | 9.2 | 10.1 | 1.0× | 11.2 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 9.1 | 9.0 | 9.3 | 0.9× | 2.2 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 13.8 | 12.9 | 14.2 | 1.4× | 6.7 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 28.2 | 26.7 | 29.8 | 2.8× | 33.5 | 6.2 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.4 | 8.9 | 9.7 | — | 0.0 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 10.1 | 8.8 | 10.6 | 1.1× | 11.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 30.1 | 28.5 | 31.0 | 3.2× | 26.8 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 40.6 | 38.5 | 42.8 | 4.3× | 31.2 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.1 | 9.0 | 9.4 | — | 2.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 29.5 | 28.5 | 30.1 | 3.2× | 29.0 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 40.5 | 37.0 | 40.9 | 4.4× | 40.2 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 25.0 | 23.6 | 26.5 | — | 33.5 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.8 | 32.2 | 36.4 | 1.4× | 29.0 | 7.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 41.4 | 38.7 | 41.5 | 1.7× | 37.9 | 18.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 10.2 | 8.3 | 11.0 | — | 4.5 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 12.9 | 11.0 | 13.9 | 1.3× | 11.2 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 32.4 | 28.2 | 33.0 | 3.2× | 26.8 | 6.1 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 9.5 | 8.8 | 9.7 | — | 6.7 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 21.8 | 20.4 | 22.1 | 2.3× | 13.4 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 28.3 | 27.9 | 31.1 | 3.0× | 26.8 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 49.0 | 43.1 | 250 | — | 51.3 | 3.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 46.8 | 43.2 | 50.1 | 1.0× | 55.8 | 3.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 59.5 | 51.0 | 63.5 | 1.2× | 53.6 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 116 | 105 | 336 | 2.4× | 87.1 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 142 | 117 | 340 | 2.9× | 212 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 84.3 | 69.8 | 87.5 | — | 82.6 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 123 | 110 | 136 | 2.5× | 185 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 35.9 | 32.9 | 37.1 | — | 26.8 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 33.5 | 31.8 | 35.3 | 0.9× | 24.6 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 34.1 | 32.4 | 34.7 | 0.9× | 29.0 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 38.8 | 35.2 | 41.8 | — | 82.6 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 34.9 | 33.0 | 36.4 | 0.9× | 35.7 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 26.9 | 26.0 | 27.3 | — | 17.9 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 26.3 | 25.4 | 26.9 | 1.0× | 26.8 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 24.9 | 24.4 | 26.8 | 0.9× | 17.9 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 35.3 | 33.7 | 37.0 | — | 31.2 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.1 | 23.0 | 24.5 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 60.0 | 54.5 | 67.4 | — | 96.0 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 62.5 | 50.7 | 65.4 | — | 71.4 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 139 | 147 | — | 100% | 37.9 | 35.1 | 38.0 | — | 26.8 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 26.5 | 24.4 | 27.2 | — | 20.1 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 72.7 | 53.2 | 82.6 | — | 103 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 75.6 | 60.3 | 77.5 | — | 58.0 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 9.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 46.5 | 43.1 | 47.3 | — | 223 | 4.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 37.0 | 36.3 | 39.4 | — | 288 | 3.8 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 38.1 | 36.9 | 39.8 | 1.0× | 208 | 4.3 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 76.0 | 74.8 | 78.9 | 2.1× | 404 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 410 | 396 | 421 | — | 402 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 404 | 369 | 423 | 10.9× | 395 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 11.0 | 10.2 | 11.7 | — | 2.2 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.7 | 10.5 | 12.1 | — | 2.2 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 15.2 | 13.5 | 16.4 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 15.3 | 14.8 | 15.9 | — | 13.4 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.9 | 9.3 | 10.0 | — | 8.9 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 10.9 | 10.7 | 11.4 | — | 8.9 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 10.4 | 9.9 | 10.8 | 1.0× | 6.7 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.3 | 9.7 | 11.4 | 0.9× | 0.0 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 14.4 | 13.5 | 15.0 | 1.3× | 20.1 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 29.0 | 28.7 | 31.8 | 2.7× | 24.6 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.7 | 9.2 | 9.8 | — | 4.5 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 10.3 | 9.4 | 14.3 | 1.1× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 31.1 | 28.7 | 31.7 | 3.2× | 22.3 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 41.5 | 39.3 | 42.8 | 4.3× | 35.7 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.0 | 11.7 | 12.3 | — | 4.5 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 32.1 | 29.9 | 32.7 | 2.7× | 26.8 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 43.4 | 42.3 | 47.3 | 3.6× | 40.2 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 26.9 | 25.1 | 27.7 | — | 35.7 | 4.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 45.3 | 42.2 | 48.0 | 1.7× | 37.9 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.8 | 46.8 | 52.2 | 1.9× | 44.6 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 9.7 | 9.3 | 10.2 | — | 13.4 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 12.1 | 11.1 | 12.8 | 1.2× | 6.7 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 30.5 | 29.2 | 31.2 | 3.1× | 24.6 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 23.7 | 22.6 | 24.4 | — | 17.9 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 44.0 | 40.3 | 47.1 | 1.9× | 40.2 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 43.9 | 42.2 | 46.5 | 1.9× | 37.9 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 556 | 551 | 570 | — | 1,237 | 7.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 594 | 550 | 625 | 1.1× | 1,312 | 7.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 474 | 442 | 476 | 0.9× | 455 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,415 | 1,397 | 1,447 | 2.5× | 1,007 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,519 | 1,283 | 1,586 | 2.7× | 1,433 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 230 | 176 | 412 | — | 518 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,158 | 1,016 | 1,232 | 2.1× | 1,288 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 38.2 | 35.6 | 39.6 | — | 53.6 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 38.6 | 35.6 | 42.9 | 1.0× | 71.4 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 37.3 | 34.4 | 247 | 1.0× | 71.4 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 52.9 | 48.5 | 57.4 | — | 107 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 255 | 44.7 | 261 | 4.8× | 40.2 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.5 | 26.7 | 32.4 | — | 29.0 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 30.2 | 26.7 | 236 | 1.0× | 49.1 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 29.1 | 25.9 | 241 | 1.0× | 91.5 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 40.0 | 38.4 | 42.3 | — | 26.8 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 27.5 | 25.0 | 27.9 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 96.4 | 85.6 | 100 | — | 78.1 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 132 | 118 | 141 | — | 109 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 40.7 | 39.7 | 41.6 | — | 29.0 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 26.5 | 25.1 | 27.2 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 86.5 | 74.6 | 105 | — | 67.0 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 141 | 138 | 142 | — | 96.0 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 59908?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 22.5 | 21.4 | 25.4 | — | 20.1 | 2.1 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 956 | 937 | 973 | — | 592 | 124.7 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 36.9 | 35.3 | 37.6 | — | 44.6 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 167 | 155 | 187 | — | 42.4 | 2.1 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,086 | 1,055 | 1,131 | 6.5× | 614 | 124.1 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 36.3 | 31.8 | 54.6 | — | 2.2 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 102 | 86.2 | 136 | — | 89.3 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 77.7 | 64.1 | 79.1 | — | 42.4 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 769 | 762 | 790 | — | 6.7 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,157 | 797 | 1,270 | — | 190 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 802 | 773 | 980 | — | 272 | 6.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,292 | 1,287 | 1,310 | — | 78.1 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,201 | 1,019 | 1,208 | — | 75.9 | 12.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 871 | 742 | 920 | — | 2,147 | 119.6 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,458 | 1,375 | 1,582 | — | 4,003 | 128.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 361 | 347 | 362 | — | 1,328 | 50.7 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 817 | 804 | 822 | — | 2,384 | 106.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
