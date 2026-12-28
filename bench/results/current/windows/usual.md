# bykit vs the usual tools: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; sqlite3: 3.51.1 2025-11-28 17:28:25 281fc0e9afc38674b9b0991943b9e9d1e64c6cbdb133d35f6f5c87ff6af38a88 (64-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.7 | 4.9 |
| rg --version | 3.8 | 3.6 |
| git --version | 14.3 | 13.9 |
| python -c pass | 14.1 | 13.8 |
| node -e 0 | 32.0 | 30.4 |
| bash -c : | 15.7 | 15.0 |
| powershell -NoProfile -c 0 | 107 | 104 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 113 | 112 | 116 | — | 44.6 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 112 | 109 | 112 | 1.0× | 46.9 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 111 | 109 | 112 | — | 100 | 5.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 271 | 267 | 275 | — | 275 | 15.8 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 13.8 | 12.2 | 15.0 | — | 8.9 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 30.6 | 30.2 | 30.9 | — | 29.0 | 7.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 19.4 | 18.9 | 19.9 | 1.4× | 15.6 | 6.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 14.9 | 12.8 | 15.5 | — | 4.5 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 26.0 | 26.0 | 26.2 | — | 24.6 | 7.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 37.1 | 36.7 | 37.2 | 2.5× | 35.7 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 19.2 | 18.9 | 19.4 | 1.3× | 15.6 | 6.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 9.8 | 9.3 | 10.0 | — | 11.2 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.7 | 9.2 | 10.5 | — | 11.2 | 1.7 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 10.4 | 8.7 | 10.5 | 1.1× | 11.2 | 1.6 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 17.8 | 17.5 | 18.7 | 1.8× | 17.9 | 3.4 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 24.5 | 23.9 | 25.1 | — | 22.3 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 23.1 | 22.8 | 23.2 | 2.4× | 22.3 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 6.4 | 6.3 | 6.4 | — | 8.9 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.4 | 6.3 | 6.4 | — | 0.0 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 8.0 | 7.8 | 8.0 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 13.1 | 13.0 | 13.1 | — | 13.4 | 6.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 5.3 | 5.3 | 5.4 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 6.5 | 6.3 | 6.5 | — | 2.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 6.4 | 6.3 | 6.5 | 1.0× | 4.5 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 6.4 | 6.3 | 6.6 | 1.0× | 13.4 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 8.3 | 8.1 | 8.3 | 1.3× | 6.7 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 19.0 | 18.8 | 19.2 | 2.9× | 22.3 | 6.1 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.6 | 5.3 | 5.7 | — | 11.2 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 6.2 | 6.0 | 12.1 | 1.1× | 2.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 21.7 | 20.3 | 37.7 | 3.9× | 20.1 | 6.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 34.5 | 33.4 | 36.4 | 6.2× | 37.9 | 15.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 5.7 | 5.4 | 6.1 | — | 4.5 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 21.5 | 20.7 | 22.2 | 3.7× | 20.1 | 6.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 36.1 | 34.3 | 42.0 | 6.3× | 53.6 | 15.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 69.2 | 48.3 | 71.4 | — | 20.1 | 1.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.9 | 25.0 | 26.7 | 0.4× | 33.5 | 6.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 37.0 | 35.7 | 37.5 | 0.5× | 33.5 | 15.1 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 5.9 | 5.7 | 6.1 | — | 6.7 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 4.5 | 4.4 | 4.6 | 0.8× | 2.2 | 0.8 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 19.7 | 19.4 | 19.8 | 3.3× | 22.3 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 6.9 | 6.3 | 7.3 | — | 6.7 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 9.9 | 9.5 | 10.9 | 1.4× | 4.5 | 0.8 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 21.7 | 20.9 | 21.8 | 3.1× | 29.0 | 6.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 338 | 272 | 350 | — | 40.2 | 1.6 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 294 | 286 | 315 | 0.9× | 42.4 | 1.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 37.5 | 36.8 | 38.0 | 0.1× | 33.5 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 299 | 292 | 302 | 0.9× | 49.1 | 7.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 228 | 222 | 228 | 0.7× | 109 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 57.9 | 50.8 | 61.6 | — | 82.6 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 237 | 216 | 303 | 0.7× | 91.5 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 23.5 | 23.3 | 24.3 | — | 20.1 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 23.5 | 23.2 | 23.5 | 1.0× | 20.1 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 18.0 | 17.8 | 18.0 | 0.8× | 15.6 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 27.6 | 27.3 | 31.0 | — | 42.4 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 19.2 | 18.8 | 19.9 | 0.7× | 15.6 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 21.1 | 21.1 | 21.5 | — | 24.6 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 21.2 | 21.1 | 21.2 | 1.0× | 17.9 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 15.5 | 15.4 | 15.7 | 0.7× | 11.2 | 4.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 22.9 | 22.7 | 23.5 | — | 24.6 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 14.2 | 13.7 | 14.8 | — | 13.4 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 37.8 | 35.5 | 42.6 | — | 46.9 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 36.7 | 35.6 | 37.5 | — | 51.3 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 23.1 | 22.6 | 24.4 | — | 17.9 | 5.6 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 14.0 | 13.7 | 14.2 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 41.1 | 35.6 | 41.5 | — | 67.0 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 36.9 | 35.6 | 37.4 | — | 51.3 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 39.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 41.6 | 40.3 | 42.0 | — | 121 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 38.8 | 36.4 | 40.7 | — | 127 | 2.5 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 42.4 | 40.9 | 48.9 | 1.1× | 132 | 2.3 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 73.1 | 71.1 | 74.7 | 1.9× | 230 | 34.5 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 233 | 230 | 234 | — | 228 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 225 | 220 | 243 | 5.8× | 217 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 7.6 | 7.5 | 8.1 | — | 6.7 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.6 | 7.2 | 7.7 | — | 6.7 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 9.0 | 8.9 | 9.2 | — | 8.9 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 14.8 | 14.0 | 15.4 | — | 11.2 | 6.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 5.8 | 5.5 | 6.0 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 8.0 | 7.3 | 8.2 | — | 0.0 | 2.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 7.6 | 7.3 | 8.5 | 1.0× | 11.2 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 7.6 | 7.4 | 7.7 | 1.0× | 8.9 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 9.8 | 9.3 | 9.9 | 1.2× | 4.5 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 21.3 | 20.7 | 22.0 | 2.7× | 33.5 | 7.4 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.2 | 5.4 | 6.7 | — | 0.0 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 6.6 | 6.1 | 7.0 | 1.1× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 21.6 | 20.3 | 21.7 | 3.5× | 17.9 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 36.9 | 35.0 | 39.2 | 6.0× | 40.2 | 15.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 8.4 | 8.0 | 8.7 | — | 8.9 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 22.8 | 22.0 | 23.0 | 2.7× | 17.9 | 7.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 37.3 | 36.9 | 38.8 | 4.4× | 35.7 | 16.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 72.2 | 52.8 | 83.9 | — | 20.1 | 4.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.8 | 32.8 | 33.9 | 0.5× | 31.2 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 47.7 | 46.2 | 48.4 | 0.7× | 37.9 | 23.0 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 5.8 | 5.7 | 5.9 | — | 6.7 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 4.5 | 4.3 | 4.6 | 0.8× | 6.7 | 0.8 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 18.6 | 18.3 | 19.0 | 3.2× | 15.6 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 18.2 | 17.1 | 20.6 | — | 17.9 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 25.6 | 24.6 | 26.9 | 1.4× | 24.6 | 3.0 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 32.1 | 30.8 | 32.6 | 1.8× | 33.5 | 8.2 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, GitHub-hosted runner**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 5,977 | 5,686 | 6,241 | — | 844 | 4.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 6,771 | 6,087 | 6,864 | 1.1× | 989 | 4.0 |
| python script | 66 | 0 | 66 | +214% | all files identical | 331 | 310 | 344 | 0.1× | 326 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 6,940 | 6,132 | 7,069 | 1.2× | 906 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 4,135 | 3,702 | 4,395 | 0.7× | 1,085 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 192 | 185 | 206 | — | 342 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 3,715 | 3,618 | 3,832 | 0.6× | 1,036 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 31.3 | 30.2 | 37.0 | — | 44.6 | 13.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 33.2 | 32.1 | 36.0 | 1.1× | 42.4 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 25.5 | 24.5 | 27.1 | 0.8× | 33.5 | 13.2 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 44.0 | 41.3 | 50.4 | — | 82.6 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 32.1 | 31.0 | 33.9 | 0.7× | 64.7 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.7 | 22.9 | 24.3 | — | 13.4 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 24.2 | 22.9 | 24.3 | 1.0× | 24.6 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 17.8 | 16.9 | 17.9 | 0.7× | 20.1 | 6.4 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 34.0 | 29.1 | 34.3 | — | 33.5 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 20.0 | 18.3 | 20.6 | — | 13.4 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 73.4 | 60.1 | 87.5 | — | 80.4 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 93.7 | 78.5 | 94.1 | — | 78.1 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 32.8 | 27.7 | 33.5 | — | 29.0 | 5.6 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 17.8 | 16.7 | 20.5 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 80.4 | 65.2 | 87.0 | — | 71.4 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 89.5 | 65.0 | 110 | — | 71.4 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 62396?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 9.2 | 7.1 | 9.7 | — | 13.4 | 1.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 533 | 514 | 565 | — | 556 | 143.6 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 16.6 | 14.8 | 17.8 | — | 20.1 | 3.4 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 120 | 116 | 130 | — | 15.6 | 1.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 674 | 615 | 688 | 5.6× | 596 | 143.0 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 43 | 52 | — | 200 OK | 43.7 | 29.2 | 47.9 | — | 4.5 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 96.6 | 78.5 | 124 | — | 82.6 | 12.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 65.4 | 55.3 | 68.0 | — | 53.6 | 48.4 |

#### Wait until a server answers

**Windows x64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 785 | 745 | 791 | — | 6.7 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,105 | 1,092 | 1,112 | — | 109 | 6.4 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 856 | 803 | 863 | — | 246 | 6.4 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,362 | 1,169 | 1,364 | — | 150 | 15.4 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,251 | 1,158 | 1,261 | — | 147 | 15.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 147 | 189 | — | 4/4 PNGs | 1,631 | 1,610 | 1,682 | — | 1,359 | 39.8 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,858 | 1,836 | 2,008 | — | 3,131 | 114.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,345 | 1,260 | 1,393 | — | 1,181 | 38.8 |
| Python Playwright script ¹ | 143 | 23 | 166 | — | 100% | 1,602 | 1,495 | 1,847 | — | 1,738 | 106.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
