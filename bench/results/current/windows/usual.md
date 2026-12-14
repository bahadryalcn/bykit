# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: chrome.exe 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 17.0 | 14.7 |
| rg --version | 13.7 | 12.0 |
| git --version | 39.8 | 36.9 |
| python -c pass | 39.1 | 34.2 |
| node -e 0 | 50.9 | 45.3 |
| bash -c : | 29.0 | 26.6 |
| powershell -NoProfile -c 0 | 219 | 211 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 282 | 192 | 350 | — | 125 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 204 | 192 | 256 | 0.7× | 105 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 366 | 330 | 428 | — | 268 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 527 | 428 | 638 | — | 446 | 19.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 26.8 | 21.3 | 29.0 | — | 13.4 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 72.0 | 66.9 | 76.5 | — | 69.2 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 57.0 | 49.5 | 58.6 | 2.1× | 49.1 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 32.2 | 25.3 | 33.4 | — | 13.4 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 69.0 | 61.6 | 71.1 | — | 58.0 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 83.3 | 75.5 | 87.0 | 2.6× | 71.4 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 55.1 | 50.3 | 57.5 | 1.7× | 46.9 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 28.3 | 24.6 | 29.0 | — | 24.6 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 27.5 | 24.9 | 27.6 | — | 15.6 | 3.5 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 23.7 | 21.2 | 25.0 | 0.9× | 29.0 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 48.8 | 45.3 | 55.6 | 1.8× | 44.6 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 53.5 | 49.0 | 55.5 | — | 42.4 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 49.7 | 47.3 | 53.0 | 1.8× | 51.3 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 24.9 | 22.4 | 27.0 | — | 15.6 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 25.6 | 24.3 | 30.5 | — | 15.6 | 4.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 24.4 | 20.4 | 25.2 | — | 29.0 | 5.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 25.3 | 20.8 | 26.0 | — | 15.6 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 18.1 | 16.0 | 19.6 | — | 13.4 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 24.9 | 22.9 | 26.5 | — | 15.6 | 4.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 27.7 | 22.7 | 30.5 | 1.1× | 22.3 | 4.9 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 24.1 | 23.3 | 26.7 | 1.0× | 15.6 | 6.0 |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 49.4 | 39.5 | 50.0 | 2.0× | 37.9 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 18.3 | 15.2 | 18.5 | — | 8.9 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 19.7 | 16.5 | 22.3 | 1.1× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 52.5 | 45.6 | 60.4 | 2.9× | 51.3 | 6.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 61.1 | 53.8 | 64.3 | 3.3× | 58.0 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 17.4 | 15.8 | 19.5 | — | 6.7 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 51.9 | 47.1 | 60.4 | 3.0× | 51.3 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 63.4 | 56.4 | 65.1 | 3.7× | 46.9 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 38.4 | 33.9 | 38.8 | — | 35.7 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 55.3 | 51.6 | 57.6 | 1.4× | 49.1 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 59.1 | 55.5 | 66.2 | 1.5× | 49.1 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 16.8 | 14.4 | 17.4 | — | 15.6 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 23.0 | 19.2 | 25.0 | 1.4× | 13.4 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 48.1 | 45.4 | 49.8 | 2.9× | 37.9 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 19.2 | 16.8 | 22.0 | — | 11.2 | 1.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 45.2 | 38.5 | 48.6 | 2.4× | 31.2 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 50.0 | 43.1 | 53.2 | 2.6× | 44.6 | 6.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 85.3 | 76.4 | 166 | — | 134 | 3.0 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 79.8 | 75.6 | 83.2 | 0.9× | 107 | 3.3 |
| python script | 66 | 0 | 66 | -71% | all files identical | 88.0 | 78.3 | 91.8 | 1.0× | 78.1 | 7.5 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 263 | 230 | 276 | 3.1× | 134 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 178 | 152 | 192 | 2.1× | 214 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 108 | 101 | 213 | — | 210 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 197 | 149 | 256 | 2.3× | 205 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 89.0 | 63.8 | 160 | — | 100 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 58.0 | 52.1 | 68.1 | 0.7× | 49.1 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 92.5 | 75.1 | 95.3 | — | 123 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 60.3 | 54.4 | 64.0 | 0.7× | 51.3 | 2.2 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 69.9 | 64.2 | 73.9 | — | 121 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 50.7 | 44.4 | 60.7 | 0.7× | 46.9 | 3.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 70.0 | 61.5 | 101 | — | 62.5 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 47.5 | 36.5 | 61.9 | — | 29.0 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 153 | 116 | 225 | — | 176 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 147 | 108 | 298 | — | 172 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 68.1 | 67.0 | 107 | — | 67.0 | 5.9 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 47.6 | 41.8 | 68.0 | — | 35.7 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 138 | 91.8 | 222 | — | 132 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 108 | 96.1 | 140 | — | 116 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 31.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 62.2 | 59.1 | 65.9 | — | 395 | 5.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 53.7 | 52.4 | 55.8 | — | 429 | 5.9 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 55.6 | 52.0 | 62.2 | 1.0× | 366 | 4.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 108 | 103 | 109 | 2.0× | 638 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 496 | 466 | 523 | — | 482 | 6.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 480 | 454 | 494 | 8.9× | 455 | 6.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 27.1 | 24.0 | 31.7 | — | 17.9 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 29.0 | 23.4 | 29.6 | — | 24.6 | 5.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 23.2 | 20.7 | 24.3 | — | 15.6 | 5.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 23.7 | 22.1 | 25.7 | — | 17.9 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 17.1 | 15.2 | 17.2 | — | 8.9 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 26.7 | 24.0 | 26.8 | — | 20.1 | 5.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 26.6 | 23.2 | 27.9 | 1.0× | 17.9 | 5.0 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 23.7 | 20.1 | 27.6 | 0.9× | 20.1 | 6.0 |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 52.6 | 46.8 | 125 | 2.0× | 51.3 | 7.7 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 16.0 | 14.8 | 18.0 | — | 13.4 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 17.2 | 15.1 | 17.7 | 1.1× | 11.2 | 1.7 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 49.2 | 44.6 | 59.6 | 3.1× | 40.2 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.5 | 50.7 | 64.0 | 3.7× | 55.8 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 20.3 | 18.6 | 21.9 | — | 17.9 | 3.2 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 46.8 | 43.9 | 50.8 | 2.3× | 51.3 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 56.3 | 51.9 | 59.6 | 2.8× | 53.6 | 20.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 43.4 | 40.5 | 45.0 | — | 26.8 | 7.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 60.7 | 55.8 | 63.6 | 1.4× | 53.6 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 62.1 | 58.4 | 67.2 | 1.4× | 53.6 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 16.0 | 14.3 | 19.8 | — | 13.4 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 19.1 | 18.8 | 23.5 | 1.2× | 15.6 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 47.2 | 43.0 | 62.2 | 3.0× | 46.9 | 6.3 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 33.2 | 31.1 | 35.5 | — | 29.0 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 65.0 | 60.9 | 67.0 | 2.0× | 46.9 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 65.3 | 61.4 | 70.3 | 2.0× | 60.3 | 8.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,086 | 1,008 | 1,196 | — | 1,873 | 10.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 1,161 | 952 | 1,364 | 1.1× | 2,071 | 10.5 |
| python script | 66 | 0 | 66 | -72% | all files identical | 582 | 544 | 895 | 0.5× | 629 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 4,473 | 4,022 | 5,280 | 4.1× | 1,696 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 1,784 | 1,556 | 2,288 | 1.6× | 1,808 | 6.2 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 243 | 228 | 359 | — | 621 | 6.2 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,545 | 1,218 | 1,630 | 1.4× | 1,652 | 6.2 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 88.8 | 78.2 | 168 | — | 98.2 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 61.9 | 57.7 | 68.2 | 0.7× | 105 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 121 | 108 | 124 | — | 228 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 92.8 | 67.3 | 96.1 | 0.8× | 91.5 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 76.5 | 67.0 | 180 | — | 129 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 51.6 | 45.8 | 135 | 0.7× | 55.8 | 5.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 68.8 | 66.3 | 71.8 | — | 67.0 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 43.5 | 39.7 | 44.0 | — | 51.3 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 124 | 117 | 239 | — | 147 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 155 | 139 | 159 | — | 134 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 69.9 | 67.3 | 77.0 | — | 82.6 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 44.4 | 39.3 | 45.2 | — | 33.5 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 125 | 111 | 142 | — | 143 | 6.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 170 | 156 | 245 | — | 118 | 6.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 58776?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 10 | 16 | — | PID found | 52.5 | 46.3 | 166 | — | 46.9 | 2.6 |
| PowerShell Get-NetTCPConnection | 49 | 39 | 88 | — | PID found | 1,840 | 1,703 | 1,915 | — | 984 | 112.9 |
| netstat -ano | findstr ¹ | 10 | 102 | 112 | — | PID found | 79.5 | 64.5 | 79.9 | — | 73.7 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 312 | 274 | 324 | — | 127 | 2.8 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 2,405 | 1,973 | 2,491 | 7.7× | 1,181 | 112.7 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 42 | 51 | — | 200 OK | 61.8 | 39.4 | 77.4 | — | 24.6 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 248 | 209 | 411 | — | 185 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 177 | 113 | 262 | — | 87.1 | 52.9 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 893 | 886 | 896 | — | 26.8 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,289 | 882 | 1,496 | — | 306 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 969 | 829 | 1,081 | — | 446 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,380 | 865 | 1,395 | — | 161 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,288 | 1,256 | 1,296 | — | 161 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 146 | 188 | — | 4/4 PNGs | 1,239 | 1,156 | 1,353 | — | 3,288 | 116.7 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 2,516 | 2,379 | 2,652 | — | 5,431 | 129.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 925 | 766 | 941 | — | 2,541 | 59.4 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 2,151 | 1,585 | 2,205 | — | 3,516 | 107.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
