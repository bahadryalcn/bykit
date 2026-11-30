# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.3.0; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: msedge.exe 158.0.4370.45; Playwright's browser: msedge.exe 158.0.4370.45
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Windows 11, bare metal**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 18.4 | 14.7 |
| rg --version | 17.3 | 13.9 |
| git --version | 37.2 | 33.6 |
| python -c pass | 37.1 | 33.1 |
| node -e 0 | 55.3 | 49.2 |
| bash -c : | 29.3 | 26.6 |
| powershell -NoProfile -c 0 | 240 | 224 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11, bare metal**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 194 | 168 | 212 | — |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 187 | 167 | 224 | 1.0× |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 357 | 331 | 409 | 1.8× |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 488 | 460 | 519 | 2.5× |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 26.0 | 20.9 | 29.1 | — |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 71.7 | 60.8 | 82.0 | 2.8× |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 53.3 | 46.7 | 60.1 | 2.0× |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11, bare metal**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 23.4 | 18.4 | 27.0 | — |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 65.3 | 54.1 | 72.5 | 2.8× |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 80.6 | 68.0 | 90.8 | 3.4× |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 52.2 | 42.8 | 58.4 | 2.2× |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.8s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 30.4 | 27.0 | 39.6 | 1.1× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 28.4 | 25.4 | 37.1 | — |
| rg -n | 5 | 2,026 | 2,031 | +29% | 100% | 29.8 | 24.6 | 32.0 | 1.0× |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 45.3 | 39.9 | 55.5 | 1.6× |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 51.0 | 45.2 | 58.8 | 1.8× |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 51.7 | 44.8 | 56.8 | 1.8× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 23.4 | 20.1 | 26.4 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 23.4 | 19.9 | 30.0 | 1.0× |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 26.1 | 20.8 | 28.7 | 1.1× |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 24.3 | 20.9 | 26.3 | 1.0× |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 18.4 | 15.4 | 22.1 | 0.8× |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 24.0 | 20.2 | 28.3 | — |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 48.6 | 44.4 | 52.6 | 2.0× |
| python script | 60 | 528 | 588 | +25% | 100% | 51.2 | 43.7 | 56.4 | 2.1× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 19.1 | 15.5 | 21.2 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 24.8 | 20.6 | 29.3 | 1.3× |
| jq | 5 | 60 | 65 | +0% | 100% | 20.5 | 16.9 | 26.5 | 1.1× |
| python -c | 25 | 60 | 85 | +31% | 100% | 52.1 | 47.4 | 57.8 | 2.7× |
| node -e | 19 | 59 | 78 | +20% | 100% | 61.1 | 54.5 | 65.8 | 3.2× |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 20.0 | 16.4 | 23.3 | — |
| python script | 60 | 15 | 75 | +188% | 100% | 54.8 | 42.0 | 60.1 | 2.7× |
| node -e | 40 | 14 | 54 | +108% | 100% | 66.3 | 61.1 | 71.0 | 3.3× |

#### Add one key to 8 locale files (200 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 81.7 | 68.1 | 108 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 91.7 | 81.0 | 99.3 | 1.1× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 63.8 | 54.6 | 69.3 | 0.8× |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 20.4 | 15.7 | 24.5 | — |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 24.6 | 19.0 | 28.9 | 1.2× |
| python script | 55 | 125 | 180 | +42% | 100% | 52.1 | 40.4 | 54.6 | 2.6× |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 19.7 | 16.6 | 23.1 | — |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 51.2 | 45.1 | 53.3 | 2.6× |
| python script | 71 | 9 | 80 | +264% | 100% | 54.3 | 46.4 | 59.9 | 2.8× |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 147 | 131 | 186 | — |
| python script | 66 | 0 | 66 | -88% | all files identical | 150 | 129 | 173 | 1.0× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 409 | 335 | 429 | 2.8× |
| rg -l | xargs sed -i ¹ | 20 | 763 | 783 | +48% | MISMATCH (no-op) | 145 | 127 | 154 | 1.0× |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -95% | all files identical | 322 | 284 | 342 | 2.2× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 82.4 | 73.7 | 94.5 | — |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 50.4 | 45.8 | 54.6 | 0.6× |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 51.0 | 45.9 | 57.4 | 0.6× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | base | 100% | 99.2 | 85.8 | 104 | — |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 40.7 | 34.3 | 45.4 | 0.4× |
| | tail -40 ¹ | 12 | 793 | 805 | +16% | 14% | 106 | 94.2 | 123 | 1.1× |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -86% | 86% | 94.6 | 89.5 | 112 | 1.0× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 452 | 460 | base | 100% | 97.1 | 90.4 | 104 | — |
| raw output | 4 | 6,034 | 6,038 | +1213% | 100% | 39.5 | 35.3 | 46.4 | 0.4× |
| | tail -40 ¹ | 12 | 793 | 805 | +75% | 14% | 100.0 | 85.3 | 120 | 1.0× |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -79% | 86% | 109 | 87.9 | 121 | 1.1× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 10.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 67.0 | 59.2 | 73.1 | 1.1× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 61.9 | 55.4 | 68.4 | — |
| rg -n | 5 | 41,732 | 41,737 | +32% | 100% | 90.0 | 75.6 | 105 | 1.5× |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 104 | 93.8 | 120 | 1.7× |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 563 | 506 | 641 | 9.1× |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 538 | 458 | 588 | 8.7× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 23.9 | 20.3 | 27.1 | 0.9× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 25.8 | 22.1 | 28.5 | — |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 23.8 | 21.8 | 27.4 | 0.9× |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 24.4 | 21.7 | 28.1 | 0.9× |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 21.1 | 15.9 | 22.6 | 0.8× |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 26.2 | 20.8 | 29.5 | — |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 55.0 | 49.0 | 62.5 | 2.1× |
| python script | 60 | 562 | 622 | +18% | 100% | 51.0 | 46.0 | 55.8 | 1.9× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 16.6 | 13.7 | 22.1 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 25.1 | 19.7 | 28.3 | 1.5× |
| jq | 5 | 60 | 65 | +0% | 100% | 18.6 | 16.0 | 22.3 | 1.1× |
| python -c | 25 | 60 | 85 | +31% | 100% | 50.3 | 42.8 | 57.4 | 3.0× |
| node -e | 19 | 59 | 78 | +20% | 100% | 59.9 | 54.2 | 67.0 | 3.6× |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 22.5 | 17.4 | 25.2 | — |
| python script | 60 | 175 | 235 | +26% | 100% | 54.0 | 49.7 | 59.0 | 2.4× |
| node -e | 40 | 174 | 214 | +15% | 100% | 65.3 | 52.9 | 78.0 | 2.9× |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 96.0 | 84.7 | 102 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 108 | 94.8 | 118 | 1.1× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 73.4 | 66.1 | 77.5 | 0.8× |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 20.5 | 16.5 | 23.2 | — |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 24.3 | 20.0 | 29.8 | 1.2× |
| python script | 55 | 141 | 196 | +37% | 100% | 51.5 | 44.5 | 57.1 | 2.5× |

#### SQLite: tables with row counts

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 35.5 | 30.9 | 38.7 | — |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 72.0 | 66.3 | 77.1 | 2.0× |
| python script | 71 | 10 | 81 | +252% | 100% | 68.7 | 60.6 | 75.7 | 1.9× |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11, bare metal**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 1,845 | 1,793 | 1,890 | — |
| python script | 66 | 0 | 66 | -96% | all files identical | 639 | 599 | 664 | 0.3× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 4,520 | 4,332 | 4,758 | 2.4× |
| rg -l | xargs sed -i ¹ | 20 | 15,866 | 15,886 | +982% | MISMATCH (no-op) | 333 | 306 | 340 | 0.2× |
| rg -l --path-separator // | xargs sed -i ¹ | 25 | 0 | 25 | -98% | all files identical | 4,062 | 3,984 | 4,328 | 2.2× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist · rg -l --path-separator // | xargs sed -i: the working form of the arm above in Git Bash

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 102 | 92.7 | 106 | — |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 68.6 | 62.7 | 74.4 | 0.7× |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 78.3 | 71.7 | 81.0 | 0.8× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 752 | 760 | base | 100% | 101 | 90.0 | 106 | — |
| raw output | 4 | 108,040 | 108,044 | +14116% | 100% | 42.5 | 37.8 | 45.5 | 0.4× |
| | tail -40 ¹ | 12 | 873 | 885 | +16% | 14% | 114 | 87.1 | 131 | 1.1× |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 161 | 143 | 170 | 1.6× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 496 | 504 | base | 100% | 99.1 | 92.2 | 106 | — |
| raw output | 4 | 108,042 | 108,046 | +21338% | 100% | 42.4 | 36.5 | 45.3 | 0.4× |
| | tail -40 ¹ | 12 | 873 | 885 | +76% | 14% | 128 | 97.5 | 140 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 164 | 137 | 173 | 1.7× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57239?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 39.1 | 34.2 | 44.3 | — |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 1,131 | 1,037 | 1,344 | 28.9× |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 73.1 | 57.6 | 82.0 | 1.9× |
| lsof -i | — | — | — | — | skipped: Linux/macOS only | — | — | — | — |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

**Windows 11, bare metal**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 29 | 37 | base | freed 9/9 | 212 | 201 | 215 | — |
| PowerShell Stop-Process | 41 | 0 | 41 | +11% | freed 9/9 | 1,395 | 1,352 | 1,419 | 6.6× |
| lsof -t | xargs kill | — | — | — | — | skipped: Linux/macOS only | — | — | — | — |

#### Serve a fixture directory: start → first HTTP 200

**Windows 11, bare metal**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | base | 200 OK | 61.6 | 47.4 | 69.1 | — |
| python -m http.server | 11 | 35 | 46 | -8% | 200 OK | 195 | 177 | 209 | 3.2× |
| node inline server | 227 | 13 | 240 | +380% | 200 OK | 130 | 88.7 | 147 | 2.1× |

#### Wait until a server answers

**Windows 11, bare metal**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 1,131 | 1,127 | 1,137 | — |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,270 | 1,231 | 1,288 | 1.1× |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 869 | 795 | 959 | 0.8× |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,354 | 1,329 | 1,366 | 1.2× |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 1,260 | 1,235 | 1,277 | 1.1× |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 145 | 187 | base | 4/4 PNGs | 1,119 | 1,054 | 1,131 | — |
| Python Playwright script ¹ | 139 | 5 | 144 | -23% | 4/4 PNGs | 2,063 | 1,972 | 2,070 | 1.8× |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 806 | 722 | 831 | — |
| Python Playwright script ¹ | 143 | 44 | 187 | +108% | 100% | 1,310 | 1,176 | 1,387 | 1.6× |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
