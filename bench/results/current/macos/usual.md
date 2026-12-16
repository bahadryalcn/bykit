# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.30; commit: 11015bf; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 10.1 | 7.3 |
| rg --version | 8.5 | 6.3 |
| git --version | 11.9 | 11.1 |
| python -c pass | 33.1 | 27.8 |
| node -e 0 | 63.7 | 55.7 |
| bash -c : | 7.9 | 5.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 99.8 | 74.3 | 124 | — | 49.2 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 99.6 | 81.5 | 123 | 1.0× | 54.9 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 252 | 217 | 306 | — | 202 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 491 | 440 | 569 | — | 450 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 13.4 | 9.3 | 15.6 | — | 8.1 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 60.2 | 55.2 | 70.5 | — | 56.2 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 38.1 | 36.6 | 42.3 | 2.8× | 35.5 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 16.4 | 9.6 | 17.5 | — | 8.4 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 62.8 | 44.7 | 65.5 | — | 52.9 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 75.9 | 68.6 | 83.8 | 4.6× | 71.7 | 17.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 50.6 | 37.9 | 58.6 | 3.1× | 40.7 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 14.3 | 10.8 | 20.6 | — | 14.0 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.6 | 12.3 | 19.5 | — | 12.5 | 5.5 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 20.6 | 17.4 | 26.3 | 1.2× | 12.5 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 23.3 | 12.4 | 29.5 | 1.4× | 18.1 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 20.2 | 11.1 | 21.0 | — | 14.5 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 21.6 | 15.7 | 28.7 | 1.3× | 17.1 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 10.0 | 7.6 | 11.7 | — | 7.0 | 5.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.7 | 8.0 | 11.7 | — | 6.6 | 5.4 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 6.4 | 4.8 | 8.2 | — | 3.6 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 9.2 | 5.8 | 17.9 | — | 5.6 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.8 | 7.5 | 12.7 | — | 6.6 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 13.4 | 7.8 | 14.6 | — | 8.6 | 5.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.7 | 7.3 | 13.4 | 0.8× | 7.8 | 5.3 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 11.4 | 9.4 | 13.4 | 0.9× | 7.5 | 5.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 9.4 | 4.9 | 13.9 | 0.7× | 5.2 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 43.8 | 33.6 | 46.8 | 3.3× | 35.4 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.7 | 8.1 | 10.3 | — | 5.5 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 10.3 | 7.2 | 12.4 | 1.1× | 7.1 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 39.6 | 37.9 | 41.5 | 4.1× | 36.6 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 60.1 | 51.3 | 61.0 | 6.2× | 56.7 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.8 | 5.9 | 10.1 | — | 5.4 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 42.3 | 30.4 | 51.0 | 6.2× | 35.1 | 14.5 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 76.6 | 53.9 | 78.0 | 11.2× | 63.3 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.1 | 14.0 | 18.4 | — | 12.0 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 42.5 | 34.9 | 44.5 | 2.5× | 37.2 | 14.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 57.9 | 53.6 | 69.0 | 3.4× | 52.9 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 10.2 | 7.4 | 12.4 | — | 6.4 | 4.6 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 19.5 | 16.9 | 21.1 | 1.9× | 14.4 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 41.9 | 36.1 | 47.0 | 4.1× | 36.4 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 11.7 | 6.5 | 11.9 | — | 6.3 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 40.3 | 34.8 | 46.8 | 3.4× | 29.3 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 41.4 | 34.5 | 42.4 | 3.5× | 33.1 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 37.2 | 29.8 | 40.0 | — | 30.5 | 6.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 38.2 | 36.5 | 41.5 | 1.0× | 33.2 | 6.1 |
| python script | 66 | 0 | 66 | +230% | all files identical | 47.9 | 42.3 | 65.0 | 1.3× | 49.1 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 62.2 | 59.7 | 91.5 | 1.7× | 67.6 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 34.3 | 28.3 | 44.8 | 0.9× | 35.1 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 41.4 | 32.9 | 45.3 | 1.1× | 37.0 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 16.1 | 14.9 | 16.5 | — | 15.1 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 15.8 | 14.5 | 16.8 | 1.0× | 13.9 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.2 | 10.6 | 11.7 | 0.7× | 9.0 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 20.3 | 19.7 | 30.6 | — | 29.4 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.2 | 11.2 | 14.2 | 0.7× | 10.2 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 19.9 | 14.9 | 22.8 | — | 16.3 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 19.5 | 17.5 | 21.1 | 1.0× | 16.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.5 | 12.0 | 14.0 | 0.7× | 10.5 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 43.4 | 32.8 | 48.2 | — | 36.0 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 35.0 | 24.5 | 37.4 | — | 28.2 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 34.3 | 28.8 | 46.2 | — | 36.6 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 35.4 | 28.1 | 40.3 | — | 36.0 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 40.6 | 38.7 | 42.7 | — | 30.0 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 24.5 | 23.4 | 29.5 | — | 22.5 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 33.7 | 26.3 | 38.8 | — | 33.1 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 29.3 | 25.3 | 40.7 | — | 34.3 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 4.9s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 65.4 | 58.3 | 81.2 | — | 110 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 58.9 | 52.7 | 61.7 | — | 99.6 | 6.5 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 67.4 | 47.4 | 80.6 | 1.1× | 122 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 81.4 | 57.9 | 89.2 | 1.4× | 135 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 821 | 775 | 877 | — | 798 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 874 | 692 | 889 | 14.8× | 754 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 14.5 | 8.6 | 17.2 | — | 8.4 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.1 | 8.2 | 19.4 | — | 8.5 | 6.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 9.3 | 5.0 | 9.9 | — | 3.5 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 15.4 | 8.6 | 17.1 | — | 9.4 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 11.5 | 9.0 | 19.9 | — | 7.2 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 9.1 | 8.2 | 13.3 | — | 7.6 | 5.8 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 9.5 | 7.9 | 13.2 | 1.0× | 8.3 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 8.5 | 7.9 | 10.4 | 0.9× | 6.5 | 5.8 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 7.8 | 7.1 | 8.7 | 0.9× | 5.9 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 35.1 | 30.0 | 41.2 | 3.9× | 30.9 | 14.9 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.9 | 5.7 | 8.1 | — | 4.6 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.3 | 5.8 | 8.1 | 1.1× | 5.5 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 36.7 | 27.3 | 41.4 | 5.3× | 32.1 | 14.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 54.6 | 47.7 | 58.7 | 7.9× | 51.3 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 9.2 | 7.6 | 10.5 | — | 6.8 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 39.7 | 33.1 | 43.9 | 4.3× | 35.7 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 60.7 | 51.6 | 65.0 | 6.6× | 58.0 | 44.4 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 20.1 | 16.5 | 21.2 | — | 16.4 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 50.8 | 42.4 | 55.0 | 2.5× | 46.7 | 16.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 65.7 | 49.6 | 72.3 | 3.3× | 62.7 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 7.3 | 5.9 | 9.7 | — | 5.2 | 4.7 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 17.6 | 14.3 | 20.4 | 2.4× | 14.0 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 34.1 | 30.6 | 43.7 | 4.7× | 32.2 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 14.6 | 10.0 | 15.0 | — | 12.6 | 7.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 56.7 | 40.4 | 70.8 | 3.9× | 48.6 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 46.8 | 35.7 | 54.1 | 3.2× | 43.4 | 16.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 235 | 199 | 270 | — | 299 | 8.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 262 | 204 | 322 | 1.1× | 332 | 8.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 203 | 198 | 235 | 0.9× | 206 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 379 | 342 | 421 | 1.6× | 318 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 258 | 253 | 275 | 1.1× | 259 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 229 | 209 | 250 | 1.0× | 266 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 29.0 | 28.8 | 29.1 | — | 32.0 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 29.4 | 29.3 | 29.6 | 1.0× | 32.7 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 25.1 | 24.3 | 25.5 | 0.9× | 29.1 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 36.1 | 35.4 | 36.3 | — | 54.0 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 29.2 | 28.5 | 29.3 | 0.8× | 32.3 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 13.8 | 13.5 | 13.9 | — | 12.5 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.7 | 12.7 | 13.8 | 1.0× | 12.3 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.6 | 8.8 | 9.6 | 0.7× | 7.8 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 39.3 | 31.8 | 40.9 | — | 30.2 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 24.2 | 22.7 | 28.7 | — | 22.3 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 31.3 | 27.7 | 33.3 | — | 35.3 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 29.3 | 27.2 | 31.7 | — | 34.7 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 35.4 | 31.6 | 39.7 | — | 29.5 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 23.6 | 23.1 | 24.4 | — | 20.7 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 29.0 | 28.0 | 31.7 | — | 31.7 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 27.8 | 27.0 | 28.2 | — | 30.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49204?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.2 | 7.1 | 7.3 | — | 5.1 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 19.8 | 19.4 | 20.7 | — | 17.1 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 60.0 | 22.9 | 109 | — | 9.9 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 27.2 | 23.1 | 39.0 | 0.5× | 28.4 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 15.4 | 7.6 | 18.3 | — | 9.1 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,012 | 20,002 | 20,020 | — | 75.8 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 107 | 55.0 | 119 | — | 87.0 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 956 | 790 | 1,027 | — | 8.0 | 3.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,245 | 1,122 | 1,270 | — | 57.7 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 925 | 901 | 1,064 | — | 94.3 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 991 | 939 | 1,043 | — | 86.4 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 987 | 951 | 994 | — | 96.8 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 1,998 | 1,853 | 2,085 | — | 1,927 | 192.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,157 | 3,038 | 3,473 | — | 3,411 | 184.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,173 | 960 | 1,254 | — | 1,543 | 189.9 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,830 | 1,746 | 1,929 | — | 2,059 | 181.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
