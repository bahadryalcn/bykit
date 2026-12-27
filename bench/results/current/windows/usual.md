# bykit vs the usual tools: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; sqlite3: 3.51.1 2025-11-28 17:28:25 281fc0e9afc38674b9b0991943b9e9d1e64c6cbdb133d35f6f5c87ff6af38a88 (64-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.9 | 5.3 |
| rg --version | 4.0 | 3.9 |
| git --version | 15.1 | 14.9 |
| python -c pass | 14.8 | 14.7 |
| node -e 0 | 32.4 | 31.7 |
| bash -c : | 16.0 | 15.8 |
| powershell -NoProfile -c 0 | 110 | 106 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 110 | 107 | 112 | — | 42.4 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 103 | 101 | 104 | 0.9× | 49.1 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 115 | 114 | 117 | — | 123 | 5.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 287 | 284 | 289 | — | 288 | 15.8 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 13.3 | 11.8 | 13.7 | — | 4.5 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 32.0 | 31.7 | 33.2 | — | 31.2 | 7.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 19.9 | 19.8 | 20.1 | 1.5× | 26.8 | 6.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 12.5 | 11.9 | 13.7 | — | 11.2 | 1.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 27.6 | 27.4 | 28.2 | — | 31.2 | 7.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 39.0 | 38.7 | 39.6 | 3.1× | 35.7 | 9.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 20.0 | 19.9 | 20.8 | 1.6× | 13.4 | 6.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 11.0 | 9.6 | 11.4 | — | 8.9 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.9 | 9.5 | 10.1 | — | 8.9 | 1.7 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 10.8 | 8.9 | 11.3 | 1.1× | 13.4 | 1.6 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 18.7 | 18.2 | 18.7 | 1.9× | 29.0 | 3.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 25.3 | 25.2 | 26.1 | — | 20.1 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 24.2 | 23.9 | 24.3 | 2.4× | 22.3 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 6.7 | 6.6 | 6.7 | — | 6.7 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.6 | 6.5 | 6.9 | — | 2.2 | 1.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 8.2 | 8.1 | 8.3 | — | 6.7 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 13.8 | 13.6 | 14.6 | — | 11.2 | 6.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 5.6 | 5.4 | 5.8 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 6.7 | 6.7 | 6.8 | — | 15.6 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 6.7 | 6.6 | 6.8 | 1.0× | 4.5 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 6.7 | 6.5 | 6.8 | 1.0× | 6.7 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 8.6 | 8.5 | 9.0 | 1.3× | 11.2 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 19.6 | 19.4 | 19.8 | 2.9× | 15.6 | 6.1 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.7 | 5.4 | 5.8 | — | 4.5 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 6.4 | 6.2 | 6.5 | 1.1× | 0.0 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 21.6 | 20.6 | 22.0 | 3.8× | 26.8 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 36.6 | 34.4 | 37.9 | 6.4× | 31.2 | 15.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.0 | 5.6 | 6.2 | — | 4.5 | 1.2 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 21.8 | 21.5 | 22.0 | 3.6× | 24.6 | 6.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 36.6 | 35.7 | 37.7 | 6.1× | 37.9 | 15.9 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 51.0 | 47.2 | 74.8 | — | 15.6 | 1.6 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.0 | 24.6 | 25.7 | 0.5× | 22.3 | 6.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 35.8 | 34.2 | 36.6 | 0.7× | 33.5 | 15.4 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 5.9 | 5.9 | 6.0 | — | 2.2 | 1.2 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 4.6 | 4.5 | 4.6 | 0.8× | 4.5 | 0.8 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 19.4 | 19.3 | 19.6 | 3.3× | 29.0 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 6.0 | 5.8 | 6.1 | — | 2.2 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 9.1 | 8.9 | 9.2 | 1.5× | 8.9 | 0.8 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 19.4 | 19.2 | 19.5 | 3.3× | 17.9 | 6.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 281 | 244 | 306 | — | 31.2 | 1.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 330 | 302 | 339 | 1.2× | 20.1 | 1.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 39.2 | 38.5 | 40.7 | 0.1× | 37.9 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 256 | 250 | 259 | 0.9× | 62.5 | 7.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 208 | 201 | 211 | 0.7× | 114 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 58.1 | 49.9 | 59.9 | — | 75.9 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 194 | 184 | 199 | 0.7× | 84.8 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 24.2 | 23.5 | 24.5 | — | 22.3 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 24.4 | 23.3 | 24.6 | 1.0× | 20.1 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 18.8 | 17.9 | 18.9 | 0.8× | 15.6 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 28.9 | 27.9 | 30.5 | — | 55.8 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 19.4 | 19.0 | 19.9 | 0.7× | 15.6 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 21.4 | 21.2 | 21.5 | — | 22.3 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 21.6 | 21.3 | 22.0 | 1.0× | 15.6 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 15.4 | 15.3 | 15.6 | 0.7× | 15.6 | 4.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 24.6 | 23.1 | 26.3 | — | 24.6 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 14.3 | 13.8 | 14.6 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 55.7 | 35.9 | 64.8 | — | 64.7 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 37.7 | 37.5 | 41.5 | — | 42.4 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 23.2 | 22.6 | 23.6 | — | 31.2 | 5.6 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 14.1 | 13.8 | 14.4 | — | 13.4 | 5.6 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 42.4 | 37.2 | 51.7 | — | 64.7 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 38.8 | 35.9 | 39.5 | — | 49.1 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 29.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 41.0 | 40.1 | 42.2 | — | 116 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 37.2 | 36.9 | 37.5 | — | 107 | 2.5 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 42.1 | 40.9 | 43.2 | 1.1× | 138 | 2.3 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 72.1 | 69.3 | 73.0 | 1.9× | 176 | 34.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 237 | 231 | 250 | — | 230 | 6.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 228 | 221 | 245 | 6.1× | 223 | 6.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 7.8 | 7.5 | 7.8 | — | 4.5 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.7 | 7.5 | 7.8 | — | 13.4 | 2.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 8.8 | 8.7 | 9.0 | — | 4.5 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 14.1 | 13.9 | 14.2 | — | 8.9 | 6.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 5.7 | 5.6 | 5.8 | — | 4.5 | 1.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 7.7 | 7.5 | 7.7 | — | 6.7 | 2.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 7.5 | 7.3 | 7.6 | 1.0× | 11.2 | 2.2 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 7.5 | 7.4 | 7.6 | 1.0× | 0.0 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 9.3 | 9.1 | 9.4 | 1.2× | 17.9 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 20.3 | 20.0 | 20.5 | 2.6× | 15.6 | 7.5 |

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 5.2 | 6.0 | — | 4.5 | 1.2 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 6.3 | 6.0 | 7.8 | 1.1× | 4.5 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 21.3 | 20.4 | 21.9 | 3.6× | 26.8 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 35.6 | 34.4 | 40.9 | 6.1× | 37.9 | 15.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 8.5 | 7.8 | 8.7 | — | 11.2 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 23.1 | 21.8 | 23.8 | 2.7× | 24.6 | 7.6 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 38.6 | 37.0 | 39.0 | 4.5× | 60.3 | 17.0 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 54.0 | 47.9 | 68.2 | — | 13.4 | 4.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.5 | 34.4 | 36.2 | 0.7× | 35.7 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.9 | 48.1 | 49.6 | 0.9× | 44.6 | 22.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 6.0 | 5.8 | 6.0 | — | 4.5 | 1.2 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 4.6 | 4.5 | 4.7 | 0.8× | 2.2 | 0.8 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 19.3 | 19.1 | 19.7 | 3.2× | 17.9 | 6.0 |

#### SQLite: tables with row counts

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 17.1 | 16.7 | 17.6 | — | 17.9 | 3.4 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 24.3 | 23.8 | 25.1 | 1.4× | 24.6 | 3.0 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 31.2 | 30.3 | 32.3 | 1.8× | 33.5 | 8.2 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, GitHub-hosted runner**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 5,803 | 5,407 | 5,860 | — | 781 | 4.1 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 6,436 | 5,640 | 9,230 | 1.1× | 819 | 4.3 |
| python script | 66 | 0 | 66 | +214% | all files identical | 324 | 318 | 347 | 0.1× | 324 | 7.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 5,516 | 5,130 | 5,998 | 1.0× | 710 | 7.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 3,430 | 2,990 | 3,533 | 0.6× | 1,000 | 6.4 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 196 | 181 | 199 | — | 317 | 6.4 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 3,382 | 3,206 | 3,444 | 0.6× | 942 | 6.4 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 31.5 | 30.2 | 37.6 | — | 46.9 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 31.8 | 30.3 | 34.8 | 1.0× | 55.8 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 25.3 | 24.8 | 25.9 | 0.8× | 29.0 | 13.2 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 43.2 | 41.5 | 44.5 | — | 93.8 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 31.0 | 30.8 | 31.6 | 0.7× | 31.2 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.8 | 22.5 | 25.8 | — | 22.3 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 22.9 | 22.6 | 26.9 | 1.0× | 22.3 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 16.9 | 16.8 | 18.3 | 0.7× | 17.9 | 6.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 28.2 | 27.5 | 28.5 | — | 29.0 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 16.5 | 16.3 | 16.6 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 78.1 | 51.0 | 80.4 | — | 60.3 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 93.6 | 78.6 | 94.4 | — | 64.7 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 28.4 | 27.7 | 29.4 | — | 29.0 | 5.6 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 16.7 | 16.2 | 16.9 | — | 15.6 | 5.6 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 80.8 | 77.0 | 82.0 | — | 84.8 | 6.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 93.1 | 63.3 | 94.5 | — | 73.7 | 6.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 51710?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 8.1 | 7.0 | 8.8 | — | 6.7 | 1.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 668 | 648 | 669 | — | 667 | 148.1 |
| netstat -ano | findstr ¹ | 10 | 103 | 113 | — | PID found | 16.2 | 15.2 | 17.2 | — | 24.6 | 3.4 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 114 | 111 | 117 | — | 11.2 | 1.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 759 | 746 | 771 | 6.7× | 650 | 147.6 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 44 | 53 | — | 200 OK | 45.3 | 22.7 | 60.5 | — | 6.7 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 100 | 87.6 | 110 | — | 69.2 | 12.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 66.6 | 65.3 | 70.6 | — | 49.1 | 48.3 |

#### Wait until a server answers

**Windows x64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 782 | 750 | 802 | — | 2.2 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,096 | 1,092 | 1,097 | — | 100 | 6.4 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 803 | 792 | 804 | — | 201 | 6.4 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,353 | 1,156 | 1,355 | — | 154 | 15.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,253 | 1,167 | 1,263 | — | 145 | 15.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 148 | 190 | — | 4/4 PNGs | 1,520 | 1,332 | 1,526 | — | 1,262 | 39.8 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,735 | 1,703 | 1,885 | — | 3,016 | 115.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,345 | 1,081 | 1,350 | — | 1,041 | 38.8 |
| Python Playwright script ¹ | 143 | 23 | 166 | — | 100% | 1,520 | 1,451 | 1,598 | — | 1,503 | 106.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
