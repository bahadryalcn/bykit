# bykit vs the usual tools: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.39; commit: 474b9e9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; sqlite3: 3.51.1 2025-11-28 17:28:25 281fc0e9afc38674b9b0991943b9e9d1e64c6cbdb133d35f6f5c87ff6af38a88 (64-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.3 | 6.1 |
| rg --version | 5.0 | 4.1 |
| git --version | 17.2 | 16.1 |
| python -c pass | 18.6 | 17.1 |
| node -e 0 | 38.7 | 36.6 |
| bash -c : | 19.5 | 18.3 |
| powershell -NoProfile -c 0 | 128 | 125 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 121 | 117 | 123 | — | 37.9 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 121 | 115 | 135 | 1.0× | 49.1 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 150 | 135 | 154 | — | 147 | 5.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 347 | 336 | 350 | — | 350 | 15.8 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 14.0 | 13.9 | 15.5 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 39.5 | 38.6 | 39.9 | — | 46.9 | 7.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 26.1 | 24.4 | 27.0 | 1.9× | 20.1 | 6.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 15.3 | 13.7 | 15.8 | — | 8.9 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 32.9 | 29.7 | 34.1 | — | 33.5 | 7.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 46.5 | 44.6 | 48.5 | 3.0× | 46.9 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 25.1 | 23.5 | 25.5 | 1.6× | 17.9 | 6.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 14.4 | 12.5 | 14.5 | — | 17.9 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 12.4 | 12.0 | 14.1 | — | 8.9 | 1.6 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 12.7 | 11.1 | 13.9 | 1.0× | 22.3 | 1.6 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 21.8 | 21.7 | 21.9 | 1.8× | 17.9 | 3.4 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 34.3 | 32.6 | 35.0 | — | 33.5 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 32.5 | 30.7 | 33.3 | 2.6× | 26.8 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 8.7 | 8.2 | 9.0 | — | 6.7 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.9 | 8.4 | 9.1 | — | 6.7 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 11.0 | 10.3 | 11.7 | — | 13.4 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 19.0 | 18.5 | 19.2 | — | 13.4 | 6.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 7.5 | 7.2 | 7.7 | — | 11.2 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 9.2 | 9.0 | 10.1 | — | 11.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 9.0 | 8.3 | 9.2 | 1.0× | 4.5 | 1.8 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 8.7 | 8.3 | 9.4 | 0.9× | 8.9 | 1.8 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 11.6 | 11.2 | 11.8 | 1.3× | 4.5 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 25.1 | 24.7 | 27.0 | 2.7× | 26.8 | 6.1 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.0 | 7.8 | 8.1 | — | 0.0 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 8.7 | 8.0 | 8.8 | 1.1× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 27.7 | 26.1 | 28.1 | 3.5× | 26.8 | 6.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 44.4 | 43.5 | 45.7 | 5.6× | 51.3 | 15.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.1 | 7.8 | 8.4 | — | 2.2 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 26.8 | 26.3 | 27.1 | 3.3× | 26.8 | 6.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 44.7 | 42.6 | 46.3 | 5.5× | 42.4 | 15.8 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 55.1 | 48.0 | 63.4 | — | 20.1 | 1.6 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 30.1 | 27.8 | 30.4 | 0.5× | 29.0 | 6.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 42.7 | 41.4 | 44.0 | 0.8× | 42.4 | 15.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 8.2 | 7.3 | 8.6 | — | 11.2 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 6.2 | 5.5 | 6.4 | 0.8× | 0.0 | 0.8 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 24.3 | 24.1 | 24.9 | 2.9× | 17.9 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 8.4 | 7.3 | 8.6 | — | 8.9 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 11.9 | 11.5 | 12.4 | 1.4× | 4.5 | 0.8 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 25.2 | 24.0 | 25.5 | 3.0× | 20.1 | 6.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 258 | 215 | 269 | — | 53.6 | 1.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 296 | 249 | 319 | 1.1× | 64.7 | 1.9 |
| python script | 66 | 0 | 66 | +230% | all files identical | 45.8 | 42.8 | 46.8 | 0.2× | 46.9 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 276 | 259 | 287 | 1.1× | 84.8 | 7.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 211 | 205 | 242 | 0.8× | 107 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 70.3 | 67.4 | 84.2 | — | 89.3 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 207 | 192 | 208 | 0.8× | 116 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 33.0 | 32.1 | 33.1 | — | 26.8 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 33.0 | 32.2 | 33.1 | 1.0× | 35.7 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 24.2 | 24.0 | 25.0 | 0.7× | 26.8 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 37.8 | 36.0 | 39.1 | — | 62.5 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 25.3 | 24.6 | 25.6 | 0.7× | 22.3 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 29.2 | 28.6 | 29.5 | — | 29.0 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 28.7 | 27.3 | 30.1 | 1.0× | 24.6 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 20.5 | 19.6 | 20.6 | 0.7× | 20.1 | 4.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 31.1 | 28.4 | 32.9 | — | 22.3 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 19.3 | 17.0 | 19.4 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 60.8 | 46.0 | 71.5 | — | 58.0 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 51.1 | 46.9 | 52.5 | — | 58.0 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 31.4 | 28.6 | 32.3 | — | 29.0 | 5.6 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 18.4 | 16.8 | 19.8 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 57.8 | 47.4 | 62.9 | — | 84.8 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 50.5 | 41.9 | 53.1 | — | 67.0 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 29.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 47.5 | 44.5 | 48.3 | — | 134 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.4 | 42.6 | 44.6 | — | 134 | 2.4 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 49.5 | 46.0 | 50.0 | 1.1× | 161 | 2.4 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 81.6 | 80.4 | 85.1 | 1.9× | 205 | 34.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 277 | 259 | 286 | — | 259 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 253 | 244 | 257 | 5.8× | 250 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 9.7 | 9.1 | 9.9 | — | 15.6 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 9.7 | 9.2 | 9.9 | — | 2.2 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 11.5 | 10.8 | 12.3 | — | 8.9 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 19.6 | 18.6 | 20.9 | — | 22.3 | 6.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 7.9 | 7.3 | 7.9 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 10.6 | 10.2 | 11.0 | — | 6.7 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 10.8 | 10.0 | 11.2 | 1.0× | 8.9 | 2.1 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.7 | 9.9 | 10.9 | 1.0× | 13.4 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 13.1 | 12.1 | 13.5 | 1.2× | 6.7 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 27.3 | 26.0 | 28.6 | 2.6× | 24.6 | 7.4 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.4 | 7.9 | 8.6 | — | 13.4 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 8.9 | 8.7 | 9.3 | 1.1× | 2.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 29.3 | 27.9 | 29.9 | 3.5× | 46.9 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 47.0 | 45.8 | 48.3 | 5.6× | 58.0 | 15.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 11.9 | 11.3 | 12.1 | — | 13.4 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 31.1 | 30.8 | 32.0 | 2.6× | 31.2 | 7.6 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 50.3 | 48.6 | 51.1 | 4.2× | 46.9 | 16.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 63.5 | 52.9 | 72.3 | — | 33.5 | 4.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 43.9 | 42.9 | 47.5 | 0.7× | 44.6 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 60.2 | 59.1 | 61.4 | 0.9× | 64.7 | 22.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.8 | 8.2 | 9.0 | — | 2.2 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 6.6 | 6.1 | 6.8 | 0.7× | 6.7 | 0.8 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 26.9 | 26.0 | 27.4 | 3.1× | 24.6 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 21.8 | 21.7 | 22.0 | — | 15.6 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 30.9 | 30.3 | 31.3 | 1.4× | 29.0 | 3.0 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 39.5 | 38.7 | 39.9 | 1.8× | 44.6 | 8.2 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, GitHub-hosted runner**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 5,335 | 5,249 | 5,382 | — | 1,065 | 4.1 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 6,446 | 5,125 | 6,611 | 1.2× | 998 | 4.1 |
| python script | 66 | 0 | 66 | +214% | all files identical | 349 | 325 | 356 | 0.1× | 353 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 5,116 | 5,055 | 5,226 | 1.0× | 1,004 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 3,377 | 3,130 | 3,870 | 0.6× | 1,212 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 211 | 196 | 217 | — | 337 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 3,134 | 2,916 | 3,379 | 0.6× | 1,080 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 39.0 | 38.6 | 39.8 | — | 51.3 | 13.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 38.3 | 37.8 | 40.1 | 1.0× | 60.3 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 31.1 | 29.8 | 31.9 | 0.8× | 49.1 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 54.1 | 50.9 | 55.8 | — | 114 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 39.0 | 37.7 | 39.2 | 0.7× | 46.9 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 28.9 | 28.2 | 29.3 | — | 29.0 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 28.8 | 28.1 | 29.8 | 1.0× | 24.6 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 20.8 | 20.5 | 23.2 | 0.7× | 24.6 | 6.4 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 37.6 | 35.8 | 38.1 | — | 37.9 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 22.7 | 21.8 | 22.9 | — | 26.8 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 82.3 | 71.2 | 87.7 | — | 80.4 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 95.1 | 81.3 | 97.3 | — | 80.4 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 36.4 | 35.5 | 37.6 | — | 37.9 | 5.6 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 23.0 | 21.6 | 23.4 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 87.1 | 75.3 | 98.8 | — | 71.4 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 95.4 | 94.1 | 109 | — | 84.8 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 63929?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 10.2 | 9.6 | 10.6 | — | 4.5 | 1.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 802 | 790 | 817 | — | 808 | 148.1 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 19.8 | 18.6 | 20.6 | — | 31.2 | 3.4 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 120 | 116 | 132 | — | 17.9 | 1.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 950 | 897 | 966 | 7.9× | 853 | 147.6 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 44 | 53 | — | 200 OK | 45.7 | 28.7 | 48.5 | — | 4.5 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 114 | 107 | 124 | — | 75.9 | 12.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 65.1 | 55.5 | 70.3 | — | 69.2 | 48.4 |

#### Wait until a server answers

**Windows x64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 783 | 776 | 815 | — | 20.1 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,115 | 1,112 | 1,119 | — | 116 | 6.4 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 856 | 816 | 861 | — | 268 | 6.4 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,369 | 1,157 | 1,379 | — | 154 | 15.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,257 | 1,175 | 1,277 | — | 150 | 15.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 148 | 190 | — | 4/4 PNGs | 1,539 | 1,451 | 1,549 | — | 1,378 | 39.4 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,730 | 1,655 | 1,888 | — | 3,294 | 115.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,267 | 1,231 | 1,284 | — | 1,131 | 39.4 |
| Python Playwright script ¹ | 143 | 23 | 166 | — | 100% | 1,466 | 1,196 | 1,522 | — | 1,603 | 106.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
