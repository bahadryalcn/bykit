# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 6.2 | 5.9 |
| rg --version | 5.5 | 5.0 |
| git --version | 10.0 | 8.3 |
| python -c pass | 25.4 | 21.7 |
| node -e 0 | 50.4 | 41.5 |
| bash -c : | 5.9 | 4.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 66.2 | 53.9 | 96.3 | — | 46.8 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 63.0 | 52.9 | 87.7 | 1.0× | 44.4 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 177 | 164 | 242 | — | 164 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 369 | 354 | 458 | — | 388 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 9.3 | 8.9 | 10.1 | — | 5.9 | 4.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 50.8 | 47.9 | 57.9 | — | 47.9 | 15.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 35.0 | 32.5 | 35.8 | 3.8× | 30.3 | 13.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 13.6 | 10.6 | 15.1 | — | 8.0 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 57.7 | 51.6 | 86.0 | — | 52.7 | 15.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 81.3 | 75.0 | 83.7 | 6.0× | 74.2 | 17.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 41.6 | 29.2 | 63.4 | 3.1× | 38.9 | 14.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.5s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 13.8 | 9.5 | 17.6 | — | 12.1 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 14.8 | 12.5 | 18.8 | — | 11.3 | 5.8 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.4 | 16.7 | 22.1 | 1.3× | 12.5 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 21.9 | 17.2 | 34.4 | 1.5× | 20.5 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 20.8 | 13.1 | 22.4 | — | 16.1 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 19.5 | 15.0 | 24.1 | 1.3× | 15.9 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 12.1 | 10.3 | 16.8 | — | 7.6 | 5.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 17.4 | 10.2 | 18.7 | — | 11.2 | 5.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 9.4 | 6.5 | 10.0 | — | 4.5 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 10.0 | 7.7 | 10.8 | — | 5.5 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.8 | 9.5 | 14.7 | — | 6.7 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.7 | 9.4 | 14.4 | — | 6.6 | 5.6 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.9 | 10.0 | 12.7 | 1.0× | 6.7 | 5.6 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 12.0 | 9.9 | 13.5 | 1.1× | 6.6 | 5.6 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 7.6 | 6.7 | 12.6 | 0.7× | 4.6 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 43.7 | 38.1 | 45.2 | 4.1× | 35.1 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.7 | 8.1 | 11.7 | — | 5.0 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 12.6 | 8.2 | 15.2 | 1.2× | 6.9 | 2.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 42.8 | 38.4 | 53.9 | 4.0× | 38.0 | 14.4 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 71.4 | 57.7 | 72.6 | 6.7× | 56.3 | 43.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 10.9 | 8.2 | 13.0 | — | 6.1 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 44.7 | 34.1 | 48.2 | 4.1× | 36.5 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 71.3 | 64.8 | 78.4 | 6.6× | 58.2 | 43.5 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.8 | 16.2 | 20.9 | — | 13.5 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 37.5 | 34.7 | 40.1 | 2.1× | 31.0 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 74.4 | 61.0 | 74.9 | 4.2× | 52.5 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 12.4 | 8.9 | 14.4 | — | 6.2 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 25.8 | 19.4 | 30.9 | 2.1× | 16.2 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 45.5 | 37.5 | 56.6 | 3.7× | 36.2 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 11.3 | 8.7 | 17.4 | — | 7.3 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 48.9 | 38.7 | 69.0 | 4.3× | 37.6 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 44.1 | 38.1 | 52.1 | 3.9× | 39.8 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 41.1 | 37.5 | 46.0 | — | 32.5 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 37.1 | 33.3 | 47.4 | 0.9× | 30.1 | 6.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 66.6 | 58.9 | 75.3 | 1.6× | 61.6 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 125 | 91.0 | 127 | 3.0× | 88.1 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 46.4 | 39.8 | 74.6 | 1.1× | 45.1 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 58.1 | 44.1 | 70.0 | 1.4× | 40.5 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 26.0 | 22.1 | 32.8 | — | 20.7 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 21.9 | 19.7 | 22.2 | 0.8× | 18.2 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 14.5 | 13.0 | 22.3 | 0.6× | 12.8 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 36.0 | 26.1 | 39.5 | — | 31.1 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 28.0 | 16.4 | 30.2 | 0.8× | 14.5 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 32.8 | 19.2 | 38.0 | — | 19.3 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 20.9 | 16.6 | 34.4 | 0.6× | 16.4 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 18.9 | 10.8 | 23.6 | 0.6× | 10.6 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 39.1 | 29.9 | 46.4 | — | 33.1 | 12.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 29.7 | 21.8 | 31.2 | — | 24.4 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 32.1 | 28.4 | 37.9 | — | 32.3 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 32.8 | 28.9 | 44.4 | — | 36.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 40.3 | 30.7 | 44.0 | — | 29.0 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 26.9 | 21.1 | 29.5 | — | 21.5 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 31.8 | 24.2 | 35.8 | — | 29.4 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 30.7 | 24.6 | 41.9 | — | 31.4 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 6.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 55.4 | 41.4 | 79.5 | — | 106 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 58.0 | 41.9 | 64.5 | — | 93.2 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 56.8 | 40.6 | 88.4 | 1.0× | 109 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 59.3 | 38.4 | 91.5 | 1.0× | 122 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 762 | 582 | 840 | — | 717 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 672 | 547 | 747 | 11.6× | 675 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 8.1 | 7.5 | 9.7 | — | 6.4 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.1 | 7.5 | 13.3 | — | 7.1 | 6.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 5.7 | 4.1 | 7.9 | — | 3.3 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 9.4 | 8.2 | 10.1 | — | 7.7 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 6.5 | 5.7 | 13.2 | — | 6.1 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 7.5 | 7.4 | 8.5 | — | 6.0 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 7.6 | 7.3 | 8.8 | 1.0× | 6.6 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 7.7 | 7.2 | 8.4 | 1.0× | 6.0 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 7.2 | 6.8 | 8.5 | 1.0× | 5.8 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 26.1 | 23.7 | 35.1 | 3.5× | 25.4 | 14.7 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 5.4 | 5.0 | 6.0 | — | 3.8 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.5 | 4.8 | 6.4 | 1.0× | 4.1 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 25.0 | 22.2 | 30.0 | 4.6× | 23.4 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 45.9 | 39.0 | 46.6 | 8.4× | 42.9 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 8.3 | 8.2 | 8.8 | — | 6.6 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 29.1 | 28.7 | 32.7 | 3.5× | 27.1 | 15.6 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 47.9 | 45.3 | 49.2 | 5.7× | 48.6 | 44.6 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.9 | 13.3 | 14.3 | — | 12.4 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.9 | 35.4 | 38.6 | 2.6× | 33.9 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.8 | 47.3 | 50.1 | 3.5× | 47.2 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 5.2 | 5.1 | 5.6 | — | 3.6 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 11.6 | 11.3 | 12.6 | 2.2× | 9.4 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 22.2 | 21.9 | 22.8 | 4.3× | 20.3 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 11.8 | 9.7 | 12.3 | — | 9.6 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 37.2 | 35.3 | 39.9 | 3.2× | 31.9 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 30.6 | 29.3 | 35.6 | 2.6× | 28.8 | 16.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 309 | 229 | 334 | — | 396 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 283 | 194 | 327 | 0.9× | 377 | 8.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 232 | 176 | 240 | 0.8× | 215 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 408 | 311 | 505 | 1.3× | 338 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 326 | 232 | 347 | 1.1× | 307 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 236 | 211 | 286 | 0.8× | 293 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 35.3 | 30.6 | 37.8 | — | 39.9 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 33.0 | 31.8 | 35.3 | 0.9× | 36.9 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 27.1 | 25.8 | 35.2 | 0.8× | 35.1 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 53.2 | 45.4 | 58.4 | — | 85.6 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 45.4 | 39.1 | 50.1 | 0.9× | 53.2 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.7 | 12.7 | 18.8 | — | 16.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 19.1 | 12.3 | 20.1 | 1.1× | 16.2 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.5 | 8.6 | 13.2 | 0.7× | 9.7 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 34.1 | 30.2 | 42.4 | — | 29.8 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 21.5 | 20.9 | 25.6 | — | 19.8 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.4 | 26.0 | 30.7 | — | 31.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 25.5 | 24.9 | 28.2 | — | 32.3 | 12.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 168 | 176 | — | 100% | 31.9 | 28.3 | 32.5 | — | 26.6 | 12.6 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 21.3 | 20.5 | 22.0 | — | 18.9 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 26.5 | 25.9 | 27.3 | — | 29.1 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 25.6 | 24.9 | 26.3 | — | 28.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49204?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 5.9 | 5.7 | 6.1 | — | 4.2 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 61 | 78 | — | PID found | 17.1 | 16.4 | 18.0 | — | 14.5 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 79.3 | 14.1 | 109 | — | 10.7 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 26.3 | 21.2 | 37.2 | 0.3× | 26.6 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 53 | 62 | — | 200 OK | 9.4 | 6.4 | 20.2 | — | 8.2 | 3.6 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,011 | 20,006 | 20,012 | — | 67.9 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 90.1 | 73.1 | 100 | — | 71.9 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 957 | 768 | 985 | — | 8.2 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,254 | 1,167 | 1,314 | — | 58.7 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 960 | 906 | 991 | — | 93.0 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 996 | 791 | 1,069 | — | 94.7 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 930 | 760 | 1,001 | — | 90.4 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 157 | 199 | — | 4/4 PNGs | 2,259 | 2,107 | 2,577 | — | 2,580 | 190.9 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,605 | 3,468 | 4,884 | — | 4,664 | 187.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,258 | 1,037 | 1,387 | — | 1,994 | 190.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,991 | 1,627 | 2,000 | — | 2,358 | 183.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
