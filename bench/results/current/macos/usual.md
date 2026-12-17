# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.31; commit: 80923ca; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.2 | 5.8 |
| rg --version | 5.7 | 4.9 |
| git --version | 12.7 | 9.1 |
| python -c pass | 32.9 | 24.1 |
| node -e 0 | 54.5 | 44.6 |
| bash -c : | 6.6 | 4.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 50.0 | 47.4 | 57.2 | — | 33.7 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 50.5 | 47.1 | 61.6 | 1.0× | 33.2 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 162 | 154 | 168 | — | 141 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 351 | 321 | 354 | — | 322 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 6.6 | 6.2 | 7.2 | — | 4.2 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 35.4 | 34.2 | 36.1 | — | 32.9 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 23.6 | 22.3 | 25.2 | 3.6× | 21.3 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 7.1 | 6.2 | 7.3 | — | 4.3 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 29.6 | 29.3 | 29.7 | — | 27.5 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 40.3 | 38.7 | 51.4 | 5.7× | 39.1 | 17.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 23.1 | 22.4 | 24.8 | 3.3× | 20.9 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 8.9 | 7.7 | 18.3 | — | 9.8 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 10.6 | 9.4 | 24.6 | — | 10.1 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.7 | 15.5 | 23.2 | 1.7× | 9.0 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 12.9 | 10.4 | 25.0 | 1.2× | 11.9 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 11.3 | 10.9 | 16.9 | — | 10.4 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 11.1 | 10.6 | 15.3 | 1.0× | 11.1 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 5.7 | 5.1 | 7.0 | — | 4.8 | 5.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.8 | 5.0 | 6.7 | — | 4.7 | 5.4 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.4 | 3.0 | 3.5 | — | 2.1 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 4.1 | 3.9 | 5.7 | — | 3.1 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 5.3 | 4.6 | 6.3 | — | 4.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 6.7 | 6.0 | 13.0 | — | 5.4 | 5.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 8.3 | 5.6 | 11.5 | 1.2× | 5.5 | 5.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 8.3 | 6.0 | 11.8 | 1.2× | 6.1 | 5.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 5.6 | 4.4 | 5.9 | 0.8× | 3.6 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 30.6 | 23.3 | 37.3 | 4.6× | 26.6 | 14.2 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.2 | 4.8 | 9.0 | — | 4.3 | 3.8 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.7 | 5.1 | 9.8 | 1.2× | 4.7 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 34.7 | 23.4 | 40.8 | 4.8× | 31.1 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.8 | 38.0 | 58.8 | 7.8× | 43.0 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 7.8 | 6.2 | 8.1 | — | 4.4 | 3.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 26.5 | 24.0 | 33.0 | 3.4× | 24.8 | 14.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 42.4 | 41.5 | 58.6 | 5.4× | 42.0 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 11.5 | 9.9 | 11.8 | — | 8.1 | 4.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 28.8 | 25.2 | 30.3 | 2.5× | 25.5 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 40.2 | 38.3 | 42.3 | 3.5× | 38.8 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 6.1 | 5.4 | 7.3 | — | 4.1 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 14.3 | 12.8 | 17.6 | 2.3× | 11.8 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 28.1 | 24.2 | 34.0 | 4.6× | 26.1 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 5.6 | 5.4 | 6.1 | — | 4.3 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 27.5 | 25.1 | 27.7 | 4.9× | 21.7 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 27.7 | 24.0 | 30.2 | 5.0× | 24.4 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 26.8 | 19.2 | 38.0 | — | 18.0 | 6.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 22.0 | 19.4 | 26.5 | 0.8× | 17.7 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 39.2 | 32.8 | 40.0 | 1.5× | 34.2 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 50.8 | 43.2 | 55.7 | 1.9× | 46.7 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 22.9 | 20.8 | 24.4 | 0.9× | 22.2 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 29.7 | 25.0 | 31.3 | 1.1× | 22.8 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 12.8 | 11.9 | 14.0 | — | 11.2 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 13.0 | 11.5 | 14.2 | 1.0× | 11.1 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 9.2 | 8.6 | 9.2 | 0.7× | 7.6 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 14.1 | 13.9 | 14.8 | — | 19.2 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 9.7 | 9.4 | 10.1 | 0.7× | 8.1 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.0 | 11.7 | 13.1 | — | 10.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.5 | 11.8 | 13.3 | 1.0× | 10.7 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.3 | 8.2 | 9.1 | 0.7× | 6.9 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | — | 100% | 32.4 | 24.4 | 33.7 | — | 22.4 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 19.6 | 18.3 | 20.4 | — | 17.1 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 22.5 | 21.0 | 25.4 | — | 21.5 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 23.1 | 21.9 | 24.0 | — | 22.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 34.5 | 27.3 | 37.1 | — | 23.6 | 12.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 19.8 | 18.9 | 20.3 | — | 17.3 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 23.8 | 21.3 | 24.5 | — | 22.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 22.4 | 21.4 | 24.6 | — | 22.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.9s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 50.2 | 37.0 | 56.4 | — | 74.1 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 44.1 | 40.1 | 46.6 | — | 66.0 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 47.1 | 40.8 | 50.0 | 1.1× | 69.2 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 51.4 | 40.5 | 63.8 | 1.2× | 84.9 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 580 | 559 | 618 | — | 575 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 613 | 553 | 622 | 13.9× | 585 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 9.9 | 7.4 | 12.2 | — | 6.9 | 5.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.5 | 7.4 | 11.7 | — | 7.6 | 5.9 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 7.0 | 3.6 | 8.9 | — | 3.0 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 11.0 | 8.1 | 13.3 | — | 8.2 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 7.5 | 5.6 | 9.2 | — | 5.2 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 10.0 | 9.5 | 10.2 | — | 6.3 | 5.8 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 9.8 | 8.0 | 10.4 | 1.0× | 6.1 | 5.8 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.2 | 9.4 | 10.5 | 1.0× | 6.1 | 5.8 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 9.5 | 9.1 | 10.2 | 1.0× | 5.6 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 29.5 | 29.1 | 30.4 | 3.0× | 23.7 | 15.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.0 | 5.6 | 8.9 | — | 4.0 | 3.8 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.1 | 5.7 | 8.2 | 1.0× | 4.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 32.0 | 27.3 | 32.4 | 4.0× | 26.6 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.6 | 45.6 | 57.4 | 7.0× | 43.9 | 43.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 9.7 | 7.5 | 10.6 | — | 6.2 | 5.8 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 32.5 | 29.5 | 32.9 | 3.4× | 26.5 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.1 | 44.3 | 59.1 | 6.0× | 45.9 | 44.4 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 15.2 | 13.5 | 15.3 | — | 12.0 | 7.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 40.7 | 37.9 | 62.8 | 2.7× | 36.9 | 16.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.2 | 45.3 | 54.3 | 3.2× | 48.3 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.3 | 8.0 | 8.9 | — | 4.2 | 4.7 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 15.7 | 15.1 | 15.9 | 1.9× | 10.9 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 31.1 | 24.6 | 31.8 | 3.7× | 24.8 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 13.6 | 13.0 | 13.9 | — | 9.6 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 42.4 | 41.7 | 44.1 | 3.1× | 33.2 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 34.6 | 32.8 | 36.0 | 2.5× | 28.6 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 232 | 203 | 246 | — | 274 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 216 | 201 | 262 | 0.9× | 271 | 8.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 204 | 192 | 210 | 0.9× | 196 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 366 | 338 | 399 | 1.6× | 308 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 255 | 249 | 279 | 1.1× | 257 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 218 | 207 | 246 | 0.9× | 249 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 27.6 | 26.4 | 28.1 | — | 30.4 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 27.4 | 26.9 | 28.3 | 1.0× | 30.9 | 8.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 24.0 | 23.1 | 25.4 | 0.9× | 27.4 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 35.2 | 33.3 | 35.6 | — | 52.6 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 28.3 | 26.9 | 29.9 | 0.8× | 31.8 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 13.7 | 12.3 | 14.5 | — | 12.2 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.2 | 12.5 | 14.1 | 1.0× | 12.3 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.6 | 8.7 | 10.0 | 0.7× | 7.8 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 38.7 | 31.3 | 40.7 | — | 27.7 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 21.9 | 21.2 | 22.7 | — | 19.6 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.5 | 26.4 | 33.4 | — | 30.5 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 26.4 | 25.5 | 28.2 | — | 29.3 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 171 | 179 | — | 100% | 35.9 | 29.9 | 41.1 | — | 28.6 | 12.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 22.3 | 20.9 | 22.7 | — | 19.6 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 30.1 | 27.6 | 34.7 | — | 32.2 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 31.9 | 26.7 | 35.0 | — | 30.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49201?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 8.8 | 6.1 | 9.0 | — | 4.7 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 18.8 | 16.8 | 46.1 | — | 16.0 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 87.1 | 10.4 | 100 | — | 6.9 | 3.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 31.6 | 27.7 | 39.7 | 0.4× | 25.0 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 7.0 | 5.3 | 12.1 | — | 5.7 | 3.6 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,015 | 20,008 | 20,020 | — | 59.4 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 70.7 | 58.5 | 84.5 | — | 58.9 | 45.4 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 935 | 792 | 1,004 | — | 6.3 | 3.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,241 | 1,159 | 1,290 | — | 53.8 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 942 | 844 | 965 | — | 90.7 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,090 | 945 | 1,203 | — | 71.5 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 908 | 756 | 987 | — | 74.1 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 1,895 | 1,661 | 1,926 | — | 1,674 | 192.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 2,855 | 2,691 | 2,903 | — | 3,025 | 185.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 943 | 834 | 973 | — | 1,347 | 190.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,444 | 1,301 | 1,489 | — | 1,494 | 180.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
