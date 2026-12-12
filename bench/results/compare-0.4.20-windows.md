# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.20; commit: 92a03b7 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: msedge.exe 158.0.4370.61; Playwright's browser: msedge.exe 158.0.4370.61
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 5 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Windows 11 x64, local release candidate, shared host**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.6 | 8.4 |
| rg --version | 8.3 | 7.0 |
| git --version | 27.0 | 24.6 |
| python -c pass | 31.9 | 31.4 |
| node -e 0 | 42.1 | 40.8 |
| bash -c : | 19.2 | 18.0 |
| powershell -NoProfile -c 0 | 206 | 199 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11 x64, local release candidate, shared host**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 161 | 132 | 188 | — | 87.5 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 145 | 130 | 149 | 0.9× | 71.9 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | -22% | 7/8 (1 EOL damage) | 267 | 254 | 272 | 1.7× | 256 | 5.8 |
| node script ¹ | 1,330 | 238 | 1,568 | +22% | 7/8 | 391 | 384 | 393 | 2.4× | 322 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | -25% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11 x64, local release candidate, shared host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 17.8 | 17.0 | 18.9 | — | 9.4 | 1.1 |
| python PyYAML script | 57 | 0 | 57 | +84% | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 58.0 | 55.0 | 66.5 | 3.3× | 65.6 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 38.2 | 37.8 | 44.7 | 2.2× | 34.4 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11 x64, local release candidate, shared host**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 18.6 | 17.9 | 19.7 | — | 12.5 | 1.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +55% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 54.2 | 53.1 | 56.1 | 2.9× | 46.9 | 7.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 76.8 | 72.3 | 77.4 | 4.1× | 75.0 | 9.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 43.8 | 42.6 | 47.9 | 2.4× | 31.2 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 19.0 | 17.9 | 20.7 | — | 15.6 | 3.7 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 18.6 | 17.7 | 20.4 | 1.0× | 12.5 | 3.7 |
| rg -n | 5 | 2,026 | 2,031 | +46% | 100% | 17.9 | 16.8 | 18.2 | 0.9× | 40.6 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 33.3 | 32.4 | 35.8 | 1.7× | 106 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 44.8 | 42.8 | 44.9 | 2.4× | 34.4 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 43.4 | 41.2 | 47.2 | 2.3× | 34.4 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 18.8 | 17.1 | 18.9 | — | 15.6 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 17.5 | 16.8 | 18.0 | 0.9× | 15.6 | 4.8 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 15.7 | 14.8 | 15.9 | 0.8× | 12.5 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 15.5 | 14.5 | 16.8 | 0.8× | 9.4 | 6.0 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 10.8 | 9.7 | 11.0 | 0.6× | 9.4 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 19.9 | 18.9 | 20.6 | — | 15.6 | 4.8 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 33.0 | 32.2 | 34.2 | 1.7× | 28.1 | 5.8 |
| python script | 60 | 528 | 588 | +25% | 100% | 43.1 | 40.6 | 45.7 | 2.2× | 34.4 | 6.2 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 10.5 | 9.5 | 12.1 | — | 12.5 | 1.2 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 16.6 | 15.1 | 16.6 | 1.6× | 6.2 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 11.9 | 9.6 | 12.0 | 1.1× | 3.1 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 43.6 | 41.7 | 44.6 | 4.1× | 43.8 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 100% | 51.7 | 49.7 | 52.2 | 4.9× | 40.6 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 12.8 | 11.0 | 13.9 | — | 0.0 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 100% | 58.6 | 48.0 | 62.6 | 4.6× | 53.1 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 100% | 55.6 | 52.2 | 59.3 | 4.4× | 59.4 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 39.7 | 33.1 | 40.5 | — | 40.6 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 50.2 | 43.2 | 51.8 | 1.3× | 59.4 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 52.0 | 49.3 | 54.5 | 1.3× | 46.9 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 11.0 | 9.8 | 11.9 | — | 3.1 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 13.8 | 12.8 | 14.5 | 1.3× | 9.4 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 100% | 44.8 | 39.1 | 47.7 | 4.1× | 40.6 | 6.1 |

#### SQLite: tables with row counts

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 10.1 | 9.2 | 11.4 | — | 6.2 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 26.3 | 25.2 | 26.8 | 2.6× | 12.5 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 100% | 42.3 | 40.4 | 46.1 | 4.2× | 37.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 119 | 107 | 124 | — | 159 | 3.0 |
| python script | 66 | 0 | 66 | -71% | all files identical | 84.7 | 78.4 | 89.6 | 0.7× | 78.1 | 7.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 196 | 149 | 197 | 1.6× | 178 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | +243% | MISMATCH (no-op) | 113 | 80.9 | 118 | 0.9× | 138 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -89% | all files identical | 170 | 140 | 182 | 1.4× | 153 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (8 modified files)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 59.0 | 52.8 | 86.8 | — | 93.8 | 3.8 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 45.9 | 40.9 | 46.3 | 0.8× | 37.5 | 2.1 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 47.6 | 44.6 | 48.2 | 0.8× | 46.9 | 3.1 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | base | 100% | 41.3 | 40.9 | 41.7 | — | 37.5 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +3848% | 100% | 31.6 | 30.2 | 32.2 | 0.8× | 37.5 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +426% | 14% | 85.3 | 61.9 | 88.7 | 2.1× | 93.8 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -35% | 86% | 65.3 | 62.8 | 91.9 | 1.6× | 78.1 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 45.8 | 42.0 | 47.2 | — | 43.8 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | +3872% | 100% | 31.2 | 30.3 | 34.8 | 0.7× | 31.2 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +430% | 14% | 89.9 | 85.6 | 94.8 | 2.0× | 68.8 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -36% | 86% | 82.5 | 75.3 | 95.1 | 1.8× | 90.6 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 27.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 61.8 | 54.5 | 62.4 | 1.1× | 478 | 5.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 56.6 | 49.6 | 56.8 | — | 359 | 5.9 |
| rg -n | 5 | 41,732 | 41,737 | +47% | 100% | 52.3 | 49.0 | 52.8 | 0.9× | 359 | 3.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 108 | 96.1 | 121 | 1.9× | 641 | 35.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 569 | 542 | 591 | 10.1× | 559 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 581 | 478 | 587 | 10.3× | 522 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 18.9 | 18.5 | 19.3 | — | 12.5 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 19.6 | 19.1 | 19.8 | 1.0× | 12.5 | 5.1 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 16.4 | 15.5 | 16.4 | 0.9× | 12.5 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 16.6 | 14.4 | 17.5 | 0.9× | 9.4 | 6.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 11.5 | 9.8 | 42.0 | 0.6× | 0.0 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 19.6 | 19.1 | 20.7 | — | 25.0 | 5.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 36.0 | 30.5 | 66.2 | 1.8× | 18.8 | 6.0 |
| python script | 60 | 562 | 622 | +18% | 100% | 44.1 | 42.7 | 45.2 | 2.2× | 43.8 | 7.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 9.1 | 8.9 | 10.3 | — | 12.5 | 1.1 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 15.3 | 13.5 | 16.6 | 1.7× | 12.5 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 10.6 | 10.0 | 10.7 | 1.2× | 6.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 43.7 | 42.1 | 46.0 | 4.8× | 40.6 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 48.8 | 47.9 | 50.3 | 5.4× | 40.6 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 13.3 | 11.2 | 15.0 | — | 3.1 | 3.1 |
| python script | 60 | 175 | 235 | +26% | 100% | 46.8 | 43.1 | 47.7 | 3.5× | 37.5 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 100% | 50.8 | 48.9 | 51.3 | 3.8× | 46.9 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 53.8 | 41.4 | 53.9 | — | 43.8 | 6.6 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 62.4 | 60.5 | 64.1 | 1.2× | 62.5 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 66.1 | 59.7 | 72.6 | 1.2× | 65.6 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 11.0 | 10.0 | 11.1 | — | 9.4 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 14.1 | 13.8 | 15.3 | 1.3× | 3.1 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 100% | 43.7 | 42.6 | 45.1 | 4.0× | 31.2 | 6.1 |

#### SQLite: tables with row counts

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 35.6 | 27.0 | 58.1 | — | 28.1 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 65.0 | 54.0 | 83.9 | 1.8× | 40.6 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 100% | 64.6 | 59.1 | 75.1 | 1.8× | 62.5 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11 x64, local release candidate, shared host**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 2,026 | 1,853 | 2,037 | — | 2,197 | 10.4 |
| python script | 66 | 0 | 66 | -72% | all files identical | 699 | 619 | 748 | 0.3× | 669 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 2,045 | 1,823 | 2,082 | 1.0× | 1,856 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | +6547% | MISMATCH (no-op) | 267 | 241 | 275 | 0.1× | 678 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -90% | all files identical | 1,374 | 1,222 | 1,500 | 0.7× | 1,725 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (60 modified files)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 89.3 | 76.6 | 92.4 | — | 150 | 13.5 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 66.1 | 61.3 | 68.2 | 0.7× | 122 | 12.5 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 76.3 | 74.6 | 78.3 | 0.9× | 90.6 | 12.9 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | base | 100% | 50.5 | 47.8 | 50.5 | — | 40.6 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +66185% | 100% | 36.8 | 34.3 | 36.9 | 0.7× | 28.1 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +443% | 14% | 89.5 | 86.9 | 102 | 1.8× | 90.6 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -34% | 86% | 147 | 138 | 154 | 2.9× | 84.4 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 158 | 166 | base | 100% | 53.6 | 48.2 | 57.2 | — | 50.0 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | +64988% | 100% | 44.9 | 35.1 | 60.0 | 0.8× | 34.4 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +433% | 14% | 139 | 107 | 143 | 2.6× | 116 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -34% | 86% | 140 | 136 | 140 | 2.6× | 106 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57338?

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 30.4 | 28.3 | 33.2 | — | 28.1 | 2.5 |
| PowerShell Get-NetTCPConnection | 49 | 42 | 91 | +435% | PID found | 1,682 | 1,627 | 1,730 | 55.3× | 716 | 103.2 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 55.7 | 50.9 | 56.6 | 1.8× | 62.5 | 6.9 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows 11 x64, local release candidate, shared host**

5 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 6/6 | 183 | 183 | 196 | — | 59.4 | 2.6 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 6/6 | 1,882 | 1,701 | 1,884 | 10.3× | 747 | 102.8 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows 11 x64, local release candidate, shared host**

5 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | base | 200 OK | 51.3 | 35.3 | 66.8 | — | 6.2 | 1.2 |
| python -m http.server | 11 | 35 | 46 | -8% | 200 OK | 138 | 129 | 161 | 2.7× | 138 | 14.1 |
| node inline server | 227 | 13 | 240 | +380% | 200 OK | 91.0 | 70.8 | 97.1 | 1.8× | 56.2 | 52.9 |

#### Wait until a server answers

**Windows 11 x64, local release candidate, shared host**

5 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 805 | 794 | 884 | — | 28.1 | 1.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,195 | 1,158 | 1,224 | 1.5× | 150 | 6.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 896 | 808 | 938 | 1.1× | 338 | 6.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,336 | 1,315 | 1,353 | 1.7× | 134 | 12.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,247 | 1,217 | 1,251 | 1.5× | 125 | 12.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11 x64, local release candidate, shared host**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | base | 4/4 PNGs | 1,165 | 1,052 | 1,337 | — | 4,047 | 126.1 |
| Python Playwright script ¹ | 139 | 5 | 144 | -23% | 4/4 PNGs | 2,342 | 2,104 | 2,763 | 2.0× | 5,191 | 150.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows 11 x64, local release candidate, shared host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 906 | 805 | 929 | — | 3,281 | 96.7 |
| Python Playwright script ¹ | 143 | 44 | 187 | +108% | 100% | 1,566 | 1,393 | 1,606 | 1.7× | 3,466 | 116.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
