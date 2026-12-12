# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.22; commit: c77e3d8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 6.5 | 5.6 |
| rg --version | 5.7 | 5.4 |
| git --version | 10.1 | 8.4 |
| python -c pass | 26.6 | 23.9 |
| node -e 0 | 47.9 | 41.9 |
| bash -c : | 4.9 | 4.5 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 70.2 | 56.5 | 76.0 | — | 40.9 | 4.1 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 70.8 | 63.1 | 74.9 | 1.0× | 39.6 | 4.1 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 200 | 170 | 219 | — | 172 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 390 | 362 | 429 | — | 378 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 10.4 | 7.9 | 11.0 | — | 5.3 | 4.7 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 47.5 | 40.6 | 51.9 | — | 43.2 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 28.0 | 24.2 | 34.3 | 2.7× | 25.9 | 13.9 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 7.3 | 6.9 | 10.7 | — | 4.7 | 4.6 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 34.9 | 30.4 | 38.4 | — | 31.3 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 45.6 | 42.1 | 52.8 | 6.2× | 44.0 | 17.6 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 25.6 | 23.8 | 30.2 | 3.5× | 23.0 | 13.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.5 | 12.9 | 20.2 | — | 10.4 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.1 | 15.9 | 26.7 | — | 10.9 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.5 | 12.7 | 20.9 | 0.9× | 9.4 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 17.6 | 10.5 | 24.9 | 0.9× | 13.9 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 14.1 | 11.6 | 14.8 | — | 11.3 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 13.5 | 10.1 | 16.3 | 0.7× | 10.5 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 14.4 | 11.1 | 15.1 | — | 11.2 | 8.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.9 | 10.7 | 17.4 | — | 11.1 | 8.2 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 5.0 | 3.9 | 5.7 | — | 2.9 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 5.5 | 4.5 | 6.6 | — | 3.8 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 7.4 | 5.4 | 10.1 | — | 5.4 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 13.9 | 10.9 | 14.9 | — | 11.2 | 8.0 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 13.1 | 11.9 | 14.2 | 0.9× | 11.0 | 8.0 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 5.1 | 4.5 | 7.3 | 0.4× | 3.5 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 34.4 | 24.2 | 41.2 | 2.5× | 27.6 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.9 | 4.9 | 7.0 | — | 4.1 | 3.7 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.1 | 5.5 | 8.5 | 1.0× | 5.1 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 34.7 | 26.9 | 35.9 | 5.0× | 30.4 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 51.3 | 45.8 | 58.4 | 7.5× | 49.0 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 7.0 | 5.7 | 7.3 | — | 4.4 | 3.8 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 35.0 | 28.6 | 42.3 | 5.0× | 31.3 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 57.8 | 43.3 | 74.1 | 8.2× | 52.7 | 43.3 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.3 | 9.1 | 11.5 | — | 8.1 | 4.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 28.2 | 25.4 | 29.6 | 2.7× | 24.9 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 42.4 | 39.9 | 43.7 | 4.1× | 40.2 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 5.4 | 5.1 | 6.3 | — | 3.9 | 4.5 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 13.4 | 11.6 | 14.9 | 2.5× | 10.3 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 24.0 | 22.2 | 27.0 | 4.5× | 22.2 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 6.2 | 5.4 | 8.3 | — | 4.0 | 4.5 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 26.8 | 24.8 | 34.8 | 4.3× | 21.7 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 26.3 | 24.9 | 36.7 | 4.2× | 25.8 | 14.6 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 29.1 | 20.3 | 33.7 | — | 23.4 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 31.4 | 26.0 | 34.1 | 1.1× | 27.3 | 6.3 |
| python script | 66 | 0 | 66 | -71% | all files identical | 41.2 | 37.5 | 44.7 | 1.4× | 39.0 | 14.9 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 59.7 | 51.0 | 62.1 | 2.0× | 50.9 | 16.1 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 25.7 | 23.4 | 27.8 | 0.9× | 26.2 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 31.2 | 24.3 | 36.4 | 1.1× | 26.9 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.0 | 16.1 | 19.7 | — | 13.7 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.1 | 10.5 | 12.4 | 0.6× | 9.7 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 22.5 | 16.0 | 24.8 | — | 21.8 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 10.7 | 10.2 | 13.0 | 0.5× | 9.5 | 8.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.8 | 15.5 | 17.3 | — | 18.1 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.5 | 8.3 | 8.9 | 0.5× | 6.9 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 33.3 | 26.5 | 40.7 | — | 26.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 20.6 | 19.5 | 23.4 | — | 18.5 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 25.1 | 22.7 | 31.6 | — | 25.5 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 23.7 | 23.5 | 31.6 | — | 24.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 31.5 | 29.0 | 38.1 | — | 24.4 | 12.5 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 20.4 | 19.6 | 20.5 | — | 17.5 | 12.6 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 23.8 | 21.4 | 25.1 | — | 23.2 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 22.5 | 21.2 | 26.4 | — | 22.7 | 12.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 4.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 51.4 | 45.0 | 61.6 | — | 94.4 | 7.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 49.9 | 36.8 | 53.1 | — | 81.1 | 6.3 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 47.3 | 41.0 | 48.9 | 0.9× | 79.4 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 47.8 | 38.9 | 56.8 | 1.0× | 92.4 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 646 | 594 | 799 | — | 664 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 695 | 600 | 741 | 13.9× | 649 | 1.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 17.8 | 15.8 | 18.7 | — | 14.6 | 8.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 19.4 | 16.3 | 22.1 | — | 16.8 | 8.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 7.0 | 4.7 | 8.0 | — | 3.4 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 12.6 | 9.9 | 16.5 | — | 10.2 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.4 | 8.0 | 9.7 | — | 5.7 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 16.2 | 13.9 | 16.4 | — | 12.2 | 8.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 15.7 | 13.6 | 16.0 | 1.0× | 11.8 | 8.3 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 9.4 | 8.1 | 9.5 | 0.6× | 5.9 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 28.5 | 26.1 | 29.4 | 1.8× | 23.2 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.8 | 6.9 | 7.9 | — | 3.9 | 3.7 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.0 | 5.7 | 9.7 | 1.0× | 4.3 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 29.5 | 24.5 | 30.8 | 3.8× | 24.2 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 56.2 | 46.5 | 59.6 | 7.2× | 42.9 | 43.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 10.0 | 8.0 | 13.4 | — | 6.5 | 6.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 32.0 | 27.9 | 33.9 | 3.2× | 27.0 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.0 | 46.2 | 66.3 | 5.8× | 46.6 | 44.4 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.0 | 17.1 | 20.6 | — | 14.6 | 8.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 45.2 | 41.1 | 49.4 | 2.5× | 40.0 | 16.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 57.5 | 52.9 | 126 | 3.2× | 56.6 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 10.5 | 6.6 | 10.6 | — | 5.5 | 4.5 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 20.5 | 14.8 | 27.8 | 2.0× | 15.8 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 44.8 | 30.0 | 49.9 | 4.3× | 37.8 | 14.9 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 15.5 | 11.0 | 20.3 | — | 12.1 | 6.9 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 53.9 | 40.3 | 67.6 | 3.5× | 42.8 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 48.3 | 34.4 | 49.0 | 3.1× | 38.6 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 258 | 236 | 283 | — | 331 | 12.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 238 | 232 | 277 | 0.9× | 339 | 12.6 |
| python script | 66 | 0 | 66 | -72% | all files identical | 216 | 193 | 245 | 0.8× | 206 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 377 | 334 | 478 | 1.5× | 323 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 259 | 243 | 287 | 1.0× | 257 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 263 | 220 | 281 | 1.0× | 282 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 35.5 | 32.9 | 39.0 | — | 35.4 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 27.1 | 25.9 | 35.9 | 0.8× | 32.1 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 42.9 | 40.8 | 52.5 | — | 57.2 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 30.2 | 28.8 | 32.5 | 0.7× | 35.1 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.5 | 15.7 | 21.0 | — | 20.5 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.3 | 9.0 | 10.3 | 0.6× | 7.9 | 8.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 46.6 | 36.4 | 50.8 | — | 37.6 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 29.7 | 22.7 | 36.1 | — | 25.8 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 35.8 | 29.1 | 45.9 | — | 40.1 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 32.8 | 28.3 | 40.7 | — | 35.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 34.6 | 32.1 | 38.0 | — | 31.6 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 23.5 | 22.4 | 24.7 | — | 20.7 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 38.3 | 29.5 | 41.5 | — | 37.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 29.0 | 27.3 | 33.6 | — | 33.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49203?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 8.8 | 5.5 | 9.0 | — | 5.0 | 3.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 64 | 81 | — | PID found | 18.8 | 16.1 | 45.4 | — | 16.0 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 11.1 | 8.6 | 62.8 | — | 7.2 | 3.4 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 57.5 | 38.2 | 81.7 | 5.2× | 33.3 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 11.2 | 5.6 | 20.9 | — | 7.0 | 3.5 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,010 | 20,002 | 20,028 | — | 70.4 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 93.8 | 52.5 | 103 | — | 67.4 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 954 | 855 | 991 | — | 8.0 | 3.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,197 | 1,109 | 1,239 | — | 55.0 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,009 | 822 | 1,053 | — | 99.3 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 973 | 910 | 1,073 | — | 83.2 | 25.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 900 | 807 | 922 | — | 86.8 | 25.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,062 | 1,810 | 2,111 | — | 1,870 | 192.5 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,196 | 3,005 | 3,215 | — | 3,343 | 185.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,152 | 992 | 1,173 | — | 1,634 | 189.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,762 | 1,517 | 2,084 | — | 1,911 | 182.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
