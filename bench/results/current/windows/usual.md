# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.31; commit: 80923ca; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 159.0.8154.59; Playwright's browser: chrome.exe 159.0.8154.59
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**Windows x64, local host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.8 | 8.5 |
| rg --version | 7.2 | 6.9 |
| git --version | 23.8 | 23.4 |
| python -c pass | 22.6 | 21.9 |
| node -e 0 | 38.4 | 36.3 |
| bash -c : | 20.1 | 17.0 |
| powershell -NoProfile -c 0 | 183 | 169 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows x64, local host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 281 | 132 | 302 | — | 51.3 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 133 | 124 | 137 | 0.5× | 62.5 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 217 | 203 | 242 | — | 172 | 5.8 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 364 | 340 | 493 | — | 328 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 14.7 | 14.2 | 15.5 | — | 6.7 | 1.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 39.9 | 37.3 | 43.8 | — | 35.7 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 29.9 | 25.4 | 31.5 | 2.0× | 17.9 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows x64, local host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 15.5 | 14.7 | 26.8 | — | 4.5 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 35.6 | 32.6 | 37.2 | — | 29.0 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 45.4 | 42.9 | 46.4 | 2.9× | 42.4 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 27.3 | 26.6 | 29.0 | 1.8× | 22.3 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.4 | 16.4 | 19.4 | — | 20.1 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.9 | 16.2 | 19.1 | — | 13.4 | 1.9 |
| rg -n | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 17.4 | 14.8 | 17.9 | 1.0× | 29.0 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 32.6 | 28.9 | 35.6 | 1.9× | 62.5 | 4.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 37.2 | 34.5 | 37.8 | — | 33.5 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 37.7 | 35.8 | 166 | 2.2× | 31.2 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 10.7 | 10.0 | 12.6 | — | 6.7 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.5 | 9.6 | 165 | — | 8.9 | 1.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 15.8 | 14.3 | 16.5 | — | 11.2 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 17.0 | 15.1 | 17.6 | — | 13.4 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.3 | 9.5 | 10.7 | — | 4.5 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 11.9 | 10.6 | 12.0 | — | 11.2 | 1.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 12.6 | 11.6 | 15.3 | 1.1× | 6.7 | 1.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 14.0 | 11.0 | 15.5 | 1.2× | 8.9 | 1.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 18.5 | 15.6 | 19.3 | 1.6× | 13.4 | 5.9 |
| python script | 60 | 399 | 459 | +11% | 9/9 runs | 35.7 | 33.4 | 36.6 | 3.0× | 24.6 | 6.3 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 12.6 | 9.5 | 165 | — | 2.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 13.8 | 11.4 | 166 | 1.1× | 6.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 190 | 35.1 | 200 | 15.1× | 35.7 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 56.4 | 48.8 | 63.1 | 4.5× | 49.1 | 19.0 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 163 | 11.8 | 204 | — | 6.7 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 44.1 | 36.5 | 48.0 | 0.3× | 40.2 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 206 | 58.2 | 221 | 1.3× | 53.6 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 35.1 | 28.0 | 205 | — | 22.3 | 1.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.9 | 38.6 | 42.4 | 1.2× | 31.2 | 7.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.2 | 46.0 | 52.3 | 1.4× | 42.4 | 18.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 13.2 | 9.2 | 14.2 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | +10% | 9/9 runs | 14.0 | 12.4 | 17.6 | 1.1× | 11.2 | 1.4 |
| python script | 55 | 125 | 180 | +59% | 9/9 runs | 32.7 | 32.1 | 205 | 2.5× | 31.2 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.8 | 9.7 | 159 | — | 6.7 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 148 | 23.5 | 191 | 13.7× | 24.6 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 31.0 | 29.0 | 32.7 | 2.9× | 26.8 | 6.1 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 63.7 | 60.0 | 78.4 | — | 93.8 | 3.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 67.5 | 56.3 | 178 | 1.1× | 143 | 3.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 65.0 | 57.1 | 68.2 | 1.0× | 64.7 | 7.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 237 | 211 | 320 | 3.7× | 98.2 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 151 | 129 | 326 | 2.4× | 214 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | — | failed: nonzero exit | 93.0 | 83.8 | 472 | — | 176 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 154 | 110 | 259 | 2.4× | 167 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 40.4 | 37.3 | 44.0 | — | 37.9 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 193 | 40.2 | 209 | 4.8× | 33.5 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 38.7 | 36.1 | 43.7 | 1.0× | 42.4 | 2.1 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 45.2 | 40.4 | 246 | — | 82.6 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 198 | 36.4 | 208 | 4.4× | 60.3 | 2.1 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 37.8 | 28.7 | 38.7 | — | 22.3 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 36.3 | 32.3 | 38.3 | 1.0× | 31.2 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 33.9 | 26.4 | 40.9 | 0.9× | 37.9 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 42.6 | 38.7 | 65.6 | — | 42.4 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 29.5 | 27.5 | 32.9 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 236 | 76.7 | 257 | — | 91.5 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 94.0 | 62.2 | 234 | — | 143 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 46.0 | 37.1 | 203 | — | 35.7 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 29.2 | 26.9 | 32.6 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | — | 14% | 90.1 | 66.6 | 235 | — | 127 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 92.2 | 64.0 | 234 | — | 136 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 27.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 122 | 64.0 | 160 | — | 393 | 4.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 56.7 | 44.4 | 184 | — | 308 | 4.3 |
| rg -n | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 103 | 50.6 | 246 | 1.8× | 382 | 3.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 107 | 94.9 | 370 | 1.9× | 696 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 630 | 489 | 867 | — | 616 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 527 | 437 | 989 | 9.3× | 589 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 14.9 | 12.5 | 15.8 | — | 15.6 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 15.0 | 12.6 | 16.3 | — | 8.9 | 2.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 18.8 | 17.8 | 20.6 | — | 15.6 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 19.7 | 17.6 | 23.4 | — | 11.2 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 12.9 | 12.3 | 14.0 | — | 11.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 16.6 | 12.6 | 200 | — | 6.7 | 2.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 15.3 | 13.6 | 16.2 | 0.9× | 13.4 | 2.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 15.1 | 13.2 | 20.5 | 0.9× | 13.4 | 2.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 20.2 | 16.3 | 22.8 | 1.2× | 13.4 | 5.9 |
| python script | 60 | 425 | 485 | +10% | 9/9 runs | 42.9 | 36.6 | 46.8 | 2.6× | 37.9 | 7.6 |

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.6 | 9.9 | 13.1 | — | 2.2 | 1.1 |
| jq | 5 | 60 | 65 | +0% | 9/9 runs | 11.8 | 10.4 | 12.4 | 1.0× | 13.4 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 39.9 | 37.7 | 41.8 | 3.4× | 40.2 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.2 | 49.3 | 59.3 | 4.8× | 40.2 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 15.9 | 13.4 | 17.2 | — | 8.9 | 2.9 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 39.8 | 38.5 | 44.6 | 2.5× | 35.7 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 57.8 | 52.5 | 60.3 | 3.6× | 46.9 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 51.0 | 39.3 | 232 | — | 33.5 | 4.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 56.6 | 52.8 | 248 | 1.1× | 49.1 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 226 | 61.7 | 237 | 4.4× | 64.7 | 26.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 12.8 | 12.0 | 13.6 | — | 8.9 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | +9% | 9/9 runs | 16.4 | 14.8 | 18.6 | 1.3× | 8.9 | 1.5 |
| python script | 55 | 141 | 196 | +52% | 9/9 runs | 41.6 | 38.2 | 46.7 | 3.2× | 37.9 | 6.2 |

#### SQLite: tables with row counts

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 32.6 | 29.5 | 36.6 | — | 24.6 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 55.7 | 51.9 | 66.4 | 1.7× | 40.2 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 59.1 | 52.9 | 64.4 | 1.8× | 46.9 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows x64, local host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 871 | 766 | 905 | — | 1,821 | 7.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 876 | 740 | 1,112 | 1.0× | 1,594 | 7.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 545 | 505 | 658 | 0.6× | 527 | 7.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 3,983 | 3,841 | 4,256 | 4.6× | 1,417 | 8.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 1,782 | 1,480 | 2,164 | 2.0× | 1,571 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | — | failed: nonzero exit | 344 | 198 | 599 | — | 699 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 1,266 | 1,175 | 1,320 | 1.5× | 1,422 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 44.5 | 42.4 | 52.4 | — | 87.1 | 12.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 42.5 | 41.1 | 48.4 | 1.0× | 73.7 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 45.0 | 41.8 | 50.7 | 1.0× | 55.8 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 62.9 | 61.2 | 68.4 | — | 161 | 12.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 59.1 | 56.5 | 60.9 | 0.9× | 89.3 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 35.0 | 33.4 | 35.8 | — | 33.5 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 36.1 | 32.7 | 39.5 | 1.0× | 35.7 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 36.4 | 31.3 | 41.8 | 1.0× | 49.1 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 52.2 | 47.6 | 60.1 | — | 44.6 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 30.8 | 29.1 | 31.0 | — | 22.3 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 102 | 91.6 | 108 | — | 82.6 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 140 | 134 | 153 | — | 103 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 46.5 | 41.9 | 49.9 | — | 42.4 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 30.2 | 28.5 | 31.6 | — | 24.6 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | — | 14% | 94.3 | 77.0 | 97.4 | — | 107 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 138 | 123 | 147 | — | 118 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 54218?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 26.5 | 24.3 | 28.6 | — | 17.9 | 2.3 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | — | PID found | 1,107 | 1,063 | 1,133 | — | 705 | 129.3 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | — | PID found | 40.1 | 36.9 | 42.5 | — | 37.9 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 8/8 | 166 | 163 | 171 | — | 53.6 | 2.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 8/8 | 1,197 | 1,171 | 1,208 | 7.2× | 656 | 128.9 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows x64, local host**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 37.3 | 35.0 | 47.1 | — | 6.7 | 1.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 129 | 100 | 151 | — | 93.8 | 14.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 81.5 | 70.5 | 84.7 | — | 58.0 | 53.1 |

#### Wait until a server answers

**Windows x64, local host**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 785 | 764 | 796 | — | 24.6 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,159 | 827 | 1,339 | — | 254 | 6.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 897 | 853 | 971 | — | 324 | 6.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,304 | 813 | 1,324 | — | 84.8 | 12.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,213 | 1,198 | 1,219 | — | 93.8 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | — | 4/4 PNGs | 997 | 875 | 1,108 | — | 2,103 | 119.2 |
| Python Playwright script ¹ | 139 | 5 | 144 | — | 4/4 PNGs | 1,743 | 1,648 | 1,821 | — | 4,197 | 129.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 630 | 531 | 682 | — | 1,575 | 85.1 |
| Python Playwright script ¹ | 143 | 44 | 187 | — | 100% | 1,028 | 981 | 1,107 | — | 2,434 | 107.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
