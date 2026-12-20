# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 11.9 | 7.5 |
| rg --version | 8.9 | 5.7 |
| git --version | 24.2 | 13.6 |
| python -c pass | 37.9 | 27.8 |
| node -e 0 | 69.0 | 59.3 |
| bash -c : | 8.4 | 7.5 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 102 | 83.6 | 112 | — | 57.1 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 103 | 76.0 | 108 | 1.0× | 57.0 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 247 | 234 | 298 | — | 219 | 13.1 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 569 | 527 | 661 | — | 505 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 12.3 | 11.0 | 18.0 | — | 8.5 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 73.7 | 62.8 | 80.3 | — | 67.7 | 15.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 42.6 | 35.6 | 55.9 | 3.4× | 39.8 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 15.3 | 10.7 | 15.7 | — | 8.1 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 55.8 | 46.5 | 74.2 | — | 51.0 | 15.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 78.3 | 62.8 | 86.3 | 5.1× | 71.1 | 17.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 41.8 | 36.0 | 51.7 | 2.7× | 36.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 13.6 | 9.9 | 16.0 | — | 12.5 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 15.6 | 10.8 | 17.5 | — | 10.4 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 22.0 | 17.0 | 40.3 | 1.4× | 11.6 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 27.2 | 15.1 | 28.8 | 1.7× | 17.9 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 20.1 | 11.4 | 22.7 | — | 14.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 16.9 | 12.2 | 20.0 | 1.1× | 13.0 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 14.0 | 9.9 | 15.9 | — | 9.1 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 13.8 | 9.7 | 16.9 | — | 8.4 | 5.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 9.0 | 8.7 | 13.5 | — | 5.0 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 15.1 | 12.7 | 16.3 | — | 7.6 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 13.8 | 9.9 | 18.6 | — | 9.0 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.6 | 9.2 | 14.9 | — | 8.2 | 5.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 8.9 | 8.1 | 15.1 | 0.8× | 7.2 | 5.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.5 | 9.3 | 12.8 | 1.0× | 6.8 | 5.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 7.0 | 6.2 | 8.9 | 0.7× | 4.3 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 43.3 | 33.7 | 50.2 | 4.1× | 37.6 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.9 | 6.1 | 10.5 | — | 5.7 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.2 | 7.4 | 13.1 | 0.9× | 6.5 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 37.0 | 34.0 | 50.3 | 4.2× | 37.6 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 77.0 | 59.3 | 78.3 | 8.6× | 65.5 | 43.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.7 | 7.6 | 12.8 | — | 6.1 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 39.0 | 32.5 | 45.2 | 4.0× | 34.8 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 58.5 | 52.6 | 60.0 | 6.0× | 56.8 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 22.2 | 14.0 | 29.3 | — | 13.9 | 4.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 46.2 | 41.0 | 57.6 | 2.1× | 41.3 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 67.6 | 61.5 | 99.3 | 3.0× | 63.1 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 11.6 | 9.3 | 13.0 | — | 6.7 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 22.5 | 17.1 | 24.0 | 1.9× | 15.6 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 45.2 | 38.0 | 46.5 | 3.9× | 36.4 | 14.9 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.0 | 7.4 | 10.4 | — | 6.0 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 42.8 | 35.6 | 44.6 | 4.3× | 31.4 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 42.4 | 35.6 | 47.0 | 4.2× | 37.4 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 40.7 | 34.8 | 53.4 | — | 34.2 | 6.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 42.5 | 36.7 | 53.9 | 1.0× | 33.9 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 67.0 | 61.1 | 74.3 | 1.6× | 63.1 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 113 | 85.4 | 124 | 2.8× | 87.1 | 16.1 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 53.4 | 34.5 | 73.8 | 1.3× | 41.4 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 55.9 | 40.9 | 79.9 | 1.4× | 46.6 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 26.2 | 19.6 | 28.6 | — | 20.4 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 24.6 | 21.8 | 28.5 | 0.9× | 20.7 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 19.4 | 14.7 | 25.2 | 0.7× | 13.8 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 28.7 | 17.4 | 35.7 | — | 31.9 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 17.3 | 13.1 | 26.6 | 0.6× | 13.9 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 25.6 | 19.0 | 36.1 | — | 20.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 27.2 | 20.2 | 31.3 | 1.1× | 20.7 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 15.9 | 12.1 | 18.3 | 0.6× | 12.2 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 74.1 | 56.8 | 75.6 | — | 57.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 45.8 | 41.9 | 52.2 | — | 40.8 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 52.7 | 45.7 | 59.2 | — | 50.3 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 63.9 | 44.4 | 69.3 | — | 57.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 150 | 158 | — | 100% | 59.2 | 52.3 | 71.3 | — | 47.3 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 47.6 | 36.4 | 62.1 | — | 33.4 | 13.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 48.1 | 40.8 | 51.0 | — | 40.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 48.8 | 38.4 | 53.4 | — | 41.7 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 7.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 72.6 | 70.6 | 79.2 | — | 129 | 7.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 70.1 | 59.4 | 79.9 | — | 138 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 73.4 | 58.5 | 83.9 | 1.0× | 136 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 91.4 | 66.9 | 106 | 1.3× | 164 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 880 | 753 | 908 | — | 857 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 864 | 840 | 906 | 12.3× | 852 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 11.8 | 9.1 | 15.0 | — | 9.3 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.7 | 10.6 | 17.7 | — | 10.8 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.1 | 4.7 | 8.0 | — | 3.8 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 14.6 | 11.4 | 16.0 | — | 11.8 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.8 | 8.2 | 11.0 | — | 7.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.4 | 11.1 | 14.3 | — | 9.2 | 5.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 11.7 | 10.7 | 13.1 | 0.9× | 8.5 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 13.1 | 10.7 | 13.6 | 1.0× | 9.4 | 5.9 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 13.2 | 11.0 | 14.0 | 1.0× | 8.7 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 43.0 | 38.2 | 48.6 | 3.2× | 39.6 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.2 | 6.9 | 9.4 | — | 5.8 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.4 | 8.5 | 12.5 | 1.0× | 7.1 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 40.6 | 34.2 | 43.1 | 4.4× | 37.7 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 63.6 | 59.2 | 67.7 | 6.9× | 62.9 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 11.4 | 9.2 | 12.0 | — | 8.3 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 40.5 | 35.7 | 45.3 | 3.5× | 36.7 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 61.2 | 56.5 | 66.0 | 5.4× | 59.6 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 22.7 | 21.6 | 25.9 | — | 20.9 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 52.9 | 47.6 | 58.9 | 2.3× | 49.3 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 70.7 | 61.8 | 83.3 | 3.1× | 72.3 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.8 | 7.0 | 9.2 | — | 6.2 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 23.9 | 17.9 | 24.2 | 2.7× | 16.9 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 40.1 | 34.0 | 46.0 | 4.6× | 35.7 | 14.4 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 14.8 | 12.7 | 17.2 | — | 13.5 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 55.8 | 50.7 | 60.9 | 3.8× | 48.7 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 45.9 | 41.2 | 47.6 | 3.1× | 41.9 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 333 | 325 | 355 | — | 472 | 8.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 338 | 300 | 362 | 1.0× | 472 | 8.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 273 | 228 | 307 | 0.8× | 269 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 589 | 508 | 724 | 1.8× | 501 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 410 | 357 | 476 | 1.2× | 407 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 345 | 302 | 384 | 1.0× | 419 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 43.3 | 40.9 | 47.1 | — | 53.2 | 8.7 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 46.0 | 38.5 | 51.1 | 1.1× | 54.2 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 37.6 | 35.8 | 40.4 | 0.9× | 47.6 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 52.9 | 44.6 | 54.5 | — | 80.8 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 39.1 | 38.4 | 39.9 | 0.7× | 48.1 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.9 | 16.8 | 18.9 | — | 17.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 18.1 | 17.3 | 19.8 | 1.0× | 16.9 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.4 | 11.4 | 12.7 | 0.7× | 10.2 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 45.8 | 41.9 | 50.3 | — | 36.6 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 27.7 | 26.6 | 28.9 | — | 24.4 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 37.1 | 34.7 | 37.4 | — | 42.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 35.6 | 31.9 | 37.7 | — | 40.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 57.2 | 46.1 | 59.8 | — | 44.8 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 39.0 | 31.4 | 46.2 | — | 33.5 | 12.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 51.6 | 40.9 | 56.7 | — | 52.5 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 44.8 | 37.2 | 49.7 | — | 44.6 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49204?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 13.7 | 8.6 | 15.0 | — | 7.7 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 65 | 82 | — | PID found | 35.8 | 22.5 | 39.9 | — | 24.9 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 78.6 | 14.5 | 95.5 | — | 10.2 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 51.1 | 32.6 | 89.2 | 0.6× | 45.9 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 51 | 60 | — | 200 OK | 13.0 | 7.6 | 21.1 | — | 9.3 | 3.8 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,013 | 20,001 | 20,021 | — | 94.9 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 106 | 77.1 | 146 | — | 99.4 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 873 | 768 | 976 | — | 8.6 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,231 | 1,139 | 1,261 | — | 58.9 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 904 | 785 | 994 | — | 108 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,022 | 836 | 1,110 | — | 98.2 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 914 | 871 | 955 | — | 114 | 25.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 155 | 197 | — | 4/4 PNGs | 2,418 | 2,316 | 2,474 | — | 2,334 | 190.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,946 | 3,568 | 3,982 | — | 4,585 | 186.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,700 | 1,332 | 1,730 | — | 2,386 | 188.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,430 | 2,241 | 2,832 | — | 2,883 | 184.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
