# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 6.4 | 5.8 |
| rg --version | 5.5 | 4.9 |
| git --version | 10.9 | 7.8 |
| python -c pass | 26.1 | 22.1 |
| node -e 0 | 52.1 | 42.1 |
| bash -c : | 5.6 | 4.7 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 82.8 | 63.2 | 88.1 | — | 43.6 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 79.3 | 69.0 | 102 | 1.0× | 48.6 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 252 | 225 | 283 | — | 201 | 13.1 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 496 | 430 | 537 | — | 446 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 10.7 | 8.6 | 13.6 | — | 5.9 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 60.8 | 56.2 | 63.1 | — | 52.4 | 15.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 33.2 | 25.6 | 39.0 | 3.1× | 29.9 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 10.5 | 8.6 | 13.5 | — | 6.3 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 47.2 | 44.4 | 50.5 | — | 43.8 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 67.3 | 56.1 | 81.6 | 6.4× | 61.7 | 18.0 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 37.6 | 34.9 | 39.8 | 3.6× | 32.5 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 10.3 | 7.8 | 14.1 | — | 10.3 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 11.0 | 10.2 | 11.4 | — | 8.6 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.3 | 14.7 | 26.6 | 1.6× | 9.1 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 13.2 | 10.5 | 15.5 | 1.2× | 13.5 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 12.7 | 10.7 | 15.5 | — | 10.3 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 11.9 | 10.2 | 15.6 | 1.1× | 10.4 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 6.6 | 6.3 | 6.9 | — | 4.9 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.7 | 6.3 | 8.5 | — | 4.8 | 5.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.1 | 3.9 | 6.0 | — | 2.4 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 5.0 | 4.9 | 5.1 | — | 3.4 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 6.1 | 5.8 | 6.1 | — | 4.3 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.2 | 8.6 | 13.4 | — | 7.4 | 5.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.8 | 7.7 | 11.6 | 1.1× | 7.7 | 5.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 8.9 | 7.2 | 9.6 | 0.9× | 6.2 | 5.5 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 6.4 | 4.8 | 9.2 | 0.6× | 4.3 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 33.7 | 28.2 | 34.0 | 3.3× | 29.2 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.5 | 5.2 | 7.1 | — | 3.9 | 3.8 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.8 | 5.6 | 7.7 | 1.1× | 4.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 26.4 | 25.2 | 26.7 | 4.8× | 23.3 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 43.1 | 40.9 | 49.3 | 7.9× | 41.1 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.1 | 5.8 | 9.6 | — | 4.3 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 31.5 | 27.7 | 42.2 | 5.2× | 28.0 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 48.7 | 46.2 | 54.9 | 8.0× | 45.9 | 43.5 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 11.7 | 11.0 | 13.9 | — | 9.3 | 4.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 36.4 | 29.4 | 46.2 | 3.1× | 33.8 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.5 | 44.2 | 55.2 | 4.4× | 49.3 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 7.5 | 6.2 | 9.4 | — | 4.7 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 18.5 | 14.7 | 20.1 | 2.4× | 13.9 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 30.3 | 26.1 | 33.1 | 4.0× | 26.8 | 14.9 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 7.3 | 5.8 | 7.7 | — | 4.5 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 28.0 | 25.3 | 34.4 | 3.8× | 23.2 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 27.7 | 25.0 | 34.1 | 3.8× | 26.0 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 36.4 | 24.9 | 50.2 | — | 21.0 | 6.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 31.8 | 27.1 | 37.0 | 0.9× | 23.8 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 51.2 | 38.5 | 73.1 | 1.4× | 44.6 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 60.5 | 53.6 | 69.4 | 1.7× | 53.3 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 42.5 | 23.3 | 56.7 | 1.2× | 31.4 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 44.9 | 29.1 | 55.3 | 1.2× | 32.1 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.2 | 14.6 | 22.7 | — | 15.9 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 21.1 | 15.7 | 25.0 | 1.2× | 16.2 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 15.4 | 11.3 | 16.5 | 0.9× | 10.0 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 26.6 | 19.7 | 41.0 | — | 37.8 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.4 | 11.1 | 18.8 | 0.5× | 11.7 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 18.2 | 16.3 | 18.6 | — | 14.3 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 15.9 | 15.4 | 23.5 | 0.9× | 15.0 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.8 | 9.5 | 15.2 | 0.8× | 10.4 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 40.5 | 33.5 | 52.1 | — | 28.0 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 24.4 | 20.8 | 34.9 | — | 21.2 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 33.3 | 25.1 | 41.8 | — | 26.4 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 28.6 | 23.7 | 30.6 | — | 23.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 150 | 158 | — | 100% | 42.0 | 33.3 | 50.5 | — | 30.4 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 25.5 | 21.5 | 26.6 | — | 21.7 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 29.2 | 24.4 | 37.7 | — | 26.8 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 35.4 | 23.1 | 44.1 | — | 29.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 4.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 40.9 | 36.2 | 47.5 | — | 73.2 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 48.2 | 43.1 | 53.0 | — | 79.9 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 46.1 | 41.5 | 49.9 | 1.0× | 79.0 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 39.4 | 33.2 | 50.6 | 0.8× | 78.9 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 607 | 570 | 627 | — | 599 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 592 | 534 | 629 | 12.3× | 581 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 8.5 | 8.3 | 8.8 | — | 6.6 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.5 | 8.2 | 8.9 | — | 6.8 | 6.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 4.7 | 4.5 | 4.8 | — | 2.8 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 9.1 | 8.9 | 9.7 | — | 7.5 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 6.6 | 6.4 | 6.9 | — | 4.8 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 8.6 | 8.0 | 9.0 | — | 6.3 | 5.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 8.4 | 7.8 | 9.0 | 1.0× | 6.4 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 9.2 | 7.9 | 10.2 | 1.1× | 7.0 | 5.9 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 7.8 | 7.2 | 8.7 | 0.9× | 6.5 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 27.1 | 25.3 | 29.3 | 3.1× | 24.2 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.7 | 5.3 | 7.8 | — | 4.4 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.8 | 5.4 | 6.5 | 1.0× | 4.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 27.9 | 25.4 | 29.9 | 4.9× | 25.5 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 44.7 | 42.7 | 47.8 | 7.8× | 43.9 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 9.0 | 6.8 | 9.1 | — | 6.3 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 29.8 | 27.5 | 31.1 | 3.3× | 27.0 | 15.4 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 46.0 | 42.0 | 49.1 | 5.1× | 44.1 | 44.6 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.9 | 12.9 | 16.0 | — | 13.2 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 34.4 | 32.5 | 36.1 | 2.5× | 34.9 | 15.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 47.8 | 43.1 | 52.9 | 3.4× | 50.8 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 5.2 | 5.0 | 5.6 | — | 3.6 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 12.0 | 11.2 | 12.2 | 2.3× | 9.6 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 23.3 | 20.6 | 25.6 | 4.4× | 20.9 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 9.6 | 9.1 | 11.9 | — | 8.4 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 32.8 | 31.2 | 40.0 | 3.4× | 29.3 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 26.7 | 24.9 | 34.1 | 2.8× | 25.7 | 16.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 338 | 225 | 377 | — | 457 | 8.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 330 | 202 | 429 | 1.0× | 443 | 8.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 270 | 185 | 306 | 0.8× | 269 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 529 | 293 | 858 | 1.6× | 491 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 375 | 253 | 521 | 1.1× | 379 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 300 | 222 | 405 | 0.9× | 397 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 48.3 | 41.1 | 51.8 | — | 52.6 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 46.7 | 43.1 | 55.1 | 1.0× | 55.6 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 37.0 | 32.8 | 41.4 | 0.8× | 47.1 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 54.6 | 43.6 | 65.2 | — | 83.2 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 47.0 | 34.5 | 49.3 | 0.9× | 51.7 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.6 | 16.5 | 18.0 | — | 16.8 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 17.5 | 15.5 | 18.4 | 1.0× | 16.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.5 | 11.0 | 15.6 | 0.7× | 11.2 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 56.4 | 43.8 | 65.5 | — | 47.0 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 40.1 | 33.1 | 41.5 | — | 34.5 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 41.9 | 37.9 | 48.8 | — | 48.1 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 48.2 | 32.6 | 60.6 | — | 51.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 47.4 | 39.8 | 60.2 | — | 44.0 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 29.9 | 25.2 | 36.5 | — | 28.5 | 12.7 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 38.8 | 36.6 | 46.0 | — | 45.1 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 40.6 | 35.9 | 44.6 | — | 45.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49205?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.6 | 7.0 | 9.9 | — | 6.1 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 23.2 | 20.0 | 28.7 | — | 20.6 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 74.4 | 7.9 | 109 | — | 9.8 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 30.9 | 25.9 | 33.8 | 0.4× | 30.6 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 12.8 | 7.9 | 26.7 | — | 9.9 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,009 | 20,003 | 20,020 | — | 78.6 | 22.4 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 97.0 | 58.9 | 113 | — | 83.2 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 940 | 859 | 1,052 | — | 8.0 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,207 | 1,172 | 1,324 | — | 59.9 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 871 | 776 | 928 | — | 94.2 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 967 | 842 | 998 | — | 89.0 | 25.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 942 | 865 | 983 | — | 95.1 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 1,937 | 1,819 | 2,106 | — | 2,215 | 191.1 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,531 | 3,382 | 3,541 | — | 4,002 | 187.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,224 | 1,184 | 1,251 | — | 1,899 | 188.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,208 | 1,990 | 2,401 | — | 2,577 | 182.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
