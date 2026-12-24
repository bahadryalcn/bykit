# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.35; commit: 174af13; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.108; Playwright's browser: chrome.exe 159.0.8154.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 12.1 | 9.7 |
| rg --version | 10.8 | 7.9 |
| git --version | 25.8 | 22.0 |
| python -c pass | 29.0 | 25.4 |
| node -e 0 | 43.3 | 37.1 |
| bash -c : | 22.4 | 18.8 |
| powershell -NoProfile -c 0 | 204 | 185 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 96.5 | 93.2 | 97.0 | — | 60.3 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 97.2 | 89.1 | 100 | 1.0× | 58.0 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 206 | 197 | 214 | — | 188 | 5.8 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 344 | 333 | 353 | — | 304 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 12.4 | 12.2 | 13.2 | — | 8.9 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 46.7 | 42.6 | 48.1 | — | 44.6 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 33.0 | 30.2 | 34.6 | 2.6× | 31.2 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 12.4 | 11.9 | 13.3 | — | 8.9 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 39.7 | 34.9 | 44.3 | — | 31.2 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 49.6 | 45.8 | 53.1 | 4.0× | 42.4 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 31.7 | 28.8 | 33.1 | 2.5× | 26.8 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.6s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.4 | 16.3 | 18.5 | — | 17.9 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.1 | 16.0 | 17.7 | — | 17.9 | 1.8 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 16.4 | 15.5 | 17.4 | 1.0× | 24.6 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 27.7 | 27.0 | 28.2 | 1.6× | 53.6 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 34.3 | 33.3 | 35.3 | — | 29.0 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 35.4 | 31.8 | 35.9 | 2.1× | 35.7 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 10.6 | 10.3 | 11.8 | — | 6.7 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.8 | 10.2 | 11.3 | — | 0.0 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 13.6 | 12.9 | 14.2 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 13.9 | 13.0 | 14.6 | — | 8.9 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.2 | 9.7 | 10.5 | — | 13.4 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 11.0 | 9.8 | 11.7 | — | 2.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 11.2 | 9.6 | 11.5 | 1.0× | 4.5 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.0 | 9.5 | 10.9 | 0.9× | 8.9 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 13.1 | 12.5 | 13.9 | 1.2× | 11.2 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 30.3 | 29.5 | 31.0 | 2.8× | 26.8 | 6.2 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.3 | 9.9 | 10.3 | — | 6.7 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.1 | 10.1 | 11.5 | 1.1× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 32.4 | 30.6 | 34.0 | 3.2× | 33.5 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 41.4 | 40.5 | 44.0 | 4.0× | 33.5 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 10.2 | 10.0 | 10.5 | — | 11.2 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 32.5 | 29.1 | 34.0 | 3.2× | 33.5 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 43.6 | 41.0 | 44.8 | 4.3× | 31.2 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 36.1 | 24.8 | 49.0 | — | 26.8 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 36.3 | 35.2 | 36.5 | 1.0× | 37.9 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.4 | 39.7 | 51.0 | 1.2× | 33.5 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 10.2 | 9.2 | 10.4 | — | 8.9 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 12.2 | 10.9 | 12.5 | 1.2× | 8.9 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 29.9 | 28.2 | 30.2 | 2.9× | 17.9 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.2 | 8.5 | 10.6 | — | 2.2 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 22.1 | 20.9 | 25.6 | 2.2× | 11.2 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 31.6 | 28.8 | 32.1 | 3.1× | 29.0 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 49.0 | 45.3 | 50.1 | — | 103 | 3.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 53.4 | 46.4 | 55.1 | 1.1× | 55.8 | 3.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 61.3 | 55.0 | 66.5 | 1.2× | 53.6 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 116 | 107 | 121 | 2.4× | 91.5 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 130 | 126 | 148 | 2.7× | 132 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 89.7 | 87.8 | 91.2 | — | 91.5 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 138 | 125 | 148 | 2.8× | 196 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 43.0 | 40.6 | 44.6 | — | 44.6 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 41.8 | 40.3 | 49.1 | 1.0× | 40.2 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 32.5 | 29.2 | 33.3 | 0.8× | 24.6 | 2.2 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 48.1 | 46.4 | 53.4 | — | 69.2 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 34.4 | 31.7 | 36.4 | 0.7× | 29.0 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 37.9 | 36.1 | 40.8 | — | 35.7 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 38.5 | 34.8 | 39.0 | 1.0× | 31.2 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.2 | 25.5 | 27.5 | 0.7× | 17.9 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 40.0 | 38.4 | 43.9 | — | 31.2 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 27.2 | 24.9 | 28.5 | — | 20.1 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 68.6 | 60.1 | 85.4 | — | 87.1 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 63.0 | 61.1 | 83.9 | — | 82.6 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 44.7 | 37.2 | 49.0 | — | 33.5 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 30.1 | 26.0 | 33.0 | — | 17.9 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 86.2 | 64.4 | 92.6 | — | 73.7 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 92.0 | 78.2 | 94.4 | — | 91.5 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 24.7s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 52.9 | 45.5 | 141 | — | 250 | 4.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 61.0 | 39.1 | 155 | — | 299 | 4.2 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 47.2 | 45.8 | 61.5 | 0.8× | 330 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 87.5 | 77.4 | 107 | 1.4× | 580 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 526 | 409 | 712 | — | 500 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 436 | 405 | 478 | 7.1× | 435 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 14.9 | 12.6 | 17.9 | — | 4.5 | 2.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 17.5 | 13.6 | 25.8 | — | 11.2 | 2.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 22.0 | 15.5 | 26.1 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 20.7 | 15.5 | 22.5 | — | 15.6 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 14.0 | 11.0 | 16.8 | — | 2.2 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 18.2 | 14.6 | 23.1 | — | 6.7 | 2.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 18.1 | 13.1 | 21.5 | 1.0× | 11.2 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 19.1 | 15.9 | 26.2 | 1.1× | 11.2 | 2.1 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 21.0 | 17.7 | 33.4 | 1.2× | 11.2 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 46.2 | 39.7 | 57.2 | 2.5× | 40.2 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 13.2 | 11.3 | 14.4 | — | 11.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 13.4 | 11.3 | 15.8 | 1.0× | 11.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 38.3 | 36.9 | 39.4 | 2.9× | 33.5 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 51.6 | 47.9 | 59.6 | 3.9× | 40.2 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 16.0 | 12.5 | 22.3 | — | 8.9 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 44.7 | 34.0 | 53.1 | 2.8× | 42.4 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 61.9 | 45.1 | 76.2 | 3.9× | 46.9 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 48.1 | 43.4 | 79.7 | — | 31.2 | 4.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 66.1 | 54.8 | 69.6 | 1.4× | 51.3 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 77.5 | 70.3 | 83.5 | 1.6× | 60.3 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 13.9 | 12.1 | 16.9 | — | 11.2 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 17.7 | 15.3 | 23.5 | 1.3× | 13.4 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 43.9 | 36.1 | 45.7 | 3.2× | 33.5 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 26.6 | 25.9 | 28.5 | — | 20.1 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 51.3 | 49.1 | 56.4 | 1.9× | 40.2 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 51.5 | 46.5 | 54.2 | 1.9× | 55.8 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 947 | 712 | 1,186 | — | 2,062 | 8.2 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 1,014 | 563 | 1,070 | 1.1× | 2,062 | 7.8 |
| python script | 66 | 0 | 66 | +214% | all files identical | 796 | 755 | 1,210 | 0.8× | 692 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 1,947 | 1,819 | 2,329 | 2.1× | 1,522 | 9.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 2,128 | 1,542 | 3,017 | 2.2× | 2,025 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 325 | 230 | 433 | — | 728 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,793 | 1,100 | 2,230 | 1.9× | 1,741 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 89.2 | 70.1 | 108 | — | 80.4 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 86.0 | 60.8 | 199 | 1.0× | 89.3 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 77.5 | 65.1 | 568 | 0.9× | 93.8 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 177 | 132 | 603 | — | 317 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 111 | 78.7 | 143 | 0.6× | 127 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 76.9 | 64.4 | 97.7 | — | 71.4 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 93.0 | 64.4 | 107 | 1.2× | 145 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 53.1 | 41.1 | 58.0 | 0.7× | 37.9 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 69.1 | 62.5 | 83.8 | — | 58.0 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 52.7 | 35.4 | 126 | — | 29.0 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 150 | 125 | 567 | — | 266 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 180 | 128 | 187 | — | 103 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | — | 100% | 71.5 | 54.9 | 139 | — | 127 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 39.8 | 34.4 | 48.0 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 117 | 104 | 126 | — | 109 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 153 | 145 | 202 | — | 176 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49656?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 126 | 50.4 | 161 | — | 60.3 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 2,729 | 2,492 | 3,145 | — | 1,136 | 101.9 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 292 | 69.1 | 948 | — | 91.5 | 5.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 242 | 213 | 274 | — | 127 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 2,105 | 2,036 | 2,432 | 8.7× | 1,031 | 102.4 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 43.6 | 33.4 | 59.6 | — | 11.2 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 166 | 134 | 190 | — | 147 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 126 | 113 | 143 | — | 87.1 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 803 | 768 | 851 | — | 26.8 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,242 | 922 | 1,248 | — | 179 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 912 | 802 | 958 | — | 375 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,323 | 1,061 | 1,331 | — | 103 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,216 | 1,207 | 1,233 | — | 107 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 958 | 849 | 987 | — | 2,250 | 117.5 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,973 | 1,657 | 2,290 | — | 4,697 | 129.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 630 | 540 | 753 | — | 1,925 | 86.2 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,040 | 973 | 1,275 | — | 2,819 | 107.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
