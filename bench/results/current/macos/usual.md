# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.36; commit: 869656d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.3 | 5.7 |
| rg --version | 5.2 | 4.4 |
| git --version | 9.9 | 8.9 |
| python -c pass | 29.8 | 21.5 |
| node -e 0 | 48.5 | 42.9 |
| bash -c : | 8.4 | 5.1 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 75.9 | 58.6 | 88.2 | — | 46.7 | 4.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 81.1 | 67.9 | 86.4 | 1.1× | 50.2 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 207 | 168 | 214 | — | 171 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 391 | 353 | 411 | — | 375 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 10.2 | 7.8 | 11.6 | — | 6.3 | 5.0 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 50.9 | 38.6 | 51.8 | — | 43.2 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 33.7 | 28.5 | 36.7 | 3.3× | 30.3 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 9.3 | 8.0 | 12.4 | — | 6.1 | 4.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 40.8 | 31.2 | 41.7 | — | 36.1 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 56.4 | 52.7 | 58.5 | 6.0× | 52.2 | 17.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 29.4 | 25.9 | 39.7 | 3.1× | 29.5 | 13.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 11.0 | 8.8 | 12.4 | — | 8.8 | 5.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 12.3 | 9.4 | 16.1 | — | 9.8 | 5.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 13.4 | 11.1 | 20.4 | 1.1× | 10.7 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 13.8 | 13.2 | 14.3 | 1.1× | 16.0 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 15.7 | 10.7 | 18.1 | — | 12.2 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 12.6 | 10.0 | 18.0 | 1.0× | 12.1 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 7.7 | 6.9 | 12.7 | — | 6.8 | 5.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.3 | 6.3 | 12.7 | — | 7.1 | 5.4 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 5.8 | 3.9 | 7.2 | — | 3.4 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 7.2 | 6.1 | 9.7 | — | 5.1 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 7.4 | 5.9 | 8.7 | — | 5.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 7.4 | 6.3 | 11.0 | — | 6.5 | 5.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 8.5 | 6.3 | 13.2 | 1.1× | 7.1 | 5.3 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.2 | 7.8 | 12.5 | 1.4× | 7.8 | 5.3 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 6.6 | 4.6 | 9.5 | 0.9× | 4.6 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 33.9 | 24.5 | 37.3 | 4.6× | 29.8 | 13.8 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.6 | 5.5 | 10.7 | — | 5.5 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.0 | 6.2 | 10.5 | 1.1× | 5.9 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 31.4 | 26.4 | 39.9 | 4.1× | 29.3 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 53.9 | 47.9 | 67.8 | 7.1× | 55.2 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 7.0 | 5.7 | 10.2 | — | 5.4 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 35.3 | 27.6 | 41.9 | 5.0× | 30.9 | 14.5 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 54.7 | 51.3 | 64.3 | 7.8× | 56.0 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.0 | 10.7 | 13.0 | — | 9.9 | 5.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 29.5 | 28.6 | 30.6 | 2.5× | 28.2 | 14.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.2 | 43.1 | 53.3 | 4.2× | 46.0 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 6.1 | 6.0 | 6.4 | — | 4.4 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 13.8 | 13.5 | 16.7 | 2.2× | 11.3 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 28.7 | 26.3 | 29.6 | 4.7× | 25.4 | 14.4 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 6.0 | 5.8 | 9.1 | — | 4.6 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 28.7 | 26.6 | 32.1 | 4.7× | 24.5 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 26.9 | 24.7 | 31.0 | 4.4× | 25.1 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 30.1 | 25.5 | 33.2 | — | 29.2 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 27.1 | 25.2 | 28.8 | 0.9× | 27.1 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 45.3 | 37.4 | 48.8 | 1.5× | 42.0 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 56.4 | 53.9 | 67.7 | 1.9× | 54.1 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 29.6 | 24.5 | 34.5 | 1.0× | 30.4 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 29.7 | 28.5 | 46.4 | 1.0× | 33.6 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 15.6 | 14.5 | 19.2 | — | 13.5 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 16.1 | 14.2 | 18.7 | 1.0× | 13.6 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.4 | 10.4 | 12.7 | 0.7× | 9.3 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 19.2 | 16.2 | 21.4 | — | 26.8 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 11.7 | 10.8 | 13.4 | 0.6× | 9.9 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.2 | 14.0 | 15.6 | — | 12.8 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 15.2 | 13.8 | 17.9 | 1.0× | 13.6 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.1 | 8.8 | 10.5 | 0.7× | 8.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 151 | 159 | — | 100% | 32.5 | 28.7 | 33.8 | — | 27.8 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 22.7 | 20.7 | 23.7 | — | 19.4 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 33.9 | 26.0 | 38.3 | — | 31.7 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 25.8 | 24.2 | 30.2 | — | 27.7 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 151 | 159 | — | 100% | 32.5 | 30.8 | 36.9 | — | 26.9 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 23.0 | 21.5 | 29.3 | — | 23.0 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 28.9 | 24.4 | 32.7 | — | 27.6 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 28.7 | 23.8 | 32.6 | — | 29.4 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 4.6s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 67.4 | 47.5 | 73.5 | — | 129 | 7.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 54.3 | 45.8 | 58.9 | — | 108 | 6.5 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 52.9 | 47.9 | 67.9 | 1.0× | 105 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 83.9 | 62.2 | 92.4 | 1.5× | 145 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 809 | 693 | 817 | — | 770 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 735 | 636 | 798 | 13.5× | 727 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 11.3 | 8.2 | 15.0 | — | 8.9 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.1 | 8.8 | 12.0 | — | 7.2 | 5.9 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 8.9 | 4.8 | 10.7 | — | 3.9 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 11.9 | 9.2 | 15.7 | — | 9.3 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.8 | 6.6 | 13.1 | — | 6.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 14.4 | 10.8 | 18.7 | — | 10.2 | 5.8 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 12.4 | 8.6 | 16.8 | 0.9× | 9.0 | 5.8 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 11.7 | 8.9 | 14.6 | 0.8× | 8.7 | 5.8 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 11.9 | 7.9 | 15.8 | 0.8× | 9.0 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 42.9 | 34.8 | 50.0 | 3.0× | 38.1 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.8 | 6.9 | 11.9 | — | 5.3 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.2 | 6.4 | 14.6 | 0.9× | 7.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 39.2 | 30.9 | 48.5 | 4.0× | 34.2 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 64.9 | 52.1 | 79.3 | 6.6× | 60.0 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.2 | 9.7 | 13.1 | — | 8.1 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 39.1 | 37.3 | 41.0 | 3.2× | 35.5 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 61.7 | 59.3 | 62.4 | 5.1× | 60.7 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.8 | 17.0 | 19.8 | — | 16.7 | 8.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 44.6 | 42.6 | 45.1 | 2.4× | 41.0 | 15.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 57.7 | 50.6 | 59.8 | 3.1× | 55.3 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 6.6 | 5.8 | 8.9 | — | 4.1 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 14.2 | 13.0 | 17.5 | 2.2× | 11.1 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 29.4 | 25.0 | 38.0 | 4.5× | 28.0 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 16.2 | 10.2 | 18.7 | — | 11.4 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 53.3 | 35.8 | 55.8 | 3.3× | 38.2 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 40.9 | 27.3 | 47.9 | 2.5× | 35.4 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 283 | 225 | 314 | — | 385 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 264 | 249 | 292 | 0.9× | 400 | 8.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 228 | 200 | 247 | 0.8× | 227 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 481 | 366 | 613 | 1.7× | 401 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 312 | 272 | 366 | 1.1× | 318 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 275 | 240 | 291 | 1.0× | 334 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 30.2 | 27.3 | 36.3 | — | 36.9 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 31.9 | 26.9 | 33.2 | 1.1× | 35.7 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 24.5 | 23.0 | 26.4 | 0.8× | 30.2 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 34.4 | 33.6 | 36.1 | — | 52.5 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 27.7 | 26.4 | 29.3 | 0.8× | 31.5 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.6 | 11.7 | 13.4 | — | 11.5 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.5 | 12.3 | 13.0 | 1.0× | 11.7 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.7 | 8.5 | 9.1 | 0.7× | 7.4 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 32.0 | 30.2 | 35.1 | — | 28.4 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 21.3 | 20.8 | 22.9 | — | 19.3 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.1 | 25.1 | 27.9 | — | 32.3 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 26.7 | 24.2 | 29.1 | — | 31.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 32.3 | 30.3 | 34.3 | — | 28.2 | 12.6 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 21.9 | 21.5 | 23.0 | — | 19.4 | 12.7 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.9 | 26.4 | 29.6 | — | 30.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 26.6 | 23.8 | 29.3 | — | 30.1 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49199?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 6.2 | 5.8 | 8.9 | — | 4.7 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 66 | 83 | — | PID found | 17.4 | 16.0 | 19.9 | — | 15.0 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 58.4 | 8.1 | 64.8 | — | 8.3 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 54.4 | 25.1 | 94.5 | 0.9× | 29.4 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 32.4 | 6.9 | 48.0 | — | 11.4 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,012 | 20,001 | 20,016 | — | 93.8 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 224 | 57.4 | 424 | — | 121 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 977 | 875 | 1,017 | — | 8.2 | 3.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,265 | 1,206 | 1,336 | — | 60.0 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 889 | 774 | 962 | — | 97.1 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 981 | 828 | 1,090 | — | 112 | 25.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 905 | 784 | 967 | — | 121 | 25.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,294 | 2,043 | 3,079 | — | 2,646 | 192.3 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 4,666 | 3,965 | 4,969 | — | 4,942 | 187.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,284 | 1,131 | 1,334 | — | 1,934 | 188.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,960 | 1,607 | 2,144 | — | 2,204 | 182.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
