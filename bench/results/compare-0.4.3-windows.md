# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 79a1540; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: msedge.exe 158.0.4370.61; Playwright's browser: msedge.exe 158.0.4370.61
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Windows 11, bare metal**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 10.6 | 8.5 |
| rg --version | 8.9 | 7.2 |
| git --version | 29.4 | 25.7 |
| python -c pass | 35.8 | 31.4 |
| node -e 0 | 44.4 | 36.5 |
| bash -c : | 20.5 | 18.4 |
| powershell -NoProfile -c 0 | 214 | 201 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11, bare metal**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 124 | 114 | 135 | — | 70.3 | 1.0 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 122 | 111 | 131 | 1.0× | 74.2 | 1.0 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 310 | 293 | 324 | 2.5× | 248 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 381 | 364 | 406 | 3.1× | 329 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 16.1 | 13.4 | 18.4 | — | 8.6 | 1.0 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 80.2 | 70.4 | 91.8 | 5.0× | 55.5 | 7.6 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 51.5 | 45.0 | 60.5 | 3.2× | 44.5 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 15.9 | 13.3 | 17.7 | — | 7.8 | 1.0 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 65.9 | 59.7 | 70.1 | 4.1× | 50.0 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 87.5 | 83.0 | 92.4 | 5.5× | 67.2 | 9.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 51.5 | 48.6 | 54.8 | 3.2× | 43.8 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.8s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 20.9 | 19.0 | 21.8 | — | 35.9 | 3.6 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 18.8 | 17.1 | 22.6 | 0.9× | 42.2 | 3.6 |
| rg -n | 5 | 2,026 | 2,031 | +46% | 100% | 19.8 | 16.8 | 22.0 | 0.9× | 18.0 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 35.6 | 33.3 | 38.1 | 1.7× | 84.4 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 43.0 | 39.6 | 45.9 | 2.1× | 36.7 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 40.3 | 36.5 | 44.5 | 1.9× | 32.8 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 18.3 | 16.0 | 21.5 | — | 14.1 | 4.6 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 18.4 | 16.6 | 20.9 | 1.0× | 14.1 | 4.5 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 17.6 | 15.6 | 19.7 | 1.0× | 11.7 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 17.9 | 15.6 | 19.8 | 1.0× | 12.5 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 11.3 | 9.9 | 13.1 | 0.6× | 4.7 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 18.5 | 16.1 | 23.1 | — | 15.6 | 4.7 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 35.2 | 31.5 | 38.3 | 1.9× | 22.7 | 5.9 |
| python script | 60 | 528 | 588 | +25% | 100% | 53.4 | 47.1 | 59.1 | 2.9× | 44.5 | 6.3 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 11.0 | 9.3 | 12.8 | — | 5.5 | 1.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 17.4 | 14.1 | 18.7 | 1.6× | 13.3 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 12.6 | 10.1 | 14.4 | 1.1× | 10.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 54.4 | 49.1 | 57.6 | 4.9× | 39.8 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 48.6 | 43.8 | 52.0 | 4.4× | 46.1 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 11.3 | 9.8 | 13.1 | — | 7.8 | 1.0 |
| python script | 60 | 15 | 75 | +188% | 100% | 53.1 | 48.8 | 61.8 | 4.7× | 37.5 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 100% | 49.7 | 45.3 | 53.8 | 4.4× | 43.8 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 64.9 | 58.8 | 70.8 | — | 26.6 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 92.8 | 84.3 | 100 | 1.4× | 47.7 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 85.1 | 79.7 | 89.6 | 1.3× | 49.2 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 10.9 | 9.7 | 12.3 | — | 7.0 | 1.0 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 13.4 | 11.6 | 15.3 | 1.2× | 10.9 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 100% | 48.3 | 41.8 | 51.6 | 4.4× | 39.1 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 11.0 | 9.7 | 14.5 | — | 9.4 | 1.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 27.9 | 24.5 | 29.1 | 2.5× | 21.9 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 100% | 49.6 | 42.6 | 53.3 | 4.5× | 41.4 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 68.2 | 58.6 | 74.3 | — | 120 | 2.6 |
| python script | 66 | 0 | 66 | +230% | all files identical | 129 | 117 | 139 | 1.9× | 83.6 | 7.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 258 | 220 | 270 | 3.8× | 201 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | +3815% | MISMATCH (no-op) | 97.6 | 80.5 | 110 | 1.4× | 120 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +25% | all files identical | 196 | 164 | 216 | 2.9× | 183 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 63.2 | 56.5 | 67.3 | — | 89.8 | 3.9 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 44.7 | 39.5 | 47.8 | 0.7× | 39.8 | 2.2 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 45.1 | 40.4 | 48.4 | 0.7× | 40.6 | 3.2 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 55.2 | 50.8 | 60.9 | — | 50.8 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +3900% | 100% | 37.6 | 32.7 | 40.9 | 0.7× | 26.6 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +433% | 14% | 88.1 | 71.9 | 102 | 1.6× | 91.4 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -34% | 86% | 81.3 | 75.5 | 107 | 1.5× | 81.2 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | base | 100% | 55.0 | 48.3 | 58.8 | — | 39.1 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | +3925% | 100% | 37.5 | 34.6 | 38.7 | 0.7× | 29.7 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +437% | 14% | 85.4 | 75.2 | 99.8 | 1.6× | 85.9 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -35% | 86% | 89.2 | 75.9 | 105 | 1.6× | 85.2 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 11.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 59.9 | 55.0 | 63.2 | 1.1× | 411 | 5.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 55.8 | 51.2 | 60.1 | — | 482 | 5.5 |
| rg -n | 5 | 41,732 | 41,737 | +47% | 100% | 56.4 | 50.7 | 58.1 | 1.0× | 427 | 4.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 93.9 | 86.9 | 97.0 | 1.7× | 834 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 521 | 494 | 548 | 9.3× | 470 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 439 | 423 | 449 | 7.9× | 430 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 20.4 | 18.5 | 21.9 | — | 15.6 | 5.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 20.8 | 18.5 | 22.8 | 1.0× | 13.3 | 5.0 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 17.4 | 15.2 | 19.6 | 0.9× | 11.7 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 17.5 | 15.7 | 20.2 | 0.9× | 10.9 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 11.7 | 10.1 | 13.8 | 0.6× | 6.2 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 20.2 | 18.2 | 22.4 | — | 14.8 | 5.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 33.1 | 30.4 | 35.8 | 1.6× | 22.7 | 6.0 |
| python script | 60 | 562 | 622 | +18% | 100% | 47.3 | 43.6 | 51.8 | 2.3× | 35.2 | 7.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 10.5 | 9.0 | 11.4 | — | 4.7 | 1.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 15.8 | 14.6 | 16.8 | 1.5× | 11.7 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 11.1 | 10.1 | 13.1 | 1.1× | 8.6 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 51.9 | 48.1 | 54.8 | 4.9× | 41.4 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 45.8 | 40.9 | 48.4 | 4.3× | 41.4 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 13.9 | 12.3 | 15.5 | — | 7.0 | 3.0 |
| python script | 60 | 175 | 235 | +26% | 100% | 53.0 | 49.6 | 56.8 | 3.8× | 39.1 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 100% | 49.1 | 44.2 | 52.7 | 3.5× | 46.1 | 20.8 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 73.1 | 63.9 | 78.0 | — | 42.2 | 6.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 109 | 98.9 | 114 | 1.5× | 60.9 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 95.9 | 86.1 | 104 | 1.3× | 56.2 | 26.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 12.0 | 9.9 | 15.6 | — | 7.8 | 1.0 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 15.2 | 12.3 | 16.6 | 1.3× | 8.6 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 100% | 49.8 | 45.6 | 56.4 | 4.1× | 36.7 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 26.3 | 24.2 | 30.6 | — | 22.7 | 3.2 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 49.1 | 44.5 | 52.8 | 1.9× | 38.3 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 100% | 65.5 | 55.2 | 68.0 | 2.5× | 50.0 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11, bare metal**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 1,664 | 1,030 | 1,776 | — | 2,289 | 9.0 |
| python script | 66 | 0 | 66 | +214% | all files identical | 3,558 | 2,976 | 3,630 | 2.1× | 900 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 7,520 | 6,954 | 7,629 | 4.5× | 1,939 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | +75548% | MISMATCH (no-op) | 254 | 234 | 267 | 0.2× | 691 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | +19% | all files identical | 3,967 | 3,372 | 4,407 | 2.4× | 1,822 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 78.0 | 74.3 | 84.0 | — | 150 | 13.6 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 56.6 | 52.6 | 61.2 | 0.7× | 68.8 | 12.6 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 63.3 | 58.5 | 68.5 | 0.8× | 80.5 | 12.9 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | base | 100% | 55.2 | 50.8 | 57.9 | — | 43.8 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | +66185% | 100% | 37.8 | 34.1 | 41.5 | 0.7× | 30.5 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +443% | 14% | 98.0 | 82.3 | 109 | 1.8× | 94.5 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -34% | 86% | 153 | 130 | 157 | 2.8× | 94.5 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | base | 100% | 54.4 | 50.6 | 56.5 | — | 40.6 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | +65782% | 100% | 36.9 | 33.1 | 41.2 | 0.7× | 28.9 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | +440% | 14% | 98.4 | 87.8 | 112 | 1.8× | 89.1 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -34% | 86% | 150 | 128 | 156 | 2.7× | 97.7 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57725?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 28.6 | 26.5 | 30.7 | — | 20.3 | 2.3 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 4,252 | 4,124 | 4,352 | 148.8× | 662 | 102.9 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 49.5 | 47.1 | 54.4 | 1.7× | 48.4 | 6.8 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows 11, bare metal**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 9/9 | 178 | 166 | 180 | — | 50.8 | 2.3 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 9/9 | 4,259 | 4,236 | 4,299 | 23.9× | 652 | 102.7 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows 11, bare metal**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | base | 200 OK | 39.7 | 33.4 | 52.5 | — | 7.8 | 1.1 |
| python -m http.server | 11 | 35 | 46 | -6% | 200 OK | 175 | 164 | 182 | 4.4× | 127 | 14.1 |
| node inline server | 227 | 13 | 240 | +390% | 200 OK | 78.9 | 72.1 | 94.7 | 2.0× | 62.5 | 53.0 |

#### Wait until a server answers

**Windows 11, bare metal**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 878 | 841 | 891 | — | 29.7 | 1.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,198 | 1,188 | 1,212 | 1.4× | 150 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 897 | 856 | 919 | 1.0× | 319 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,349 | 1,342 | 1,360 | 1.5× | 98.4 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,251 | 1,238 | 1,261 | 1.4× | 111 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 143 | 185 | base | 4/4 PNGs | 973 | 950 | 1,024 | — | 3,941 | 158.1 |
| Python Playwright script ¹ | 139 | 5 | 144 | -22% | 4/4 PNGs | 2,203 | 1,764 | 2,230 | 2.3× | 4,500 | 155.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 614 | 606 | 649 | — | 3,094 | 100.6 |
| Python Playwright script ¹ | 143 | 44 | 187 | +108% | 100% | 1,032 | 991 | 1,056 | 1.7× | 2,709 | 113.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
