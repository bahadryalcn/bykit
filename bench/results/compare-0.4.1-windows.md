# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: msedge.exe 158.0.4370.61; Playwright's browser: msedge.exe 158.0.4370.61
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Windows 11, bare metal**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 14.4 | 12.0 |
| rg --version | 10.3 | 8.0 |
| git --version | 34.0 | 30.9 |
| python -c pass | 40.6 | 36.7 |
| node -e 0 | 47.7 | 42.7 |
| bash -c : | 24.9 | 21.0 |
| powershell -NoProfile -c 0 | 238 | 223 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11, bare metal**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 178 | 165 | 188 | — | 104 | 1.3 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 183 | 165 | 199 | 1.0× | 95.3 | 1.3 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 332 | 315 | 376 | 1.9× | 258 | 5.9 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 427 | 388 | 463 | 2.4× | 373 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 22.5 | 20.3 | 24.0 | — | 12.5 | 1.3 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 86.6 | 81.2 | 98.1 | 3.8× | 66.4 | 7.7 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 59.2 | 51.2 | 67.8 | 2.6× | 44.5 | 6.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 22.8 | 20.3 | 26.2 | — | 14.1 | 1.3 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 84.6 | 71.3 | 97.5 | 3.7× | 65.6 | 7.7 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 106 | 96.1 | 120 | 4.7× | 75.8 | 9.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 61.2 | 55.6 | 69.5 | 2.7× | 43.0 | 6.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.6s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 25.2 | 21.3 | 28.2 | 1.0× | 38.3 | 3.8 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 24.8 | 20.9 | 29.8 | — | 56.2 | 3.8 |
| rg -n | 5 | 2,026 | 2,031 | +29% | 100% | 21.4 | 19.2 | 23.9 | 0.9× | 54.7 | 3.0 |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 45.3 | 38.0 | 52.0 | 1.8× | 101 | 4.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 55.6 | 46.7 | 68.6 | 2.2× | 48.4 | 6.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 52.8 | 41.7 | 70.5 | 2.1× | 43.0 | 6.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 21.4 | 19.4 | 23.4 | — | 16.4 | 4.7 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 21.7 | 18.9 | 23.7 | 1.0× | 19.5 | 4.7 |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 18.4 | 15.4 | 21.2 | 0.9× | 13.3 | 5.8 |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 19.0 | 16.1 | 20.8 | 0.9× | 10.9 | 5.9 |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 13.0 | 11.1 | 14.6 | 0.6× | 7.0 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 22.2 | 20.0 | 23.4 | — | 18.0 | 4.7 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 38.7 | 33.5 | 43.8 | 1.7× | 28.9 | 5.9 |
| python script | 60 | 528 | 588 | +25% | 100% | 60.5 | 52.1 | 66.1 | 2.7× | 52.3 | 6.2 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 13.8 | 12.0 | 16.3 | — | 7.8 | 1.3 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 19.8 | 17.3 | 26.9 | 1.4× | 14.8 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 14.0 | 11.8 | 15.6 | 1.0× | 10.9 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 65.2 | 57.8 | 72.6 | 4.7× | 45.3 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 54.7 | 50.4 | 63.5 | 4.0× | 49.2 | 19.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 13.7 | 12.3 | 17.7 | — | 7.8 | 1.3 |
| python script | 60 | 15 | 75 | +188% | 100% | 61.5 | 55.3 | 73.4 | 4.5× | 44.5 | 7.3 |
| node -e | 40 | 14 | 54 | +108% | 100% | 55.8 | 50.4 | 64.2 | 4.1× | 48.4 | 19.5 |

#### Add one key to 8 locale files (200 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 93.4 | 81.2 | 112 | — | 44.5 | 1.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 133 | 111 | 161 | 1.4× | 61.7 | 7.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 108 | 95.3 | 121 | 1.2× | 59.4 | 18.3 |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 14.9 | 13.3 | 17.5 | — | 7.8 | 1.3 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 17.8 | 15.1 | 21.4 | 1.2× | 14.1 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 100% | 60.5 | 53.5 | 66.0 | 4.1× | 41.4 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 17.3 | 13.2 | 20.3 | — | 11.7 | 1.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 37.1 | 28.5 | 49.7 | 2.2× | 28.9 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 100% | 66.3 | 55.0 | 84.4 | 3.8× | 55.5 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 118 | 73.9 | 130 | — | 145 | 2.9 |
| python script | 66 | 0 | 66 | -88% | all files identical | 150 | 125 | 159 | 1.3× | 101 | 7.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 283 | 243 | 312 | 2.4× | 222 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | +48% | MISMATCH (no-op) | 123 | 103 | 146 | 1.0× | 143 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -95% | all files identical | 223 | 192 | 251 | 1.9× | 223 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 75.1 | 67.0 | 80.6 | — | 107 | 3.9 |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 47.6 | 42.8 | 56.7 | 0.6× | 40.6 | 2.2 |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 49.8 | 44.8 | 53.1 | 0.7× | 46.9 | 3.2 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 688 | 696 | base | 100% | 97.4 | 90.1 | 131 | — | 77.3 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +768% | 100% | 43.4 | 39.0 | 55.1 | 0.4× | 36.7 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +16% | 14% | 102 | 84.5 | 133 | 1.0× | 117 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -86% | 86% | 102 | 80.2 | 122 | 1.0× | 102 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 451 | 459 | base | 100% | 100 | 90.6 | 120 | — | 89.1 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | +1215% | 100% | 43.8 | 38.4 | 60.3 | 0.4× | 37.5 | 5.8 |
| | tail -40 ¹ | 12 | 793 | 805 | +75% | 14% | 98.4 | 83.4 | 115 | 1.0× | 96.1 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -79% | 86% | 104 | 85.6 | 122 | 1.0× | 106 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 14.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 65.2 | 56.3 | 71.8 | 1.0× | 501 | 5.5 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 63.5 | 53.4 | 72.6 | — | 487 | 5.6 |
| rg -n | 5 | 41,732 | 41,737 | +32% | 100% | 61.5 | 54.2 | 76.7 | 1.0× | 486 | 3.9 |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 100 | 88.7 | 126 | 1.6× | 865 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 649 | 564 | 729 | 10.2× | 584 | 6.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 549 | 489 | 615 | 8.6× | 546 | 6.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 23.7 | 19.9 | 26.4 | 1.0× | 18.0 | 5.0 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 23.6 | 21.5 | 27.7 | — | 21.1 | 5.0 |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 21.1 | 17.3 | 24.2 | 0.9× | 11.7 | 5.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 19.5 | 16.3 | 22.4 | 0.8× | 10.9 | 6.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 13.7 | 11.3 | 16.7 | 0.6× | 9.4 | 1.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 24.1 | 20.7 | 30.4 | — | 18.8 | 5.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 40.6 | 36.2 | 46.4 | 1.7× | 28.1 | 6.0 |
| python script | 60 | 562 | 622 | +18% | 100% | 61.6 | 50.8 | 67.1 | 2.6× | 52.3 | 7.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 12.4 | 10.6 | 14.1 | — | 7.8 | 1.3 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 19.2 | 15.4 | 21.1 | 1.5× | 19.5 | 5.8 |
| jq | 5 | 60 | 65 | +0% | 100% | 13.8 | 12.1 | 15.7 | 1.1× | 6.2 | 1.6 |
| python -c | 25 | 60 | 85 | +31% | 100% | 65.1 | 54.8 | 73.6 | 5.2× | 48.4 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 100% | 52.7 | 47.4 | 58.3 | 4.2× | 49.2 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 17.2 | 15.2 | 19.5 | — | 11.7 | 3.1 |
| python script | 60 | 175 | 235 | +26% | 100% | 65.2 | 58.1 | 73.8 | 3.8× | 57.8 | 7.9 |
| node -e | 40 | 174 | 214 | +15% | 100% | 57.6 | 50.3 | 62.5 | 3.3× | 52.3 | 20.9 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 102 | 89.9 | 111 | — | 48.4 | 6.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 132 | 123 | 137 | 1.3× | 66.4 | 8.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 117 | 110 | 122 | 1.1× | 66.4 | 26.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 14.6 | 10.3 | 17.2 | — | 10.9 | 1.3 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 16.2 | 13.4 | 17.7 | 1.1× | 12.5 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 100% | 58.6 | 49.7 | 68.9 | 4.0× | 46.9 | 6.2 |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 29.6 | 27.2 | 31.9 | — | 27.3 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 52.0 | 46.5 | 54.0 | 1.8× | 41.4 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 100% | 68.9 | 61.2 | 77.7 | 2.3× | 59.4 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11, bare metal**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 1,297 | 1,082 | 1,480 | — | 2,570 | 8.7 |
| python script | 66 | 0 | 66 | -96% | all files identical | 3,548 | 3,205 | 3,677 | 2.7× | 998 | 7.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 8,389 | 6,428 | 8,538 | 6.5× | 2,404 | 6.1 |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | +982% | MISMATCH (no-op) | 287 | 267 | 332 | 0.2× | 812 | 6.1 |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -98% | all files identical | 3,985 | 3,711 | 4,710 | 3.1× | 2,027 | 6.1 |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 93.3 | 82.9 | 97.6 | — | 195 | 13.2 |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 66.5 | 60.2 | 71.3 | 0.7× | 98.4 | 12.6 |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 76.0 | 68.0 | 80.2 | 0.8× | 105 | 12.9 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 752 | 760 | base | 100% | 98.8 | 92.4 | 104 | — | 75.8 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +14116% | 100% | 42.9 | 38.7 | 47.3 | 0.4× | 38.3 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +16% | 14% | 112 | 98.5 | 121 | 1.1× | 94.5 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 155 | 124 | 172 | 1.6× | 94.5 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 496 | 504 | base | 100% | 104 | 94.7 | 110 | — | 94.5 | 5.9 |
| raw output | 4 | 108,042 | 108,046 | +21338% | 100% | 46.8 | 40.2 | 50.3 | 0.4× | 31.2 | 5.8 |
| | tail -40 ¹ | 12 | 873 | 885 | +76% | 14% | 115 | 99.4 | 126 | 1.1× | 111 | 6.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 159 | 139 | 171 | 1.5× | 102 | 6.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 55551?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 33.0 | 31.0 | 35.3 | — | 35.9 | 2.4 |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 1,269 | 1,218 | 1,294 | 38.5× | 809 | 103.1 |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 60.4 | 56.1 | 65.4 | 1.8× | 51.6 | 6.8 |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows 11, bare metal**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 29 | 37 | base | freed 9/9 | 185 | 180 | 196 | — | 74.2 | 2.4 |
| PowerShell Stop-Process | 41 | 0 | 41 | +11% | freed 9/9 | 1,382 | 1,357 | 1,406 | 7.5× | 836 | 102.9 |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows 11, bare metal**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 39 | 48 | base | 200 OK | 49.9 | 36.7 | 67.3 | — | 14.1 | 1.3 |
| python -m http.server | 11 | 35 | 46 | -4% | 200 OK | 221 | 200 | 233 | 4.4× | 159 | 14.0 |
| node inline server | 227 | 13 | 240 | +400% | 200 OK | 92.7 | 81.0 | 113 | 1.9× | 64.1 | 52.8 |

#### Wait until a server answers

**Windows 11, bare metal**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 1,128 | 1,121 | 1,134 | — | 10.9 | 1.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,228 | 1,214 | 1,232 | 1.1× | 186 | 6.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 937 | 921 | 959 | 0.8× | 356 | 6.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,369 | 1,352 | 1,376 | 1.2× | 119 | 12.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,272 | 1,257 | 1,276 | 1.1× | 111 | 12.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 143 | 185 | base | 4/4 PNGs | 1,005 | 994 | 1,024 | — | 3,788 | 133.9 |
| Python Playwright script ¹ | 139 | 5 | 144 | -22% | 4/4 PNGs | 2,435 | 2,042 | 2,517 | 2.4× | 4,788 | 155.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 703 | 688 | 705 | — | 3,409 | 111.0 |
| Python Playwright script ¹ | 143 | 44 | 187 | +108% | 100% | 1,210 | 1,184 | 1,221 | 1.7× | 3,053 | 114.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
