# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: msedge.exe 158.0.4370.61; Playwright's browser: msedge.exe 158.0.4370.61
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Windows 11, bare metal**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 10.7 | 8.5 |
| rg --version | 7.8 | 6.7 |
| git --version | 25.8 | 24.3 |
| python -c pass | 30.8 | 27.8 |
| node -e 0 | 36.2 | 34.3 |
| bash -c : | 19.3 | 18.0 |
| powershell -NoProfile -c 0 | 185 | 176 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11, bare metal**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 105 | 98.8 | 113 | — | 65.6 | 1.0 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 106 | 95.9 | 112 | 1.0× | 66.4 | 1.0 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 266 | 251 | 284 | 2.5× | 219 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 335 | 322 | 351 | 3.2× | 312 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 14.0 | 12.4 | 15.7 | — | 7.8 | 1.0 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 69.6 | 64.2 | 78.8 | 5.0× | 49.2 | 7.6 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 48.0 | 43.9 | 54.0 | 3.4× | 32.8 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 13.5 | 12.7 | 14.9 | — | 9.4 | 1.0 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 54.3 | 51.0 | 56.7 | 4.0× | 42.2 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 74.2 | 69.2 | 80.7 | 5.5× | 56.2 | 9.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 42.3 | 40.4 | 46.1 | 3.1× | 32.0 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 17.2 | 15.8 | 18.8 | — | 26.6 | 3.5 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 16.8 | 14.3 | 20.1 | 1.0× | 32.0 | 3.6 |
| rg -n | 5 | 2,026 | 2,031 | +46% | 100% | 16.6 | 14.7 | 17.7 | 1.0× | 25.0 | 3.1 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 30.8 | 28.9 | 34.1 | 1.8× | 48.4 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 36.9 | 35.5 | 38.6 | 2.1× | 39.1 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 33.5 | 31.8 | 35.7 | 1.9× | 29.7 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 15.0 | 13.5 | 17.4 | — | 13.3 | 4.6 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 15.1 | 14.1 | 18.2 | 1.0× | 11.7 | 4.5 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 13.8 | 12.6 | 16.3 | 0.9× | 9.4 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 14.1 | 12.3 | 17.0 | 0.9× | 12.5 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 9.3 | 8.2 | 12.2 | 0.6× | 7.8 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 17.2 | 14.7 | 18.8 | — | 13.3 | 4.7 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 28.8 | 26.9 | 31.3 | 1.7× | 18.8 | 5.9 |
| python script | 60 | 528 | 588 | +25% | 100% | 41.6 | 39.9 | 44.7 | 2.4× | 30.5 | 6.3 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 9.5 | 8.2 | 10.3 | — | 5.5 | 1.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 14.2 | 12.8 | 15.9 | 1.5× | 8.6 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 10.2 | 9.0 | 11.2 | 1.1× | 9.4 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 44.5 | 42.8 | 47.8 | 4.7× | 39.8 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 41.1 | 37.0 | 42.8 | 4.3× | 34.4 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 9.6 | 8.8 | 10.1 | — | 3.9 | 1.0 |
| python script | 60 | 15 | 75 | +188% | 100% | 43.8 | 41.6 | 45.1 | 4.6× | 33.6 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 100% | 40.3 | 38.1 | 42.3 | 4.2× | 39.1 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 54.2 | 50.9 | 57.1 | — | 18.8 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 79.8 | 74.0 | 85.0 | 1.5× | 36.7 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 71.3 | 67.7 | 80.1 | 1.3× | 35.9 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 9.7 | 8.3 | 11.2 | — | 4.7 | 1.0 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 11.9 | 10.4 | 13.1 | 1.2× | 9.4 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 100% | 40.7 | 37.8 | 43.7 | 4.2× | 31.2 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 9.9 | 9.0 | 10.9 | — | 6.2 | 1.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 22.9 | 21.4 | 25.7 | 2.3× | 14.1 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 100% | 39.9 | 38.3 | 45.3 | 4.0× | 30.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 157 | 167 | base | all files identical | 54.6 | 51.1 | 58.4 | — | 138 | 2.7 |
| python script | 66 | 0 | 66 | -60% | all files identical | 107 | 96.8 | 114 | 2.0× | 78.1 | 7.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -88% | all files identical | 208 | 183 | 220 | 3.8× | 151 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | +369% | MISMATCH (no-op) | 87.0 | 81.2 | 115 | 1.6× | 115 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -85% | all files identical | 158 | 138 | 174 | 2.9× | 147 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 52.7 | 49.7 | 55.2 | — | 75.0 | 3.9 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 37.0 | 34.6 | 38.7 | 0.7× | 33.6 | 2.2 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 37.7 | 35.5 | 40.0 | 0.7× | 39.8 | 3.2 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 56.9 | 54.3 | 59.9 | — | 44.5 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +3874% | 100% | 31.3 | 29.3 | 34.7 | 0.6× | 25.0 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | +430% | 14% | 70.8 | 63.4 | 93.3 | 1.2× | 78.1 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -34% | 86% | 73.2 | 62.9 | 93.1 | 1.3× | 69.5 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | base | 100% | 58.8 | 54.9 | 63.4 | — | 46.1 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | +3925% | 100% | 32.8 | 30.1 | 34.2 | 0.6× | 23.4 | 5.9 |
| | tail -40 ¹ | 12 | 793 | 805 | +437% | 14% | 72.3 | 63.4 | 93.9 | 1.2× | 75.0 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -35% | 86% | 92.6 | 62.8 | 103 | 1.6× | 75.0 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 9.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 54.9 | 50.5 | 58.6 | 1.1× | 362 | 5.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 49.4 | 46.8 | 52.2 | — | 382 | 5.4 |
| rg -n | 5 | 41,732 | 41,737 | +47% | 100% | 49.7 | 46.0 | 52.7 | 1.0× | 386 | 4.2 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 82.3 | 80.4 | 86.6 | 1.7× | 675 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 485 | 453 | 509 | 9.8× | 446 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 414 | 397 | 448 | 8.4× | 412 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 17.2 | 15.9 | 18.0 | — | 15.6 | 5.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 17.3 | 16.1 | 20.1 | 1.0× | 11.7 | 5.0 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 14.1 | 13.1 | 15.7 | 0.8× | 9.4 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 14.1 | 12.6 | 15.9 | 0.8× | 8.6 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 9.5 | 8.4 | 10.3 | 0.6× | 7.0 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 18.9 | 17.8 | 20.0 | — | 14.1 | 5.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 30.5 | 28.6 | 32.3 | 1.6× | 24.2 | 6.0 |
| python script | 60 | 562 | 622 | +18% | 100% | 42.8 | 40.2 | 44.7 | 2.3× | 37.5 | 7.7 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 9.8 | 8.9 | 11.2 | — | 7.8 | 1.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 14.2 | 12.6 | 15.4 | 1.4× | 7.8 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 10.0 | 9.0 | 11.4 | 1.0× | 4.7 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 43.9 | 42.0 | 45.5 | 4.5× | 28.9 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 41.5 | 37.7 | 43.3 | 4.2× | 36.7 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 13.1 | 11.6 | 14.0 | — | 7.8 | 3.0 |
| python script | 60 | 175 | 235 | +26% | 100% | 46.3 | 43.2 | 48.6 | 3.5× | 38.3 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 100% | 42.5 | 39.6 | 44.4 | 3.3× | 36.7 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 62.3 | 57.8 | 66.0 | — | 35.2 | 6.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 87.9 | 83.5 | 92.8 | 1.4× | 44.5 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 81.7 | 78.0 | 85.8 | 1.3× | 41.4 | 26.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 10.0 | 9.1 | 10.8 | — | 7.0 | 1.0 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 11.6 | 10.5 | 13.1 | 1.2× | 5.5 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 100% | 40.0 | 38.3 | 42.8 | 4.0× | 33.6 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 24.2 | 22.8 | 25.2 | — | 24.2 | 3.2 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 43.1 | 40.1 | 46.7 | 1.8× | 38.3 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 100% | 55.3 | 52.4 | 59.2 | 2.3× | 43.0 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11, bare metal**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 168 | 178 | base | all files identical | 966 | 857 | 1,034 | — | 2,195 | 8.9 |
| python script | 66 | 0 | 66 | -63% | all files identical | 2,664 | 2,205 | 2,691 | 2.8× | 727 | 7.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -89% | all files identical | 5,517 | 5,309 | 5,802 | 5.7× | 1,682 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | +8825% | MISMATCH (no-op) | 233 | 213 | 242 | 0.2× | 607 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -86% | all files identical | 2,765 | 2,661 | 3,253 | 2.9× | 1,508 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 69.8 | 67.3 | 71.9 | — | 144 | 13.6 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 50.3 | 46.6 | 52.7 | 0.7× | 75.0 | 12.5 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 58.0 | 53.0 | 60.0 | 0.8× | 60.2 | 12.9 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | base | 100% | 59.6 | 57.4 | 64.9 | — | 43.8 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +67008% | 100% | 33.0 | 30.9 | 35.2 | 0.6× | 25.0 | 5.9 |
| | tail -40 ¹ | 12 | 873 | 885 | +450% | 14% | 95.3 | 77.4 | 114 | 1.6× | 92.2 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -33% | 86% | 128 | 109 | 142 | 2.2× | 88.3 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | base | 100% | 59.9 | 56.6 | 64.2 | — | 50.0 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | +66595% | 100% | 32.5 | 30.7 | 35.0 | 0.5× | 22.7 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +446% | 14% | 105 | 82.0 | 113 | 1.8× | 79.7 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -33% | 86% | 140 | 110 | 142 | 2.3× | 76.6 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 58336?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 22.1 | 19.4 | 24.5 | — | 18.0 | 2.1 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 780 | 745 | 832 | 35.3× | 612 | 102.4 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 39.2 | 36.3 | 42.5 | 1.8× | 39.1 | 6.8 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows 11, bare metal**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 19 | 27 | base | freed 9/9 | 152 | 149 | 156 | — | 39.1 | 2.1 |
| PowerShell Stop-Process | 41 | 0 | 41 | +52% | freed 9/9 | 893 | 888 | 903 | 5.9× | 564 | 102.2 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows 11, bare metal**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | base | 200 OK | 47.4 | 27.0 | 56.0 | — | 14.1 | 1.1 |
| python -m http.server | 11 | 35 | 46 | -8% | 200 OK | 160 | 134 | 178 | 3.4× | 123 | 14.1 |
| node inline server | 227 | 13 | 240 | +380% | 200 OK | 77.8 | 73.4 | 89.7 | 1.6× | 56.2 | 53.1 |

#### Wait until a server answers

**Windows 11, bare metal**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 851 | 794 | 857 | — | 14.1 | 1.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,191 | 1,179 | 1,213 | 1.4× | 120 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 871 | 838 | 899 | 1.0× | 233 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,334 | 1,322 | 1,344 | 1.6× | 103 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,238 | 1,233 | 1,258 | 1.5× | 90.6 | 12.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | base | 4/4 PNGs | 921 | 894 | 928 | — | 3,312 | 135.2 |
| Python Playwright script ¹ | 139 | 5 | 144 | -23% | 4/4 PNGs | 2,068 | 1,684 | 2,099 | 2.2× | 4,031 | 157.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 565 | 549 | 572 | — | 2,466 | 99.4 |
| Python Playwright script ¹ | 143 | 44 | 187 | +108% | 100% | 973 | 968 | 988 | 1.7× | 2,572 | 113.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
