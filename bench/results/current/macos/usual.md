# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 8.0 | 6.1 |
| rg --version | 7.5 | 4.5 |
| git --version | 13.1 | 8.4 |
| python -c pass | 29.3 | 24.3 |
| node -e 0 | 55.3 | 51.9 |
| bash -c : | 5.9 | 5.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 72.8 | 60.8 | 84.1 | — | 41.4 | 4.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 65.7 | 58.9 | 74.3 | 0.9× | 40.8 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 203 | 186 | 225 | — | 170 | 13.1 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 425 | 397 | 449 | — | 378 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 8.1 | 7.6 | 10.1 | — | 5.1 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 46.4 | 41.4 | 48.2 | — | 41.7 | 15.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 29.5 | 27.8 | 29.8 | 3.6× | 26.3 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 8.5 | 7.5 | 9.1 | — | 5.2 | 4.7 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 39.0 | 36.5 | 40.8 | — | 34.8 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 52.4 | 50.2 | 54.4 | 6.2× | 48.8 | 17.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 29.1 | 27.4 | 29.9 | 3.4× | 25.9 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 20.8 | 18.2 | 21.7 | — | 10.4 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.9 | 12.5 | 20.1 | — | 9.3 | 5.8 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 18.1 | 14.2 | 24.3 | 0.9× | 8.6 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 26.5 | 23.3 | 27.7 | 1.3× | 13.5 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 15.0 | 14.0 | 15.8 | — | 10.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 14.5 | 13.4 | 18.1 | 0.7× | 10.6 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 15.1 | 13.3 | 19.1 | — | 11.3 | 8.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 15.6 | 14.0 | 16.9 | — | 11.2 | 8.4 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 7.0 | 6.4 | 7.1 | — | 2.8 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 8.5 | 7.2 | 8.9 | — | 4.4 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.4 | 8.7 | 9.9 | — | 5.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 12.0 | 11.3 | 12.6 | — | 10.1 | 8.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 13.7 | 11.3 | 14.2 | 1.1× | 10.0 | 8.3 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 5.9 | 5.0 | 8.7 | 0.5× | 3.5 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 28.3 | 26.1 | 30.8 | 2.4× | 24.7 | 14.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 5.3 | 6.5 | — | 4.0 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 6.0 | 5.4 | 6.7 | 1.0× | 4.5 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 30.3 | 27.5 | 32.4 | 5.3× | 26.6 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 45.2 | 42.9 | 49.7 | 7.9× | 46.9 | 43.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.3 | 6.8 | 8.7 | — | 4.4 | 3.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 30.6 | 27.9 | 33.8 | 3.7× | 26.3 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 56.6 | 49.3 | 57.9 | 6.8× | 48.5 | 43.2 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.4 | 10.7 | 15.8 | — | 9.5 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 36.0 | 34.0 | 39.5 | 2.9× | 33.3 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.5 | 46.3 | 53.3 | 4.1× | 46.6 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 9.5 | 8.6 | 10.0 | — | 5.4 | 4.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 23.8 | 17.2 | 27.7 | 2.5× | 14.1 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 36.1 | 30.2 | 45.2 | 3.8× | 28.2 | 14.9 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 9.0 | 8.1 | 12.0 | — | 5.5 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 35.3 | 32.4 | 40.5 | 3.9× | 25.1 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 38.9 | 33.1 | 39.4 | 4.3× | 29.8 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 29.0 | 23.6 | 35.7 | — | 20.8 | 6.6 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 30.2 | 22.2 | 32.8 | 1.0× | 22.4 | 6.5 |
| python script | 66 | 0 | 66 | -71% | all files identical | 45.7 | 38.7 | 51.4 | 1.6× | 40.2 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 66.0 | 56.2 | 83.2 | 2.3× | 53.9 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 29.1 | 23.8 | 55.8 | 1.0× | 26.8 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 61.3 | 30.7 | 67.2 | 2.1× | 28.5 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 37.4 | 22.5 | 42.5 | — | 18.2 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 26.9 | 23.5 | 31.6 | 0.7× | 13.5 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 35.4 | 25.1 | 66.3 | — | 35.5 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 22.0 | 17.4 | 33.0 | 0.6× | 17.2 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 43.4 | 30.0 | 48.5 | — | 40.4 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 20.7 | 17.3 | 23.9 | 0.5× | 16.4 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 35.7 | 30.2 | 40.4 | — | 30.6 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 27.1 | 26.4 | 29.1 | — | 24.7 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 29.9 | 28.1 | 39.7 | — | 35.1 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 33.4 | 26.1 | 44.0 | — | 32.7 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 41.1 | 37.0 | 54.3 | — | 33.6 | 12.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 32.9 | 29.8 | 40.9 | — | 29.2 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 36.5 | 29.1 | 40.5 | — | 31.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 35.2 | 26.9 | 44.3 | — | 35.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 4.6s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 59.8 | 56.7 | 70.9 | — | 109 | 7.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 56.9 | 40.7 | 60.9 | — | 103 | 6.5 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 49.1 | 36.5 | 60.3 | 0.9× | 87.4 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 55.6 | 44.6 | 81.6 | 1.0× | 116 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 690 | 593 | 757 | — | 694 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 658 | 630 | 694 | 11.6× | 667 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 16.3 | 13.8 | 17.6 | — | 14.1 | 8.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 15.9 | 13.5 | 17.1 | — | 14.1 | 8.7 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 4.3 | 3.8 | 6.5 | — | 2.9 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 8.4 | 7.6 | 10.7 | — | 7.5 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 7.1 | 5.4 | 8.5 | — | 5.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 13.5 | 13.0 | 14.2 | — | 12.3 | 8.7 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 13.3 | 12.8 | 14.7 | 1.0× | 11.8 | 8.7 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 7.2 | 6.7 | 7.9 | 0.5× | 5.6 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 26.1 | 23.1 | 28.8 | 1.9× | 24.9 | 14.7 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.2 | 5.0 | 5.9 | — | 3.8 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.6 | 5.0 | 6.0 | 1.1× | 4.1 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 24.7 | 23.0 | 26.1 | 4.7× | 22.7 | 14.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 40.1 | 39.5 | 41.5 | 7.7× | 39.8 | 43.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 7.1 | 6.9 | 7.4 | — | 5.5 | 6.1 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 25.6 | 24.4 | 26.0 | 3.6× | 22.6 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 41.5 | 39.8 | 42.1 | 5.9× | 40.4 | 44.3 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 16.6 | 14.9 | 18.6 | — | 15.3 | 8.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.1 | 35.3 | 44.2 | 2.5× | 37.8 | 15.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 49.5 | 47.5 | 55.4 | 3.0× | 49.7 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 6.1 | 5.9 | 7.2 | — | 4.3 | 4.6 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 13.9 | 11.6 | 15.5 | 2.3× | 10.9 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 26.1 | 24.4 | 26.7 | 4.3× | 23.2 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 9.5 | 8.9 | 9.6 | — | 7.7 | 7.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 33.3 | 30.4 | 33.5 | 3.5× | 27.7 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 26.3 | 24.4 | 27.1 | 2.8× | 23.8 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 423 | 310 | 449 | — | 526 | 12.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 346 | 215 | 389 | 0.8× | 478 | 12.8 |
| python script | 66 | 0 | 66 | -72% | all files identical | 266 | 193 | 301 | 0.6× | 251 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 518 | 295 | 771 | 1.2× | 458 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 371 | 289 | 467 | 0.9× | 367 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 356 | 289 | 388 | 0.8× | 415 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 56.1 | 45.2 | 59.1 | — | 52.2 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 38.1 | 34.2 | 48.8 | 0.7× | 45.7 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 74.6 | 52.1 | 87.3 | — | 96.4 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 47.6 | 32.1 | 77.6 | 0.6× | 50.6 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 28.7 | 20.7 | 30.4 | — | 28.2 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 16.3 | 11.0 | 18.9 | 0.6× | 13.2 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 61.8 | 47.3 | 64.7 | — | 45.4 | 12.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 43.8 | 32.2 | 54.3 | — | 37.9 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 44.0 | 40.8 | 46.7 | — | 49.2 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 47.2 | 34.1 | 49.9 | — | 47.1 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 47.3 | 43.0 | 51.8 | — | 36.8 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 26.7 | 26.0 | 30.0 | — | 24.1 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 36.8 | 31.0 | 46.4 | — | 43.7 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 39.5 | 27.4 | 42.3 | — | 42.2 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49203?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.9 | 6.9 | 8.8 | — | 5.7 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 25.0 | 19.1 | 28.0 | — | 21.3 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 75.0 | 24.1 | 103 | — | 8.8 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 35.9 | 29.2 | 37.4 | 0.5× | 33.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 54 | 63 | — | 200 OK | 12.1 | 6.4 | 20.5 | — | 9.0 | 3.6 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,008 | 20,007 | 20,021 | — | 79.3 | 22.7 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 109 | 55.7 | 111 | — | 83.8 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 937 | 861 | 959 | — | 7.5 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,310 | 1,169 | 1,355 | — | 58.5 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 869 | 851 | 992 | — | 102 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 978 | 857 | 1,025 | — | 98.2 | 25.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 999 | 889 | 1,073 | — | 98.6 | 25.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 158 | 200 | — | 4/4 PNGs | 2,612 | 2,048 | 2,774 | — | 2,732 | 192.5 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 4,435 | 3,476 | 4,705 | — | 4,726 | 184.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,474 | 1,266 | 1,676 | — | 2,150 | 192.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,084 | 1,482 | 2,129 | — | 2,233 | 180.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
