# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.9 | 4.1 |
| rg --version | 4.4 | 3.1 |
| git --version | 10.4 | 6.3 |
| python -c pass | 18.3 | 16.3 |
| node -e 0 | 37.9 | 35.6 |
| bash -c : | 5.0 | 3.6 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 56.6 | 44.1 | 60.8 | — | 34.7 | 4.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 55.5 | 42.3 | 59.5 | 1.0× | 33.4 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 179 | 140 | 183 | — | 140 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 343 | 294 | 380 | — | 328 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 7.0 | 6.0 | 7.2 | — | 4.1 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 35.5 | 32.0 | 37.3 | — | 32.8 | 15.2 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 24.9 | 22.4 | 25.6 | 3.6× | 22.8 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 6.4 | 6.3 | 6.7 | — | 4.3 | 4.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 30.3 | 27.4 | 30.9 | — | 27.4 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 41.8 | 37.5 | 42.5 | 6.5× | 38.4 | 17.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 22.2 | 20.7 | 24.0 | 3.4× | 20.3 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 13.3 | 8.2 | 16.9 | — | 10.0 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 13.6 | 8.9 | 16.0 | — | 9.9 | 5.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 13.4 | 10.5 | 16.0 | 1.0× | 8.7 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 12.2 | 8.4 | 23.7 | 0.9× | 11.6 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 14.0 | 11.7 | 15.9 | — | 12.0 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 14.5 | 9.7 | 20.9 | 1.1× | 10.8 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 9.9 | 6.9 | 11.8 | — | 6.5 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.5 | 6.5 | 9.4 | — | 5.2 | 5.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.2 | 3.8 | 6.1 | — | 2.6 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 6.1 | 4.7 | 7.6 | — | 4.2 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 6.3 | 6.0 | 9.4 | — | 4.8 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 8.3 | 5.7 | 11.9 | — | 6.7 | 5.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 9.1 | 6.6 | 11.1 | 1.1× | 6.6 | 5.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 9.2 | 6.6 | 9.5 | 1.1× | 6.0 | 5.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 6.3 | 4.3 | 7.1 | 0.8× | 4.3 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 36.8 | 32.0 | 38.5 | 4.4× | 31.6 | 14.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.0 | 6.0 | 7.5 | — | 4.7 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.8 | 5.7 | 8.1 | 1.1× | 5.3 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 34.8 | 25.5 | 38.0 | 4.9× | 29.6 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 53.7 | 47.6 | 55.6 | 7.6× | 52.0 | 43.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 6.7 | 5.3 | 7.4 | — | 4.6 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 31.7 | 27.9 | 33.5 | 4.7× | 31.5 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 49.4 | 43.9 | 54.7 | 7.4× | 48.8 | 43.5 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 11.0 | 8.9 | 11.8 | — | 8.4 | 5.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 29.7 | 29.0 | 33.3 | 2.7× | 27.9 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.6 | 41.8 | 45.2 | 4.0× | 42.2 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 5.9 | 5.4 | 7.0 | — | 4.0 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 12.6 | 12.2 | 16.1 | 2.1× | 10.8 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 27.1 | 25.3 | 27.8 | 4.6× | 24.3 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 6.0 | 5.3 | 6.1 | — | 4.1 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 26.7 | 24.6 | 30.5 | 4.5× | 22.2 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 26.3 | 24.4 | 26.7 | 4.4× | 23.2 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 25.9 | 19.5 | 31.2 | — | 21.2 | 6.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 22.9 | 18.4 | 26.8 | 0.9× | 20.0 | 6.2 |
| python script | 66 | 0 | 66 | +230% | all files identical | 40.1 | 36.3 | 41.4 | 1.5× | 37.7 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 54.5 | 48.1 | 61.0 | 2.1× | 49.4 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 24.3 | 21.0 | 25.9 | 0.9× | 25.9 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 27.7 | 24.5 | 33.6 | 1.1× | 26.8 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 16.4 | 14.5 | 17.0 | — | 13.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 15.9 | 14.5 | 17.0 | 1.0× | 13.6 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 10.7 | 10.1 | 11.3 | 0.7× | 8.7 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 17.4 | 16.1 | 19.0 | — | 23.8 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.0 | 10.9 | 13.0 | 0.7× | 10.1 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.0 | 12.0 | 17.1 | — | 12.2 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.3 | 11.6 | 15.3 | 0.9× | 11.7 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.7 | 7.9 | 11.7 | 0.6× | 7.7 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 29.6 | 23.9 | 32.2 | — | 23.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 21.5 | 19.8 | 23.4 | — | 18.8 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 22.9 | 21.1 | 25.7 | — | 23.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 23.6 | 20.9 | 25.1 | — | 22.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 151 | 159 | — | 100% | 28.9 | 26.8 | 31.8 | — | 23.7 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 19.6 | 17.9 | 21.6 | — | 17.4 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 22.4 | 20.8 | 25.7 | — | 22.4 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 24.3 | 20.9 | 26.3 | — | 23.2 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 41.4 | 36.8 | 45.1 | — | 72.8 | 7.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 40.2 | 32.1 | 44.1 | — | 71.6 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 38.0 | 33.4 | 41.6 | 0.9× | 73.0 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 39.6 | 33.5 | 44.2 | 1.0× | 91.1 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 575 | 532 | 584 | — | 567 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 577 | 547 | 649 | 14.4× | 578 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.8 | 8.5 | 11.0 | — | 8.0 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.3 | 9.2 | 11.7 | — | 7.0 | 6.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.0 | 4.7 | 6.1 | — | 2.8 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 10.5 | 9.1 | 12.1 | — | 7.8 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.1 | 7.1 | 9.9 | — | 5.5 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 7.8 | 6.4 | 9.7 | — | 6.2 | 5.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 7.9 | 7.5 | 10.0 | 1.0× | 6.0 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 8.6 | 7.0 | 10.2 | 1.1× | 6.1 | 5.9 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 7.0 | 6.1 | 9.4 | 0.9× | 5.3 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 27.9 | 21.3 | 30.8 | 3.6× | 22.9 | 14.9 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.2 | 6.5 | 10.1 | — | 5.2 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.0 | 6.4 | 11.4 | 1.0× | 5.3 | 2.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 30.1 | 21.3 | 32.0 | 3.3× | 27.3 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.0 | 41.6 | 78.0 | 6.0× | 49.2 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 10.4 | 7.8 | 11.3 | — | 6.6 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 32.5 | 26.3 | 36.2 | 3.1× | 28.8 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 64.5 | 45.3 | 81.1 | 6.2× | 51.2 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 23.1 | 18.2 | 25.0 | — | 20.0 | 8.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 62.5 | 46.6 | 70.5 | 2.7× | 53.7 | 15.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 67.0 | 57.4 | 80.1 | 2.9× | 67.3 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 10.6 | 9.2 | 16.2 | — | 7.0 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 21.4 | 18.3 | 24.2 | 2.0× | 16.4 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 43.0 | 36.0 | 50.4 | 4.0× | 37.1 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 16.2 | 11.9 | 24.0 | — | 14.1 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 58.7 | 37.5 | 60.5 | 3.6× | 43.0 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 47.1 | 33.1 | 69.1 | 2.9× | 41.7 | 16.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 211 | 190 | 239 | — | 300 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 244 | 189 | 290 | 1.2× | 339 | 8.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 209 | 177 | 234 | 1.0× | 214 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 429 | 317 | 521 | 2.0× | 350 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 267 | 231 | 320 | 1.3× | 256 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 212 | 198 | 241 | 1.0× | 267 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 32.6 | 29.3 | 37.3 | — | 38.7 | 8.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 35.9 | 30.6 | 37.7 | 1.1× | 41.3 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 28.6 | 25.2 | 34.9 | 0.9× | 35.0 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 49.5 | 40.2 | 51.0 | — | 67.9 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 36.4 | 31.7 | 37.9 | 0.7× | 42.8 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.3 | 12.6 | 18.5 | — | 14.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 14.5 | 12.3 | 17.8 | 1.0× | 13.5 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.4 | 8.5 | 11.4 | 0.7× | 8.3 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 34.2 | 29.7 | 34.3 | — | 27.8 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 21.4 | 19.5 | 22.3 | — | 18.5 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.3 | 26.7 | 30.5 | — | 31.7 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 29.1 | 24.1 | 32.0 | — | 31.4 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 34.8 | 31.8 | 35.8 | — | 28.8 | 12.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 21.7 | 19.3 | 22.1 | — | 18.9 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 29.0 | 25.7 | 36.1 | — | 31.9 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 27.8 | 23.4 | 29.6 | — | 30.4 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49201?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 6.8 | 6.1 | 8.6 | — | 4.8 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 61 | 78 | — | PID found | 16.6 | 16.2 | 18.5 | — | 14.4 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 11.5 | 9.5 | 12.2 | — | 7.2 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 53.1 | 26.3 | 71.4 | 4.6× | 36.1 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 12.2 | 6.5 | 40.2 | — | 7.8 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,015 | 20,002 | 20,017 | — | 101 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 139 | 87.5 | 232 | — | 98.2 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 908 | 804 | 991 | — | 7.1 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,250 | 1,156 | 1,316 | — | 46.4 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 909 | 866 | 943 | — | 77.9 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 987 | 881 | 1,091 | — | 107 | 25.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 969 | 827 | 1,083 | — | 102 | 25.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,332 | 2,119 | 2,429 | — | 2,250 | 190.9 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,772 | 3,506 | 3,948 | — | 4,357 | 187.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,197 | 1,144 | 1,365 | — | 1,750 | 189.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,016 | 1,986 | 2,411 | — | 2,361 | 182.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
