# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 10.6 | 5.9 |
| rg --version | 9.5 | 5.0 |
| git --version | 14.5 | 9.4 |
| python -c pass | 33.2 | 29.1 |
| node -e 0 | 69.0 | 48.6 |
| bash -c : | 7.9 | 6.0 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 118 | 77.5 | 130 | — | 66.2 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 111 | 81.4 | 130 | 0.9× | 66.2 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 333 | 226 | 356 | — | 260 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 574 | 516 | 702 | — | 538 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 13.4 | 10.9 | 15.9 | — | 7.3 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 65.7 | 59.3 | 67.9 | — | 58.4 | 15.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 41.9 | 37.0 | 50.9 | 3.1× | 37.2 | 14.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 16.3 | 12.5 | 22.4 | — | 9.6 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 63.0 | 51.5 | 68.7 | — | 55.7 | 15.4 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 85.0 | 69.2 | 88.0 | 5.2× | 75.8 | 17.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 52.1 | 38.4 | 71.1 | 3.2× | 42.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.5s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 26.2 | 25.6 | 27.0 | — | 18.6 | 6.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 23.7 | 17.9 | 27.7 | — | 13.3 | 5.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 25.2 | 20.5 | 26.5 | 1.1× | 16.7 | 4.6 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 23.2 | 19.3 | 33.9 | 1.0× | 23.8 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 25.7 | 15.4 | 27.9 | — | 18.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 24.4 | 16.9 | 30.9 | 1.0× | 19.7 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 21.5 | 20.2 | 28.1 | — | 16.9 | 8.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 21.7 | 16.6 | 23.9 | — | 15.4 | 8.3 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 9.2 | 5.7 | 10.2 | — | 5.3 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 9.1 | 6.7 | 12.8 | — | 6.6 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 11.9 | 7.7 | 17.9 | — | 8.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 20.8 | 17.4 | 29.4 | — | 20.0 | 8.2 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 22.9 | 17.6 | 28.0 | 1.1× | 19.9 | 8.3 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 10.1 | 7.7 | 13.1 | 0.5× | 6.4 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 43.4 | 35.5 | 50.1 | 2.1× | 38.2 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.0 | 7.3 | 18.0 | — | 7.2 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.6 | 6.2 | 12.6 | 0.9× | 6.8 | 2.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 46.9 | 38.7 | 50.2 | 4.3× | 40.7 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 70.4 | 55.4 | 75.1 | 6.4× | 61.1 | 43.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.5 | 6.1 | 10.2 | — | 5.4 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 47.1 | 36.1 | 49.9 | 5.0× | 37.3 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 72.2 | 62.3 | 85.5 | 7.6× | 62.4 | 43.2 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 19.4 | 12.2 | 21.6 | — | 13.1 | 5.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 45.1 | 38.6 | 46.7 | 2.3× | 41.5 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 58.6 | 52.2 | 67.7 | 3.0× | 58.7 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 12.7 | 10.2 | 16.1 | — | 6.7 | 4.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 24.8 | 20.5 | 29.2 | 1.9× | 18.4 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 52.0 | 38.9 | 54.1 | 4.1× | 39.8 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 15.0 | 9.3 | 16.0 | — | 8.7 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 48.1 | 43.3 | 51.9 | 3.2× | 37.5 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 51.8 | 44.8 | 58.3 | 3.4× | 47.0 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 54.6 | 46.3 | 58.6 | — | 40.4 | 6.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 48.7 | 39.8 | 55.7 | 0.9× | 38.5 | 6.6 |
| python script | 66 | 0 | 66 | -71% | all files identical | 63.6 | 57.5 | 70.7 | 1.2× | 59.1 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 87.7 | 78.8 | 107 | 1.6× | 80.2 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 48.4 | 36.7 | 51.2 | 0.9× | 44.2 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 44.7 | 39.8 | 76.0 | 0.8× | 43.9 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 28.2 | 24.0 | 36.0 | — | 20.4 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 18.6 | 11.8 | 21.8 | 0.7× | 13.8 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 31.8 | 26.5 | 34.7 | — | 34.0 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 20.0 | 15.8 | 28.2 | 0.6× | 14.6 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 32.0 | 20.4 | 37.4 | — | 32.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.8 | 10.6 | 20.9 | 0.4× | 12.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 41.4 | 35.6 | 51.0 | — | 35.3 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 34.7 | 23.6 | 42.6 | — | 26.7 | 13.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 46.2 | 35.8 | 63.3 | — | 35.3 | 13.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 47.0 | 33.7 | 58.4 | — | 39.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 45.2 | 36.6 | 52.7 | — | 34.3 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 31.8 | 28.7 | 32.8 | — | 24.2 | 12.6 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 42.3 | 37.6 | 49.7 | — | 35.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 37.3 | 33.1 | 45.2 | — | 35.5 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 6.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 79.2 | 53.5 | 84.4 | — | 136 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 67.6 | 53.8 | 75.1 | — | 134 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 69.5 | 51.3 | 79.0 | 1.0× | 128 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 70.2 | 65.8 | 90.4 | 1.0× | 148 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 782 | 736 | 807 | — | 773 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 827 | 745 | 869 | 12.2× | 816 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 21.2 | 18.4 | 23.1 | — | 17.8 | 8.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 20.2 | 17.3 | 22.3 | — | 17.3 | 8.7 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 7.3 | 5.5 | 8.4 | — | 4.4 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 10.5 | 8.9 | 14.4 | — | 9.6 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.3 | 7.5 | 12.0 | — | 7.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 17.6 | 13.7 | 21.8 | — | 15.7 | 8.6 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 15.5 | 13.8 | 21.3 | 0.9× | 15.3 | 8.6 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 8.0 | 7.2 | 8.3 | 0.5× | 5.8 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 42.7 | 29.9 | 52.1 | 2.4× | 37.4 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.6 | 5.9 | 9.4 | — | 5.8 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.3 | 7.6 | 18.5 | 1.1× | 7.8 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 40.7 | 35.5 | 41.7 | 4.7× | 34.9 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 73.2 | 59.5 | 82.8 | 8.5× | 71.9 | 43.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.1 | 9.0 | 13.3 | — | 10.5 | 6.1 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 35.4 | 34.6 | 47.0 | 2.9× | 33.9 | 15.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 67.9 | 57.1 | 80.0 | 5.6× | 65.4 | 44.4 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 25.6 | 18.3 | 29.9 | — | 19.9 | 8.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 54.4 | 44.5 | 68.9 | 2.1× | 51.8 | 16.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 69.1 | 55.7 | 84.5 | 2.7× | 72.1 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 8.1 | 6.0 | 9.1 | — | 5.0 | 4.6 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 14.2 | 13.7 | 19.2 | 1.8× | 12.2 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 28.4 | 26.0 | 29.0 | 3.5× | 25.9 | 14.6 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 13.0 | 11.5 | 13.4 | — | 10.5 | 7.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 42.6 | 41.5 | 45.0 | 3.3× | 36.2 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 35.9 | 33.8 | 36.3 | 2.8× | 32.3 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 375 | 348 | 398 | — | 506 | 13.1 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 369 | 299 | 440 | 1.0× | 488 | 12.7 |
| python script | 66 | 0 | 66 | -72% | all files identical | 271 | 193 | 296 | 0.7× | 248 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 533 | 454 | 561 | 1.4× | 430 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 368 | 310 | 417 | 1.0× | 350 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 323 | 291 | 350 | 0.9× | 386 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 41.3 | 35.0 | 42.0 | — | 48.6 | 8.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 30.8 | 29.6 | 35.6 | 0.7× | 42.4 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 58.5 | 54.3 | 64.9 | — | 83.1 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 38.2 | 36.2 | 39.2 | 0.7× | 46.3 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.3 | 18.6 | 29.0 | — | 26.8 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.2 | 10.8 | 12.6 | 0.5× | 10.0 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 48.9 | 39.4 | 51.7 | — | 38.7 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 29.8 | 26.1 | 33.8 | — | 27.6 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 42.9 | 33.3 | 48.4 | — | 46.3 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 37.0 | 33.7 | 46.2 | — | 44.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 168 | 176 | — | 100% | 42.8 | 37.5 | 45.6 | — | 34.4 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 28.8 | 27.8 | 29.4 | — | 25.0 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 37.1 | 34.4 | 37.4 | — | 41.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 33.5 | 31.4 | 37.6 | — | 39.7 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49205?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 6.5 | 6.1 | 7.0 | — | 4.8 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 62 | 79 | — | PID found | 20.4 | 17.8 | 22.6 | — | 17.3 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 95.6 | 28.6 | 102 | — | 8.5 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 38.7 | 29.4 | 43.4 | 0.4× | 34.9 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 19.2 | 7.5 | 24.2 | — | 12.2 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,018 | 20,004 | 20,022 | — | 110 | 22.7 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 125 | 107 | 161 | — | 108 | 45.4 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 975 | 796 | 990 | — | 6.6 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,247 | 1,225 | 1,312 | — | 55.2 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 878 | 788 | 981 | — | 94.1 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 904 | 800 | 941 | — | 93.2 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 870 | 807 | 930 | — | 90.8 | 25.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,201 | 2,028 | 2,573 | — | 2,400 | 194.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,869 | 3,180 | 4,349 | — | 4,489 | 185.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,282 | 1,128 | 1,329 | — | 1,916 | 189.8 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,812 | 1,748 | 2,577 | — | 2,275 | 180.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
