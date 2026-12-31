# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.39; commit: 8fd6cee; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 8.5 | 7.1 |
| rg --version | 9.5 | 5.8 |
| git --version | 15.2 | 10.2 |
| python -c pass | 40.7 | 27.3 |
| node -e 0 | 70.7 | 52.6 |
| bash -c : | 9.1 | 4.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 81.7 | 73.4 | 86.6 | — | 49.6 | 4.5 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 78.8 | 63.4 | 94.1 | 1.0× | 46.6 | 4.5 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 217 | 202 | 228 | — | 189 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 435 | 428 | 458 | — | 427 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 8.9 | 7.9 | 10.1 | — | 5.6 | 5.0 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 49.7 | 47.4 | 54.8 | — | 48.0 | 15.4 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 31.8 | 28.2 | 34.2 | 3.6× | 27.9 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 13.5 | 8.4 | 14.2 | — | 6.4 | 5.0 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 42.6 | 36.3 | 49.5 | — | 39.0 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 54.6 | 51.3 | 57.0 | 4.0× | 50.9 | 17.6 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 33.7 | 26.6 | 37.7 | 2.5× | 29.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.1 | 10.7 | 17.8 | — | 12.5 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 12.7 | 10.6 | 14.2 | — | 9.9 | 5.8 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.1 | 12.7 | 19.7 | 1.5× | 12.3 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 19.6 | 13.9 | 19.8 | 1.5× | 18.1 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 19.6 | 13.9 | 20.5 | — | 15.9 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 16.2 | 12.8 | 20.6 | 1.3× | 14.0 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 9.7 | 7.8 | 10.4 | — | 7.4 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.2 | 7.2 | 12.3 | — | 7.3 | 5.6 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 5.8 | 5.0 | 7.8 | — | 4.0 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 7.4 | 6.0 | 9.1 | — | 5.4 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 9.0 | 6.3 | 11.2 | — | 7.0 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 8.8 | 7.4 | 9.9 | — | 6.0 | 5.5 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 8.3 | 7.1 | 9.3 | 0.9× | 6.3 | 5.5 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.4 | 6.9 | 11.9 | 1.2× | 7.5 | 5.5 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 7.4 | 5.2 | 9.9 | 0.8× | 4.4 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 36.7 | 28.7 | 41.0 | 4.2× | 33.4 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.1 | 6.4 | 9.4 | — | 5.7 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.3 | 6.5 | 7.3 | 1.0× | 5.0 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 35.3 | 32.3 | 39.0 | 4.9× | 34.3 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.0 | 48.2 | 55.9 | 7.7× | 52.9 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.3 | 5.5 | 9.2 | — | 4.9 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 36.8 | 30.5 | 39.2 | 5.8× | 32.4 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 49.3 | 44.7 | 53.4 | 7.8× | 48.6 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.1 | 11.5 | 22.8 | — | 11.7 | 5.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.6 | 39.0 | 43.7 | 3.2× | 38.1 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.1 | 49.1 | 55.2 | 3.9× | 51.7 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 7.3 | 6.5 | 10.6 | — | 5.6 | 4.8 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 15.5 | 15.1 | 16.3 | 2.1× | 12.8 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 31.7 | 28.8 | 34.8 | 4.3× | 28.8 | 14.4 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 8.4 | 6.5 | 10.8 | — | 6.0 | 4.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 34.0 | 29.9 | 50.0 | 4.0× | 29.7 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 35.6 | 27.0 | 39.7 | 4.2× | 30.8 | 14.6 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 28.4 | 27.2 | 31.9 | — | 28.5 | 6.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 32.0 | 30.9 | 35.6 | 1.1× | 30.7 | 6.4 |
| python script | 66 | 0 | 66 | +230% | all files identical | 54.9 | 48.0 | 58.1 | 1.9× | 49.1 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 79.9 | 74.9 | 90.5 | 2.8× | 72.2 | 16.1 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 36.4 | 31.2 | 43.4 | 1.3× | 36.3 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 42.4 | 29.9 | 56.0 | 1.5× | 41.3 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 20.3 | 15.8 | 21.4 | — | 16.8 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 17.8 | 15.6 | 18.9 | 0.9× | 14.8 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.5 | 11.1 | 12.5 | 0.6× | 9.5 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 21.1 | 17.7 | 22.4 | — | 27.4 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.3 | 10.5 | 15.8 | 0.6× | 10.6 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.9 | 15.5 | 22.8 | — | 16.1 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.7 | 16.5 | 18.9 | 0.9× | 14.9 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.9 | 10.5 | 16.7 | 0.7× | 10.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 41.9 | 36.7 | 44.0 | — | 34.5 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 26.3 | 23.6 | 29.7 | — | 23.9 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 30.4 | 27.5 | 31.4 | — | 29.3 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 31.2 | 26.8 | 37.8 | — | 31.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 151 | 159 | — | 100% | 38.1 | 27.0 | 46.1 | — | 31.5 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 26.4 | 20.9 | 34.1 | — | 24.0 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 31.2 | 22.3 | 35.3 | — | 30.4 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 31.5 | 22.9 | 39.6 | — | 32.6 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 5.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 59.2 | 52.3 | 65.4 | — | 116 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 58.1 | 44.8 | 59.0 | — | 116 | 6.9 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 55.2 | 39.5 | 57.7 | 1.0× | 109 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 64.5 | 61.6 | 78.8 | 1.1× | 138 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 770 | 730 | 823 | — | 768 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 760 | 716 | 784 | 13.1× | 747 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.8 | 10.2 | 17.1 | — | 9.2 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.6 | 9.3 | 14.7 | — | 8.3 | 6.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 7.8 | 5.4 | 9.1 | — | 4.1 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 12.9 | 10.2 | 14.4 | — | 9.1 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 10.9 | 7.6 | 13.4 | — | 6.7 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 11.8 | 10.6 | 13.6 | — | 7.9 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 15.3 | 10.8 | 16.8 | 1.3× | 9.4 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 12.4 | 11.1 | 17.0 | 1.0× | 9.1 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 13.0 | 10.2 | 14.8 | 1.1× | 8.1 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 41.6 | 29.7 | 46.4 | 3.5× | 34.3 | 14.9 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.3 | 7.1 | 11.4 | — | 5.6 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 10.7 | 7.2 | 14.8 | 1.0× | 6.9 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 45.7 | 42.8 | 48.8 | 4.4× | 38.8 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 69.3 | 60.3 | 75.4 | 6.7× | 58.5 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.9 | 8.0 | 14.5 | — | 8.5 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 42.0 | 37.8 | 46.2 | 3.3× | 38.0 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 69.4 | 54.8 | 73.1 | 5.4× | 63.4 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 21.9 | 19.7 | 27.3 | — | 18.9 | 8.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 53.2 | 47.6 | 56.1 | 2.4× | 48.8 | 16.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 71.6 | 61.3 | 74.1 | 3.3× | 67.1 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.5 | 6.2 | 10.1 | — | 5.4 | 4.9 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 17.0 | 14.7 | 18.9 | 2.0× | 13.5 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 30.7 | 25.9 | 50.9 | 3.6× | 32.0 | 14.6 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 18.4 | 15.9 | 21.6 | — | 13.8 | 7.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 54.8 | 41.1 | 63.3 | 3.0× | 41.0 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 44.8 | 34.2 | 45.5 | 2.4× | 36.9 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 328 | 281 | 337 | — | 426 | 8.8 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 341 | 280 | 356 | 1.0× | 443 | 8.8 |
| python script | 66 | 0 | 66 | +214% | all files identical | 317 | 231 | 340 | 1.0× | 271 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 546 | 500 | 716 | 1.7× | 478 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 370 | 309 | 408 | 1.1× | 359 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 318 | 282 | 327 | 1.0× | 385 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 26.1 | 23.8 | 26.7 | — | 34.7 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 24.7 | 23.6 | 26.2 | 0.9× | 32.6 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.1 | 18.0 | 19.4 | 0.7× | 27.9 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 36.2 | 32.6 | 38.6 | — | 65.2 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 26.5 | 24.9 | 27.3 | 0.7× | 33.6 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 19.4 | 17.1 | 19.9 | — | 16.2 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 17.2 | 14.6 | 18.8 | 0.9× | 15.9 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.2 | 11.7 | 14.0 | 0.6× | 10.6 | 8.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 48.0 | 35.6 | 49.3 | — | 38.3 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 33.7 | 24.6 | 37.7 | — | 27.3 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 38.1 | 31.6 | 51.7 | — | 42.7 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 35.4 | 34.3 | 45.4 | — | 44.4 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 42.3 | 37.2 | 45.8 | — | 38.7 | 12.6 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 33.8 | 29.1 | 34.8 | — | 27.1 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 36.0 | 31.9 | 38.0 | — | 40.5 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 34.6 | 31.6 | 38.2 | — | 40.2 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49197?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 10.0 | 8.3 | 11.6 | — | 6.6 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 65 | 82 | — | PID found | 31.4 | 21.6 | 52.4 | — | 22.6 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 13.4 | 10.5 | 15.8 | — | 9.2 | 3.8 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 60.0 | 39.6 | 70.1 | 4.5× | 39.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 17.2 | 8.4 | 50.0 | — | 12.3 | 3.8 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,009 | 20,002 | 20,015 | — | 105 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 149 | 72.9 | 479 | — | 123 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 874 | 825 | 965 | — | 10.0 | 3.9 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,250 | 1,114 | 1,331 | — | 54.1 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 992 | 929 | 1,080 | — | 102 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 996 | 914 | 1,119 | — | 117 | 25.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 902 | 837 | 1,007 | — | 110 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,373 | 2,173 | 2,411 | — | 2,389 | 191.1 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 4,230 | 4,079 | 4,460 | — | 4,927 | 187.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,339 | 1,261 | 1,581 | — | 2,172 | 190.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,357 | 2,232 | 2,466 | — | 2,693 | 184.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
