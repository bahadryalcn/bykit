# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 20.1 | 16.3 |
| rg --version | 16.6 | 12.1 |
| git --version | 77.6 | 57.8 |
| python -c pass | 43.5 | 40.9 |
| node -e 0 | 55.8 | 51.3 |
| bash -c : | 33.4 | 26.0 |
| powershell -NoProfile -c 0 | 261 | 246 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 295 | 181 | 346 | — | 100 | 1.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 313 | 187 | 355 | 1.1× | 138 | 1.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 392 | 307 | 493 | — | 252 | 6.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 484 | 418 | 556 | — | 402 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 24.2 | 22.2 | 26.4 | — | 11.2 | 1.3 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 68.9 | 62.8 | 72.1 | — | 62.5 | 7.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 49.4 | 41.2 | 53.4 | 2.0× | 40.2 | 6.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 30.1 | 26.4 | 46.3 | — | 24.6 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 76.5 | 61.6 | 108 | — | 53.6 | 7.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 95.2 | 80.6 | 102 | 3.2× | 84.8 | 9.5 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 61.1 | 52.8 | 68.1 | 2.0× | 51.3 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 33.9 | 25.8 | 123 | — | 35.7 | 1.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 28.5 | 26.4 | 36.4 | — | 29.0 | 2.0 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 27.0 | 22.9 | 33.9 | 0.9× | 71.4 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 90.5 | 67.9 | 217 | 3.2× | 121 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 60.7 | 54.1 | 79.5 | — | 49.1 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 59.7 | 49.4 | 65.6 | 2.1× | 55.8 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 22.4 | 17.3 | 30.3 | — | 15.6 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 23.3 | 18.9 | 27.3 | — | 13.4 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 29.5 | 25.1 | 30.6 | — | 26.8 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 31.9 | 28.2 | 35.6 | — | 17.9 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 23.4 | 22.1 | 133 | — | 13.4 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 22.6 | 20.4 | 27.0 | — | 13.4 | 1.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 22.5 | 19.7 | 23.5 | 1.0× | 8.9 | 1.8 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 31.1 | 27.9 | 36.2 | 1.4× | 15.6 | 6.0 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 58.1 | 54.6 | 70.3 | 2.6× | 46.9 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 22.0 | 19.7 | 29.9 | — | 13.4 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 24.3 | 22.5 | 31.1 | 1.1× | 20.1 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 77.8 | 55.7 | 87.5 | 3.5× | 53.6 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 71.2 | 66.3 | 80.1 | 3.2× | 60.3 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 18.7 | 17.0 | 24.0 | — | 17.9 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 62.7 | 52.6 | 67.2 | 3.4× | 58.0 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 70.4 | 62.3 | 76.0 | 3.8× | 49.1 | 19.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 134 | 35.3 | 153 | — | 44.6 | 1.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 66.3 | 56.6 | 88.2 | 0.5× | 62.5 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 132 | 68.0 | 177 | 1.0× | 60.3 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 132 | 28.3 | 257 | — | 15.6 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 130 | 27.4 | 173 | 1.0× | 20.1 | 1.5 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 172 | 72.0 | 252 | 1.3× | 69.2 | 6.3 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 28.3 | 25.1 | 42.7 | — | 15.6 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 171 | 63.0 | 218 | 6.0× | 35.7 | 1.5 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 98.6 | 70.4 | 166 | 3.5× | 62.5 | 6.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 102 | 92.9 | 148 | — | 158 | 3.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 129 | 92.3 | 243 | 1.3× | 121 | 3.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 103 | 96.5 | 132 | 1.0× | 91.5 | 7.6 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 286 | 273 | 312 | 2.8× | 156 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 345 | 190 | 356 | 3.4× | 304 | 6.3 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 169 | 103 | 263 | — | 138 | 6.3 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 208 | 186 | 329 | 2.0× | 266 | 6.3 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 99.4 | 91.2 | 231 | — | 105 | 2.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 83.7 | 68.9 | 187 | 0.8× | 67.0 | 2.3 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 219 | 126 | 314 | — | 217 | 2.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 76.0 | 72.4 | 204 | 0.3× | 62.5 | 2.3 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 105 | 87.0 | 127 | — | 172 | 3.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 63.1 | 58.1 | 69.3 | 0.6× | 51.3 | 3.3 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 70.5 | 61.4 | 73.5 | — | 60.3 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 43.5 | 39.0 | 50.6 | — | 33.5 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 98.4 | 89.1 | 112 | — | 105 | 6.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 125 | 92.0 | 138 | — | 152 | 6.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 139 | 147 | — | 100% | 76.5 | 61.7 | 191 | — | 53.6 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 49.8 | 42.2 | 53.3 | — | 44.6 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 178 | 117 | 266 | — | 154 | 6.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 126 | 104 | 245 | — | 147 | 6.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 32.9s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 69.2 | 61.7 | 153 | — | 333 | 4.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 58.5 | 52.8 | 65.4 | — | 366 | 4.0 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 163 | 57.9 | 170 | 2.8× | 408 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 139 | 126 | 155 | 2.4× | 616 | 36.1 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 677 | 560 | 703 | — | 569 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 609 | 556 | 712 | 10.4× | 569 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 21.3 | 19.6 | 25.0 | — | 17.9 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 19.2 | 17.7 | 21.1 | — | 8.9 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 26.7 | 21.8 | 40.6 | — | 17.9 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 26.4 | 24.2 | 28.1 | — | 31.2 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 19.2 | 18.0 | 21.1 | — | 11.2 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 27.1 | 19.4 | 34.3 | — | 20.1 | 2.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 25.2 | 19.0 | 34.0 | 0.9× | 13.4 | 2.4 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 26.9 | 24.3 | 27.6 | 1.0× | 15.6 | 6.0 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 50.9 | 47.4 | 60.0 | 1.9× | 49.1 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 21.7 | 15.3 | 28.1 | — | 13.4 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 17.3 | 16.3 | 23.7 | 0.8× | 15.6 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 50.2 | 44.6 | 50.7 | 2.3× | 42.4 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 60.9 | 54.8 | 81.5 | 2.8× | 55.8 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 23.8 | 19.0 | 31.6 | — | 15.6 | 3.0 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 54.5 | 50.0 | 69.7 | 2.3× | 53.6 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 62.4 | 54.1 | 97.0 | 2.6× | 55.8 | 20.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 50.4 | 45.9 | 53.0 | — | 53.6 | 4.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 72.1 | 67.1 | 75.0 | 1.4× | 60.3 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 73.8 | 65.7 | 78.0 | 1.5× | 64.7 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 21.1 | 19.5 | 27.7 | — | 13.4 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 27.3 | 23.8 | 36.1 | 1.3× | 15.6 | 1.6 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 55.5 | 49.4 | 59.5 | 2.6× | 44.6 | 6.3 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 44.7 | 34.2 | 105 | — | 31.2 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 81.0 | 71.9 | 104 | 1.8× | 75.9 | 3.8 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 79.1 | 71.5 | 84.9 | 1.8× | 67.0 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 1,163 | 1,015 | 1,557 | — | 2,033 | 6.2 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 1,216 | 866 | 1,251 | 1.0× | 1,893 | 6.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 721 | 608 | 788 | 0.6× | 654 | 7.9 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 4,793 | 4,000 | 5,596 | 4.1× | 1,596 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 2,121 | 1,741 | 2,567 | 1.8× | 1,777 | 6.3 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 358 | 252 | 884 | — | 699 | 6.3 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,455 | 1,121 | 1,567 | 1.3× | 1,763 | 6.3 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 182 | 81.5 | 295 | — | 118 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 152 | 67.1 | 183 | 0.8× | 82.6 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 120 | 106 | 236 | — | 246 | 13.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 84.7 | 80.4 | 92.1 | 0.7× | 98.2 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 76.8 | 68.2 | 81.4 | — | 143 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 51.9 | 50.4 | 55.4 | 0.7× | 53.6 | 5.9 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 77.7 | 73.5 | 82.2 | — | 67.0 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 48.7 | 45.6 | 51.5 | — | 42.4 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 102 | 88.0 | 110 | — | 143 | 6.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 190 | 90.1 | 203 | — | 145 | 6.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 84.6 | 76.8 | 178 | — | 67.0 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 52.9 | 46.8 | 58.0 | — | 40.2 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 99.4 | 89.8 | 190 | — | 132 | 6.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 105 | 91.8 | 196 | — | 147 | 6.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 56980?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 34.9 | 32.3 | 130 | — | 26.8 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | — | PID found | 1,360 | 1,302 | 1,462 | — | 694 | 129.8 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 61.3 | 56.3 | 66.5 | — | 60.3 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 170 | 162 | 181 | — | 58.0 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,410 | 1,358 | 1,462 | 8.3× | 754 | 129.3 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | — | 200 OK | 51.6 | 35.7 | 68.1 | — | 13.4 | 1.3 |
| python -m http.server | 11 | 65 | 76 | — | 200 OK | 155 | 130 | 172 | — | 125 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 104 | 83.5 | 115 | — | 62.5 | 53.1 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 852 | 789 | 961 | — | 29.0 | 1.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,322 | 1,201 | 1,419 | — | 234 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,097 | 871 | 1,171 | — | 400 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,390 | 1,330 | 1,414 | — | 152 | 12.8 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,270 | 1,216 | 1,381 | — | 156 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 144 | 186 | — | 4/4 PNGs | 924 | 895 | 957 | — | 2,259 | 115.9 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,719 | 1,627 | 1,976 | — | 4,434 | 129.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 655 | 590 | 683 | — | 1,666 | 80.1 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,176 | 1,120 | 1,350 | — | 2,647 | 107.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
