# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.23; commit: 24d7070; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 9.8 | 7.8 |
| rg --version | 6.6 | 5.8 |
| git --version | 16.2 | 9.1 |
| python -c pass | 34.4 | 26.7 |
| node -e 0 | 70.1 | 53.1 |
| bash -c : | 8.0 | 6.4 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 125 | 100 | 132 | — | 69.3 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 103 | 79.0 | 155 | 0.8× | 61.2 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 342 | 244 | 364 | — | 253 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 614 | 569 | 620 | — | 543 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 18.4 | 12.5 | 24.7 | — | 9.2 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 64.9 | 51.5 | 72.4 | — | 58.0 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 40.9 | 36.3 | 47.2 | 2.2× | 41.9 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 19.8 | 10.3 | 24.5 | — | 8.1 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 63.8 | 44.3 | 65.7 | — | 50.7 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 76.6 | 67.4 | 83.7 | 3.9× | 67.5 | 18.1 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 47.9 | 41.0 | 52.4 | 2.4× | 39.1 | 13.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 21.2 | 18.2 | 31.3 | — | 15.6 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 20.1 | 17.7 | 31.7 | — | 15.0 | 5.8 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 22.8 | 20.7 | 33.9 | 1.1× | 15.0 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 22.2 | 16.2 | 33.1 | 1.1× | 20.9 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 24.6 | 13.8 | 29.1 | — | 18.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 17.8 | 11.9 | 19.5 | 0.9× | 13.7 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 18.3 | 12.6 | 19.8 | — | 14.4 | 8.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 16.9 | 14.8 | 19.5 | — | 13.3 | 8.1 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 6.9 | 4.7 | 9.2 | — | 4.2 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 6.8 | 5.5 | 11.4 | — | 5.0 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 8.1 | 7.1 | 10.8 | — | 5.7 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 17.9 | 13.3 | 21.3 | — | 13.9 | 8.1 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 14.2 | 12.4 | 21.6 | 0.8× | 13.3 | 8.2 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 8.6 | 6.2 | 10.0 | 0.5× | 5.3 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 40.4 | 29.6 | 42.3 | 2.3× | 33.5 | 14.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.0 | 7.4 | 10.2 | — | 5.6 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.4 | 8.2 | 16.4 | 1.0× | 6.8 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 39.6 | 34.6 | 42.0 | 4.4× | 34.3 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 61.7 | 52.3 | 71.9 | 6.8× | 55.3 | 43.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 10.7 | 6.7 | 14.0 | — | 7.1 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 44.8 | 34.4 | 57.4 | 4.2× | 39.1 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 70.3 | 53.8 | 80.7 | 6.5× | 62.2 | 43.3 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 16.1 | 14.9 | 27.5 | — | 12.9 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 52.5 | 40.4 | 98.8 | 3.3× | 43.0 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 74.0 | 64.5 | 79.4 | 4.6× | 64.4 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 10.4 | 6.8 | 12.4 | — | 6.8 | 4.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 22.2 | 18.5 | 23.6 | 2.1× | 16.6 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 42.4 | 30.6 | 44.8 | 4.1× | 34.7 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 7.2 | 6.1 | 8.9 | — | 5.2 | 4.6 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 38.9 | 31.1 | 40.6 | 5.4× | 28.6 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 34.5 | 31.5 | 47.0 | 4.8× | 34.2 | 14.6 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 41.7 | 36.8 | 46.0 | — | 34.0 | 6.6 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 41.1 | 34.7 | 42.2 | 1.0× | 33.7 | 6.5 |
| python script | 66 | 0 | 66 | -71% | all files identical | 61.6 | 48.9 | 74.3 | 1.5× | 53.1 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 101 | 80.7 | 109 | 2.4× | 77.9 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 53.5 | 37.3 | 81.9 | 1.3× | 40.8 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 66.5 | 44.8 | 68.2 | 1.6× | 40.5 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 30.3 | 22.3 | 38.9 | — | 19.0 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 28.5 | 11.9 | 35.0 | 0.9× | 17.2 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 39.6 | 28.1 | 48.1 | — | 37.3 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 18.2 | 14.8 | 23.8 | 0.5× | 15.5 | 8.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.8 | 25.4 | 43.4 | — | 30.2 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 16.2 | 10.7 | 27.9 | 0.4× | 11.6 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | — | 100% | 45.7 | 39.8 | 50.8 | — | 36.4 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 33.3 | 28.3 | 37.4 | — | 28.7 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 41.1 | 31.6 | 84.4 | — | 39.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 41.8 | 33.5 | 45.1 | — | 38.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 54.0 | 50.9 | 55.8 | — | 42.1 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 38.9 | 34.0 | 44.4 | — | 31.8 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 48.3 | 42.7 | 53.4 | — | 44.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 43.1 | 40.0 | 47.2 | — | 38.5 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 7.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 76.4 | 70.9 | 79.3 | — | 136 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 62.7 | 56.3 | 83.5 | — | 134 | 6.5 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 73.1 | 57.1 | 87.2 | 1.2× | 130 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 80.1 | 74.0 | 86.0 | 1.3× | 169 | 38.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 821 | 680 | 922 | — | 813 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 740 | 673 | 817 | 11.8× | 759 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 19.5 | 15.6 | 22.0 | — | 16.8 | 8.7 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 17.4 | 15.1 | 19.9 | — | 15.1 | 8.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.5 | 5.6 | 9.0 | — | 4.0 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 10.9 | 9.2 | 15.0 | — | 8.5 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 7.7 | 6.9 | 13.4 | — | 6.3 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 19.1 | 14.7 | 20.3 | — | 14.8 | 8.5 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 22.9 | 17.3 | 23.8 | 1.2× | 20.5 | 8.4 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 10.1 | 7.2 | 13.6 | 0.5× | 7.4 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 36.2 | 29.8 | 60.2 | 1.9× | 35.9 | 14.9 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.6 | 6.6 | 10.4 | — | 5.5 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 10.1 | 6.5 | 12.4 | 1.3× | 6.7 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 42.0 | 30.0 | 44.4 | 5.5× | 37.7 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 65.4 | 55.5 | 76.3 | 8.6× | 62.1 | 43.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 9.7 | 8.7 | 10.3 | — | 7.2 | 6.2 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 35.4 | 29.6 | 41.4 | 3.6× | 32.7 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.0 | 48.0 | 61.2 | 6.0× | 55.7 | 44.3 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 19.1 | 17.2 | 21.5 | — | 17.3 | 8.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.2 | 39.1 | 44.1 | 2.2× | 39.9 | 15.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 55.9 | 52.0 | 59.8 | 2.9× | 54.8 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 6.1 | 5.7 | 8.2 | — | 4.3 | 4.6 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 15.0 | 12.9 | 17.2 | 2.5× | 11.5 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 27.7 | 25.4 | 37.0 | 4.5× | 27.6 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 11.3 | 11.3 | 15.7 | — | 10.5 | 7.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 49.6 | 36.9 | 52.5 | 4.4× | 40.8 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 33.6 | 30.8 | 41.0 | 3.0× | 32.4 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 328 | 312 | 334 | — | 475 | 12.9 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 340 | 310 | 371 | 1.0× | 487 | 12.9 |
| python script | 66 | 0 | 66 | -72% | all files identical | 228 | 220 | 244 | 0.7× | 224 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 523 | 473 | 561 | 1.6× | 475 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 311 | 277 | 364 | 0.9× | 329 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 312 | 283 | 364 | 1.0× | 387 | 4.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 32.4 | 28.9 | 35.9 | — | 35.5 | 8.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.6 | 18.6 | 20.2 | 0.6× | 29.8 | 8.4 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 38.5 | 35.5 | 52.4 | — | 65.9 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 29.9 | 20.3 | 31.1 | 0.8× | 37.7 | 8.7 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 35.2 | 29.4 | 36.5 | — | 37.1 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 16.4 | 14.0 | 18.9 | 0.5× | 13.8 | 8.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 50.8 | 42.9 | 55.8 | — | 42.5 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 31.6 | 27.9 | 33.3 | — | 28.1 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 42.4 | 41.7 | 43.9 | — | 46.7 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 43.0 | 40.8 | 43.6 | — | 48.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 168 | 176 | — | 100% | 52.7 | 42.1 | 56.3 | — | 42.0 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 34.7 | 30.3 | 34.7 | — | 29.2 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 43.9 | 42.6 | 45.4 | — | 48.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 42.6 | 41.6 | 42.8 | — | 48.2 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49206?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.5 | 7.2 | 7.7 | — | 5.6 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 64 | 81 | — | PID found | 21.6 | 20.7 | 23.1 | — | 18.4 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 58.9 | 11.1 | 106 | — | 8.4 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 39.4 | 32.1 | 43.9 | 0.7× | 35.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 17.2 | 6.9 | 27.9 | — | 9.3 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,010 | 20,005 | 20,016 | — | 87.5 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 111 | 53.6 | 134 | — | 90.1 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 940 | 811 | 971 | — | 10.5 | 3.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,288 | 1,117 | 1,342 | — | 62.9 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 920 | 844 | 1,064 | — | 104 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 945 | 864 | 1,001 | — | 96.0 | 25.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 942 | 872 | 980 | — | 105 | 25.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,409 | 1,984 | 2,438 | — | 2,435 | 192.5 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,587 | 3,465 | 3,856 | — | 4,463 | 185.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,319 | 1,241 | 1,425 | — | 1,954 | 190.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,891 | 1,755 | 2,213 | — | 2,252 | 180.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
