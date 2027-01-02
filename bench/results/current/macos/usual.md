# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.5 | 4.9 |
| rg --version | 5.3 | 4.8 |
| git --version | 9.5 | 7.5 |
| python -c pass | 22.5 | 18.6 |
| node -e 0 | 42.8 | 39.9 |
| bash -c : | 5.0 | 4.1 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 65.4 | 63.9 | 67.2 | — | 40.6 | 4.5 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 66.8 | 63.7 | 68.1 | 1.0× | 40.5 | 4.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 183 | 165 | 192 | — | 156 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 377 | 348 | 381 | — | 358 | 42.3 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 8.1 | 7.0 | 8.8 | — | 4.9 | 5.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 40.4 | 35.0 | 42.4 | — | 37.2 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 27.6 | 22.6 | 28.8 | 3.4× | 24.1 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 8.0 | 7.2 | 8.6 | — | 5.1 | 5.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 36.0 | 32.4 | 36.5 | — | 32.0 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 48.5 | 45.4 | 49.8 | 6.0× | 45.0 | 17.6 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 26.4 | 23.9 | 28.8 | 3.3× | 23.9 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 9.8 | 9.4 | 9.9 | — | 8.3 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.6 | 8.8 | 10.0 | — | 7.7 | 5.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 12.8 | 11.2 | 14.9 | 1.3× | 9.1 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 13.7 | 11.0 | 14.2 | 1.4× | 15.3 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 11.5 | 11.1 | 13.7 | — | 10.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 11.6 | 10.6 | 12.3 | 1.2× | 9.7 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 6.1 | 5.8 | 6.9 | — | 4.6 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.3 | 6.0 | 6.6 | — | 4.8 | 5.6 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.2 | 3.6 | 4.5 | — | 2.4 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 4.7 | 4.5 | 5.5 | — | 3.4 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 5.9 | 5.4 | 6.2 | — | 4.2 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 7.3 | 6.9 | 7.4 | — | 5.3 | 5.6 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 7.1 | 6.2 | 7.4 | 1.0× | 5.1 | 5.6 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 7.2 | 6.7 | 7.4 | 1.0× | 5.2 | 5.6 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 5.3 | 4.9 | 5.4 | 0.7× | 3.3 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 27.0 | 26.6 | 28.2 | 3.7× | 24.2 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.1 | 5.0 | 6.2 | — | 4.1 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 6.2 | 5.1 | 6.2 | 1.0× | 4.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 27.8 | 25.5 | 28.8 | 4.6× | 24.9 | 14.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 46.3 | 40.5 | 47.3 | 7.6× | 45.2 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 7.3 | 5.9 | 16.8 | — | 5.2 | 4.1 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 44.3 | 27.9 | 46.4 | 6.1× | 34.2 | 14.5 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 52.4 | 46.1 | 69.7 | 7.2× | 49.9 | 43.5 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.5 | 11.6 | 13.9 | — | 10.7 | 5.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 34.8 | 29.5 | 56.1 | 2.8× | 32.1 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.2 | 41.3 | 57.6 | 4.1× | 46.6 | 41.2 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 9.2 | 7.9 | 12.5 | — | 6.3 | 4.8 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 19.2 | 17.6 | 20.4 | 2.1× | 14.5 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 42.5 | 33.9 | 43.2 | 4.6× | 34.1 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.2 | 7.0 | 11.1 | — | 6.7 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 39.4 | 34.3 | 41.7 | 3.9× | 31.0 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 38.0 | 31.2 | 43.1 | 3.7× | 34.3 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 30.3 | 26.2 | 41.0 | — | 27.0 | 6.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 30.9 | 26.3 | 42.8 | 1.0× | 30.1 | 6.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 54.0 | 42.7 | 61.2 | 1.8× | 49.7 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 83.2 | 63.0 | 92.7 | 2.7× | 70.3 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 36.7 | 27.1 | 73.4 | 1.2× | 34.0 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 41.0 | 29.5 | 43.1 | 1.4× | 34.0 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.1 | 16.1 | 20.9 | — | 14.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 17.7 | 15.5 | 21.3 | 1.0× | 14.7 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.1 | 10.9 | 18.4 | 0.7× | 10.3 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 22.1 | 18.4 | 24.7 | — | 27.2 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.1 | 11.8 | 15.7 | 0.6× | 11.7 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.4 | 18.2 | 60.3 | — | 18.9 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 21.1 | 17.8 | 25.4 | 0.9× | 17.5 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 14.6 | 11.8 | 16.9 | 0.7× | 10.8 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 37.7 | 32.1 | 45.3 | — | 31.8 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 27.0 | 23.7 | 34.1 | — | 25.6 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 34.1 | 28.3 | 42.1 | — | 33.4 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 29.4 | 27.3 | 41.5 | — | 32.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 124 | 132 | — | 100% | 43.4 | 33.7 | 52.0 | — | 35.9 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 26.4 | 20.7 | 37.6 | — | 23.9 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 35.1 | 26.1 | 41.1 | — | 31.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 32.9 | 26.0 | 37.5 | — | 30.2 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 5.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 51.3 | 46.4 | 64.4 | — | 108 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 51.1 | 50.3 | 53.8 | — | 109 | 6.8 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 52.0 | 41.0 | 57.1 | 1.0× | 111 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 66.0 | 63.0 | 82.0 | 1.3× | 135 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 779 | 707 | 805 | — | 762 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 775 | 666 | 810 | 15.2× | 778 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 13.1 | 7.8 | 16.0 | — | 8.8 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.3 | 8.1 | 14.2 | — | 8.2 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 7.8 | 4.1 | 8.4 | — | 3.3 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 14.7 | 8.5 | 20.4 | — | 10.6 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 10.1 | 6.3 | 11.7 | — | 6.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 12.5 | 10.0 | 14.2 | — | 9.0 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 12.7 | 9.6 | 15.5 | 1.0× | 9.0 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.7 | 8.9 | 14.8 | 0.9× | 8.6 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 10.8 | 8.2 | 12.8 | 0.9× | 7.3 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 36.6 | 31.3 | 37.8 | 2.9× | 29.9 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.6 | 6.6 | 12.9 | — | 7.5 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 13.0 | 8.5 | 14.5 | 1.1× | 8.6 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 45.3 | 35.0 | 49.9 | 3.9× | 39.2 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 72.2 | 60.7 | 82.6 | 6.2× | 65.2 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 14.5 | 10.8 | 16.7 | — | 10.4 | 6.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 43.4 | 34.8 | 47.9 | 3.0× | 39.6 | 15.4 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 62.8 | 51.0 | 73.3 | 4.3× | 57.2 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 19.4 | 16.9 | 26.8 | — | 17.7 | 8.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 48.5 | 39.3 | 56.8 | 2.5× | 46.6 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 69.3 | 55.5 | 78.6 | 3.6× | 63.7 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 6.8 | 6.2 | 10.0 | — | 5.1 | 4.9 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 15.1 | 14.4 | 19.9 | 2.2× | 13.0 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 31.4 | 28.2 | 44.3 | 4.6× | 29.8 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 16.9 | 13.9 | 19.5 | — | 13.3 | 7.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 48.3 | 42.3 | 52.8 | 2.9× | 41.1 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 41.2 | 33.6 | 46.5 | 2.4× | 37.1 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 347 | 287 | 383 | — | 504 | 8.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 397 | 291 | 440 | 1.1× | 505 | 8.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 318 | 224 | 351 | 0.9× | 297 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 701 | 489 | 793 | 2.0× | 531 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 419 | 348 | 505 | 1.2× | 391 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 349 | 268 | 375 | 1.0× | 411 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 31.4 | 27.0 | 35.5 | — | 40.9 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 36.7 | 30.4 | 39.1 | 1.2× | 44.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 31.1 | 22.5 | 32.4 | 1.0× | 37.8 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 46.6 | 42.8 | 59.0 | — | 85.8 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 31.5 | 24.6 | 35.2 | 0.7× | 40.2 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.9 | 15.6 | 20.4 | — | 17.3 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 19.5 | 18.9 | 21.7 | 1.1× | 18.6 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.2 | 12.3 | 14.7 | 0.7× | 11.3 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 50.7 | 45.1 | 57.3 | — | 45.6 | 12.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 33.4 | 30.4 | 37.0 | — | 28.4 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 41.5 | 38.0 | 50.0 | — | 46.8 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 40.4 | 36.4 | 42.7 | — | 46.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 138 | 146 | — | 100% | 51.6 | 46.2 | 57.7 | — | 44.7 | 12.7 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 34.7 | 26.3 | 41.8 | — | 30.1 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 39.1 | 33.2 | 47.5 | — | 43.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 40.8 | 36.0 | 42.2 | — | 43.7 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49219?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 9.6 | 7.4 | 12.4 | — | 7.4 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 26.6 | 20.2 | 26.9 | — | 21.1 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 13.9 | 11.2 | 14.9 | — | 9.6 | 3.8 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 36.9 | 35.0 | 47.7 | 2.7× | 33.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 53 | 62 | — | 200 OK | 18.2 | 11.0 | 43.5 | — | 11.2 | 3.8 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,012 | 20,003 | 20,022 | — | 112 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 172 | 96.8 | 245 | — | 113 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 918 | 786 | 995 | — | 9.0 | 3.9 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,234 | 1,143 | 1,257 | — | 54.9 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 928 | 864 | 1,000 | — | 96.2 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 990 | 941 | 1,014 | — | 106 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 951 | 897 | 996 | — | 112 | 25.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 157 | 199 | — | 4/4 PNGs | 2,149 | 2,067 | 2,278 | — | 2,207 | 190.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,769 | 3,551 | 4,127 | — | 4,412 | 187.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,386 | 1,101 | 1,389 | — | 1,868 | 188.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,855 | 1,675 | 1,888 | — | 2,075 | 182.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
