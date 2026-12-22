# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.34; commit: d45fd4d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 10.7 | 6.6 |
| rg --version | 9.3 | 7.7 |
| git --version | 26.4 | 20.8 |
| python -c pass | 37.8 | 30.6 |
| node -e 0 | 73.9 | 69.2 |
| bash -c : | 10.3 | 5.7 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 69.9 | 61.7 | 76.1 | — | 43.4 | 4.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 70.5 | 63.7 | 89.9 | 1.0× | 40.4 | 4.5 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 206 | 175 | 244 | — | 171 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 450 | 405 | 475 | — | 400 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 10.7 | 8.2 | 11.4 | — | 5.8 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 61.0 | 51.6 | 90.3 | — | 57.1 | 15.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 34.3 | 32.6 | 43.7 | 3.2× | 33.5 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 10.4 | 8.2 | 11.3 | — | 6.1 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 41.1 | 35.6 | 52.1 | — | 38.4 | 15.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 71.6 | 57.4 | 79.9 | 6.9× | 62.5 | 17.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 33.0 | 29.4 | 39.0 | 3.2× | 31.1 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 10.5 | 8.4 | 11.6 | — | 9.7 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 10.5 | 9.5 | 12.3 | — | 8.6 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.3 | 15.0 | 29.3 | 1.7× | 10.2 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 12.1 | 11.2 | 17.0 | 1.2× | 14.9 | 8.1 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 12.6 | 11.1 | 14.0 | — | 10.5 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 12.4 | 11.1 | 13.6 | 1.2× | 10.2 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 7.9 | 6.8 | 9.3 | — | 5.9 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.3 | 7.1 | 9.7 | — | 6.0 | 5.6 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.3 | 4.2 | 4.5 | — | 2.7 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 5.6 | 5.2 | 5.7 | — | 3.7 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 6.6 | 6.3 | 7.3 | — | 4.8 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 12.0 | 9.0 | 14.0 | — | 7.5 | 5.6 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 9.7 | 7.0 | 11.5 | 0.8× | 6.9 | 5.5 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 9.2 | 7.1 | 9.7 | 0.8× | 6.2 | 5.6 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 7.5 | 7.0 | 9.9 | 0.6× | 4.4 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 32.7 | 29.6 | 42.0 | 2.7× | 31.3 | 14.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.3 | 5.9 | 6.6 | — | 4.4 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 6.6 | 6.1 | 7.4 | 1.0× | 4.8 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 35.9 | 28.6 | 38.6 | 5.7× | 30.4 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 50.4 | 44.4 | 51.8 | 7.9× | 48.3 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.7 | 6.3 | 8.0 | — | 4.3 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 30.9 | 27.9 | 38.7 | 4.6× | 28.9 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 52.5 | 44.9 | 56.1 | 7.9× | 46.3 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.8 | 10.2 | 14.8 | — | 9.1 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.9 | 32.3 | 39.7 | 3.3× | 31.3 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 47.5 | 44.6 | 55.8 | 4.4× | 44.6 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 7.6 | 6.5 | 9.9 | — | 6.0 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 18.9 | 14.3 | 28.1 | 2.5× | 16.8 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 39.5 | 29.0 | 41.1 | 5.2× | 32.5 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 8.1 | 6.4 | 11.8 | — | 5.5 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 37.9 | 30.7 | 44.5 | 4.7× | 28.9 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 37.1 | 31.0 | 40.4 | 4.6× | 32.9 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 34.6 | 27.6 | 61.8 | — | 27.5 | 6.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 35.4 | 30.0 | 36.8 | 1.0× | 29.9 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 48.5 | 43.4 | 52.5 | 1.4× | 43.4 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 72.8 | 57.2 | 79.3 | 2.1× | 62.4 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 34.5 | 24.4 | 40.8 | 1.0× | 33.4 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 50.0 | 33.3 | 75.1 | 1.4× | 36.3 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.5 | 16.0 | 23.6 | — | 17.7 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 16.7 | 16.2 | 18.2 | 0.9× | 14.8 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 14.2 | 11.3 | 16.1 | 0.8× | 11.0 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 31.1 | 22.1 | 51.3 | — | 30.3 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 16.7 | 12.6 | 19.6 | 0.5× | 12.5 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.1 | 33.0 | 60.5 | — | 21.8 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 39.2 | 33.1 | 45.0 | 1.0× | 20.5 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 27.0 | 17.3 | 32.2 | 0.7× | 12.4 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 50.6 | 38.1 | 51.0 | — | 35.2 | 12.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 29.5 | 24.9 | 31.3 | — | 23.6 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 37.2 | 34.4 | 37.8 | — | 30.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 36.4 | 29.3 | 37.9 | — | 32.4 | 13.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 35.1 | 31.2 | 42.3 | — | 27.9 | 12.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 26.7 | 21.3 | 32.8 | — | 22.2 | 12.6 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 31.1 | 29.0 | 32.5 | — | 28.2 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 32.1 | 28.6 | 39.5 | — | 31.0 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 5.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 64.2 | 59.1 | 72.4 | — | 121 | 7.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 63.5 | 49.3 | 67.8 | — | 105 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 58.3 | 50.3 | 65.7 | 0.9× | 112 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 72.5 | 57.3 | 92.1 | 1.1× | 155 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 707 | 658 | 786 | — | 719 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 699 | 642 | 722 | 11.0× | 687 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.2 | 8.9 | 11.2 | — | 8.1 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.1 | 8.7 | 13.7 | — | 8.1 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 5.9 | 4.5 | 6.2 | — | 2.9 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 12.4 | 9.0 | 14.4 | — | 9.4 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.2 | 6.9 | 10.5 | — | 6.0 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 9.9 | 7.9 | 13.5 | — | 8.0 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 8.1 | 7.5 | 8.5 | 0.8× | 6.0 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 9.1 | 8.0 | 11.8 | 0.9× | 7.2 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 7.8 | 7.1 | 8.0 | 0.8× | 6.5 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 32.0 | 27.7 | 38.5 | 3.2× | 29.0 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.5 | 5.2 | 7.8 | — | 4.3 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.1 | 5.2 | 7.8 | 0.9× | 5.0 | 2.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 35.5 | 27.3 | 38.7 | 4.8× | 30.4 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.4 | 53.1 | 62.4 | 8.0× | 56.3 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 10.5 | 7.8 | 10.8 | — | 7.9 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 33.7 | 27.4 | 41.1 | 3.2× | 31.3 | 15.4 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 55.1 | 47.4 | 56.6 | 5.2× | 52.2 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.5 | 16.7 | 18.7 | — | 15.3 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 44.3 | 40.7 | 46.7 | 2.5× | 41.0 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 55.2 | 53.8 | 57.6 | 3.2× | 54.1 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 7.8 | 6.0 | 11.1 | — | 5.7 | 4.7 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 15.5 | 13.1 | 19.8 | 2.0× | 12.7 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 31.2 | 30.1 | 32.2 | 4.0× | 27.8 | 14.6 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 12.2 | 11.5 | 13.9 | — | 10.5 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 43.1 | 39.7 | 50.3 | 3.5× | 36.5 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 38.5 | 31.4 | 40.1 | 3.1× | 34.0 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 334 | 280 | 348 | — | 434 | 8.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 305 | 270 | 326 | 0.9× | 425 | 8.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 219 | 204 | 297 | 0.7× | 234 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 420 | 374 | 487 | 1.3× | 363 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 303 | 280 | 394 | 0.9× | 314 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 270 | 258 | 295 | 0.8× | 344 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 22.3 | 21.7 | 23.1 | — | 32.0 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 22.8 | 18.9 | 23.4 | 1.0× | 31.5 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 18.4 | 17.7 | 19.2 | 0.8× | 28.4 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 33.5 | 28.8 | 34.3 | — | 58.0 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 22.0 | 19.3 | 23.1 | 0.7× | 28.8 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.6 | 15.1 | 15.9 | — | 14.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.2 | 15.5 | 16.2 | 1.0× | 14.4 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.1 | 10.7 | 11.3 | 0.7× | 9.9 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 43.3 | 34.2 | 45.9 | — | 31.0 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 25.0 | 24.2 | 26.3 | — | 22.0 | 12.7 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 31.6 | 29.8 | 33.3 | — | 37.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 31.0 | 29.9 | 31.7 | — | 36.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 168 | 176 | — | 100% | 56.3 | 48.7 | 69.9 | — | 45.2 | 12.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 50.2 | 37.1 | 142 | — | 39.7 | 12.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 53.1 | 33.3 | 88.1 | — | 53.6 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 42.9 | 38.9 | 58.9 | — | 52.0 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49203?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 14.6 | 9.9 | 19.9 | — | 10.5 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 37.3 | 26.1 | 40.9 | — | 28.6 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 19.6 | 11.1 | 80.7 | — | 11.5 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 45.1 | 31.6 | 62.4 | 2.3× | 40.2 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 8.8 | 6.3 | 19.4 | — | 7.9 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,015 | 20,006 | 20,021 | — | 83.0 | 22.7 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 105 | 65.3 | 161 | — | 93.2 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 932 | 825 | 978 | — | 9.0 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,220 | 1,129 | 1,285 | — | 54.8 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 951 | 809 | 1,015 | — | 92.9 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 951 | 778 | 992 | — | 97.1 | 25.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 926 | 833 | 992 | — | 91.0 | 25.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 1,964 | 1,903 | 2,119 | — | 1,820 | 192.2 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,012 | 2,862 | 3,053 | — | 3,302 | 187.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 913 | 788 | 922 | — | 1,313 | 188.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,495 | 1,266 | 1,515 | — | 1,552 | 182.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
