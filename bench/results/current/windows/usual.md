# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 23.1 | 15.4 |
| rg --version | 15.6 | 12.9 |
| git --version | 47.2 | 41.9 |
| python -c pass | 40.9 | 38.8 |
| node -e 0 | 59.5 | 54.4 |
| bash -c : | 29.6 | 27.1 |
| powershell -NoProfile -c 0 | 252 | 225 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 179 | 170 | 301 | — | 109 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 178 | 165 | 420 | 1.0× | 116 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 443 | 351 | 457 | — | 297 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 657 | 484 | 749 | — | 429 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 23.1 | 17.7 | 23.7 | — | 22.3 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 72.3 | 65.6 | 79.8 | — | 58.0 | 7.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 50.0 | 40.3 | 52.3 | 2.2× | 37.9 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 19.6 | 19.0 | 22.9 | — | 6.7 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 59.0 | 55.0 | 63.1 | — | 55.8 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 78.5 | 74.2 | 82.4 | 4.0× | 71.4 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 47.2 | 42.8 | 54.2 | 2.4× | 40.2 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 27.9 | 23.9 | 29.6 | — | 29.0 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 28.1 | 24.4 | 31.0 | — | 22.3 | 3.4 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 28.3 | 23.6 | 29.8 | 1.0× | 22.3 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 54.8 | 51.3 | 58.3 | 1.9× | 82.6 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 51.9 | 47.0 | 54.9 | — | 46.9 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 48.6 | 45.9 | 60.7 | 1.7× | 40.2 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 28.5 | 25.3 | 152 | — | 22.3 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 25.5 | 23.7 | 27.5 | — | 15.6 | 4.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 26.1 | 21.6 | 28.3 | — | 13.4 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 26.5 | 21.9 | 27.0 | — | 17.9 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 17.2 | 14.5 | 18.9 | — | 11.2 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 30.3 | 27.8 | 34.8 | — | 26.8 | 4.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 29.9 | 25.3 | 31.7 | 1.0× | 22.3 | 4.9 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 27.3 | 24.0 | 28.3 | 0.9× | 22.3 | 6.0 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 51.6 | 42.7 | 53.1 | 1.7× | 40.2 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 17.8 | 15.1 | 24.1 | — | 6.7 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 19.6 | 15.9 | 21.1 | 1.1× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 51.2 | 44.9 | 52.8 | 2.9× | 37.9 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.7 | 49.9 | 68.8 | 3.4× | 58.0 | 19.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 19.3 | 16.0 | 20.7 | — | 11.2 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 51.2 | 47.7 | 56.7 | 2.6× | 44.6 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 65.3 | 59.1 | 68.0 | 3.4× | 64.7 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 34.5 | 32.0 | 39.2 | — | 29.0 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 61.3 | 55.1 | 61.4 | 1.8× | 51.3 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 61.8 | 57.4 | 69.0 | 1.8× | 53.6 | 18.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 18.1 | 15.0 | 21.3 | — | 13.4 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 20.8 | 19.5 | 25.4 | 1.1× | 11.2 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 52.6 | 47.6 | 55.0 | 2.9× | 55.8 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 20.0 | 16.6 | 22.0 | — | 11.2 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 44.0 | 42.2 | 50.3 | 2.2× | 29.0 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 47.7 | 45.6 | 49.7 | 2.4× | 44.6 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 79.4 | 71.3 | 98.6 | — | 150 | 3.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 72.0 | 63.4 | 92.0 | 0.9× | 129 | 3.1 |
| python script | 66 | 0 | 66 | -71% | all files identical | 102 | 70.5 | 113 | 1.3× | 87.1 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 197 | 150 | 259 | 2.5× | 154 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 198 | 168 | 216 | 2.5× | 243 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 246 | 125 | 441 | — | 232 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 201 | 162 | 479 | 2.5× | 346 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 110 | 95.4 | 112 | — | 87.1 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 81.6 | 60.9 | 91.4 | 0.7× | 91.5 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 117 | 101 | 254 | — | 219 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 71.1 | 62.9 | 79.6 | 0.6× | 60.3 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 89.2 | 77.7 | 93.3 | — | 127 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 56.6 | 52.6 | 66.7 | 0.6× | 62.5 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 68.4 | 53.5 | 71.7 | — | 71.4 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 47.9 | 38.3 | 51.7 | — | 35.7 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 104 | 93.3 | 125 | — | 152 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 110 | 92.0 | 135 | — | 134 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 62.6 | 55.9 | 71.5 | — | 69.2 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 42.9 | 36.1 | 44.5 | — | 33.5 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 116 | 90.7 | 139 | — | 129 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 123 | 110 | 206 | — | 172 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 27.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 74.9 | 64.1 | 87.2 | — | 353 | 5.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 63.3 | 54.8 | 204 | — | 379 | 6.4 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 61.8 | 56.8 | 171 | 1.0× | 395 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 124 | 114 | 237 | 2.0× | 746 | 36.3 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 518 | 487 | 555 | — | 493 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 493 | 467 | 532 | 7.8× | 469 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 33.0 | 27.7 | 35.1 | — | 26.8 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 30.0 | 29.5 | 36.2 | — | 33.5 | 5.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 27.6 | 24.7 | 30.6 | — | 17.9 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 27.9 | 24.7 | 34.6 | — | 20.1 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 19.9 | 16.5 | 23.1 | — | 11.2 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 30.1 | 25.1 | 34.5 | — | 24.6 | 5.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 28.3 | 23.5 | 35.1 | 0.9× | 20.1 | 5.2 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 27.8 | 25.0 | 29.6 | 0.9× | 8.9 | 6.0 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 49.1 | 44.3 | 59.3 | 1.6× | 44.6 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 19.2 | 17.2 | 22.3 | — | 13.4 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 19.3 | 18.1 | 22.2 | 1.0× | 17.9 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 58.8 | 50.6 | 65.5 | 3.1× | 53.6 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 67.3 | 58.1 | 71.1 | 3.5× | 58.0 | 19.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 27.4 | 22.1 | 149 | — | 20.1 | 3.2 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 63.7 | 54.9 | 70.2 | 2.3× | 58.0 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 186 | 64.3 | 190 | 6.8× | 71.4 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 53.8 | 45.7 | 55.5 | — | 40.2 | 6.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 70.8 | 66.6 | 76.1 | 1.3× | 67.0 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 83.9 | 70.2 | 156 | 1.6× | 62.5 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 20.1 | 15.6 | 22.5 | — | 11.2 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 23.8 | 20.0 | 26.1 | 1.2× | 11.2 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 49.3 | 44.4 | 54.1 | 2.5× | 44.6 | 6.3 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 35.4 | 30.5 | 37.4 | — | 26.8 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 70.4 | 60.1 | 72.0 | 2.0× | 58.0 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 69.2 | 66.2 | 70.2 | 2.0× | 64.7 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,272 | 1,129 | 1,419 | — | 2,165 | 10.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 1,194 | 868 | 1,231 | 0.9× | 2,127 | 10.5 |
| python script | 66 | 0 | 66 | -72% | all files identical | 653 | 608 | 704 | 0.5× | 598 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,468 | 2,013 | 5,503 | 3.5× | 1,663 | 8.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 2,485 | 1,795 | 2,666 | 2.0× | 1,938 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 357 | 235 | 471 | — | 652 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 2,053 | 1,457 | 2,332 | 1.6× | 1,915 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 82.9 | 71.4 | 94.3 | — | 80.4 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 77.4 | 60.5 | 182 | 0.9× | 158 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 117 | 105 | 126 | — | 221 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 83.6 | 80.1 | 84.2 | 0.7× | 129 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 77.4 | 69.8 | 215 | — | 154 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 55.4 | 48.4 | 175 | 0.7× | 80.4 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 71.2 | 61.2 | 76.2 | — | 60.3 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 44.1 | 40.5 | 47.4 | — | 31.2 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 134 | 124 | 147 | — | 147 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 186 | 169 | 297 | — | 152 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 69.2 | 62.0 | 78.3 | — | 78.1 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 47.4 | 40.9 | 53.9 | — | 40.2 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 143 | 104 | 274 | — | 123 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 172 | 154 | 279 | — | 165 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49599?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 42.5 | 36.5 | 48.1 | — | 37.9 | 2.5 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,680 | 1,528 | 1,728 | — | 908 | 122.9 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 83.7 | 62.7 | 94.3 | — | 82.6 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 214 | 195 | 218 | — | 91.5 | 2.5 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,669 | 1,651 | 1,710 | 7.8× | 886 | 122.5 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 52.2 | 33.7 | 66.1 | — | 17.9 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 167 | 147 | 170 | — | 143 | 14.2 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 127 | 90.5 | 143 | — | 75.9 | 53.1 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 854 | 798 | 863 | — | 11.2 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,246 | 943 | 1,326 | — | 259 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 892 | 805 | 963 | — | 424 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,339 | 1,325 | 1,353 | — | 118 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,245 | 1,231 | 1,265 | — | 132 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 1,066 | 983 | 1,168 | — | 2,853 | 118.4 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 2,291 | 2,116 | 2,292 | — | 5,031 | 132.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 606 | 529 | 702 | — | 2,041 | 51.6 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,324 | 1,233 | 1,461 | — | 2,656 | 107.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
