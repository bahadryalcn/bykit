# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.35; commit: 39cd9e3; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.8 | 4.3 |
| rg --version | 7.4 | 3.3 |
| git --version | 10.7 | 6.6 |
| python -c pass | 23.1 | 17.0 |
| node -e 0 | 52.6 | 37.9 |
| bash -c : | 6.0 | 3.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 49.4 | 47.8 | 65.4 | — | 33.1 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 53.1 | 46.5 | 63.0 | 1.1× | 33.5 | 4.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 168 | 143 | 198 | — | 142 | 12.9 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 327 | 308 | 365 | — | 315 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 7.5 | 5.9 | 7.7 | — | 4.4 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 38.0 | 33.5 | 39.8 | — | 35.6 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 24.4 | 22.4 | 25.2 | 3.2× | 21.5 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 6.8 | 6.3 | 7.7 | — | 4.4 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 31.0 | 27.9 | 35.5 | — | 28.1 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 40.6 | 39.0 | 41.7 | 5.9× | 38.9 | 17.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 23.1 | 22.1 | 24.5 | 3.4× | 21.5 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 8.8 | 7.7 | 12.8 | — | 10.1 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 11.4 | 9.0 | 13.1 | — | 8.9 | 5.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 14.7 | 10.9 | 15.2 | 1.3× | 8.7 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 13.1 | 10.5 | 17.5 | 1.2× | 14.5 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 15.0 | 11.0 | 18.7 | — | 12.6 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 15.4 | 10.2 | 19.3 | 1.4× | 13.2 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 5.8 | 5.2 | 6.5 | — | 4.5 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.7 | 5.4 | 6.9 | — | 4.4 | 5.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.5 | 3.0 | 4.3 | — | 2.2 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 4.2 | 4.0 | 5.7 | — | 3.3 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 5.0 | 4.8 | 6.8 | — | 4.2 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 7.1 | 5.5 | 8.0 | — | 5.2 | 5.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 6.6 | 5.7 | 8.0 | 0.9× | 5.2 | 5.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 6.2 | 5.9 | 6.7 | 0.9× | 4.7 | 5.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 4.8 | 4.1 | 6.3 | 0.7× | 3.3 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 25.9 | 22.5 | 33.8 | 3.7× | 24.2 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 4.9 | 4.8 | 5.4 | — | 3.5 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.2 | 4.7 | 5.8 | 1.1× | 3.9 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 24.0 | 22.2 | 24.6 | 4.9× | 22.5 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 41.2 | 38.9 | 42.2 | 8.4× | 39.8 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 5.1 | 5.1 | 5.2 | — | 3.5 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 24.3 | 24.0 | 24.5 | 4.8× | 21.9 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 40.5 | 38.0 | 40.8 | 7.9× | 39.0 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 9.7 | 8.9 | 9.9 | — | 7.0 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.8 | 24.5 | 26.4 | 2.7× | 23.4 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 37.7 | 36.1 | 39.0 | 3.9× | 36.5 | 41.2 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 5.2 | 5.1 | 6.1 | — | 3.7 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 11.6 | 11.2 | 12.3 | 2.3× | 9.6 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 22.6 | 22.3 | 23.1 | 4.4× | 20.4 | 14.6 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 5.4 | 5.1 | 5.9 | — | 3.8 | 4.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 25.9 | 23.7 | 26.4 | 4.8× | 20.9 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 23.9 | 22.9 | 24.7 | 4.4× | 21.5 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 25.1 | 21.3 | 29.8 | — | 21.8 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 21.2 | 19.5 | 26.3 | 0.8× | 19.2 | 6.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 36.3 | 32.7 | 38.0 | 1.4× | 33.4 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 50.8 | 44.8 | 52.3 | 2.0× | 44.0 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 21.1 | 18.9 | 24.3 | 0.8× | 23.3 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 26.9 | 22.9 | 27.4 | 1.1× | 24.3 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 14.4 | 12.3 | 14.8 | — | 11.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 14.2 | 12.5 | 15.2 | 1.0× | 11.8 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 9.7 | 9.0 | 10.2 | 0.7× | 7.9 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 13.9 | 13.2 | 17.9 | — | 20.4 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 11.0 | 9.3 | 11.2 | 0.8× | 8.6 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.3 | 10.9 | 15.0 | — | 12.0 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.5 | 11.3 | 14.0 | 0.9× | 10.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.3 | 7.6 | 9.5 | 0.6× | 7.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 28.1 | 24.5 | 32.9 | — | 23.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 20.5 | 17.4 | 23.4 | — | 18.4 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 24.3 | 22.9 | 26.2 | — | 25.4 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 23.6 | 20.4 | 25.3 | — | 23.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 28.8 | 25.0 | 30.3 | — | 23.1 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 20.8 | 18.2 | 21.4 | — | 17.3 | 12.6 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 20.9 | 20.0 | 22.5 | — | 20.7 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 20.4 | 20.1 | 23.9 | — | 21.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 43.2 | 40.7 | 71.5 | — | 76.7 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 38.0 | 35.2 | 42.6 | — | 63.7 | 6.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 38.9 | 34.7 | 40.8 | 1.0× | 69.5 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 55.9 | 38.0 | 71.1 | 1.5× | 87.8 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 570 | 527 | 623 | — | 561 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 595 | 546 | 624 | 15.7× | 572 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.1 | 7.2 | 10.7 | — | 6.2 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.3 | 7.3 | 10.9 | — | 6.2 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.4 | 3.8 | 7.7 | — | 2.7 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 10.7 | 8.2 | 11.5 | — | 6.9 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.1 | 5.7 | 8.9 | — | 4.6 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 10.4 | 8.0 | 10.6 | — | 6.4 | 5.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 10.2 | 7.4 | 10.3 | 1.0× | 6.0 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 10.1 | 7.1 | 10.5 | 1.0× | 6.0 | 5.9 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 9.5 | 6.4 | 9.6 | 0.9× | 5.4 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 29.6 | 24.7 | 30.3 | 2.9× | 23.2 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.8 | 5.4 | 8.3 | — | 4.0 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 8.1 | 5.3 | 8.6 | 1.0× | 4.3 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 31.5 | 24.3 | 32.0 | 4.0× | 24.6 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 56.4 | 40.5 | 57.1 | 7.2× | 43.0 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 10.4 | 7.3 | 10.8 | — | 6.2 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 33.0 | 26.3 | 34.2 | 3.2× | 26.5 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 58.1 | 43.2 | 59.5 | 5.6× | 45.6 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 15.1 | 14.2 | 16.3 | — | 13.1 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 40.7 | 39.0 | 42.1 | 2.7× | 37.4 | 16.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.1 | 48.5 | 57.2 | 3.4× | 50.8 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 7.8 | 5.3 | 8.1 | — | 4.0 | 4.7 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 15.7 | 12.2 | 16.2 | 2.0× | 10.8 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 30.1 | 24.3 | 30.7 | 3.9× | 24.3 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 13.1 | 11.3 | 13.5 | — | 9.4 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 43.6 | 39.2 | 45.4 | 3.3× | 34.9 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 36.0 | 32.4 | 36.3 | 2.7× | 30.2 | 16.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 208 | 201 | 216 | — | 272 | 8.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 203 | 196 | 218 | 1.0× | 271 | 8.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 191 | 183 | 213 | 0.9× | 190 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 321 | 318 | 343 | 1.5× | 297 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 247 | 240 | 359 | 1.2× | 254 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 208 | 199 | 255 | 1.0× | 249 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 18.0 | 17.0 | 18.4 | — | 21.3 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 18.1 | 17.3 | 18.3 | 1.0× | 21.2 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.8 | 13.3 | 14.5 | 0.8× | 18.6 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 24.3 | 23.9 | 25.0 | — | 43.2 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.7 | 17.3 | 18.0 | 0.7× | 21.1 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.9 | 12.7 | 13.3 | — | 11.9 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.9 | 12.6 | 13.2 | 1.0× | 11.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.9 | 8.9 | 9.6 | 0.7× | 7.4 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 34.8 | 32.0 | 35.5 | — | 28.1 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 22.5 | 20.9 | 23.0 | — | 19.4 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 27.6 | 26.5 | 34.2 | — | 30.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 26.3 | 26.3 | 26.9 | — | 29.7 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 36.2 | 33.2 | 36.4 | — | 29.4 | 13.0 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 22.9 | 21.8 | 23.5 | — | 20.0 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 29.0 | 26.9 | 34.9 | — | 31.0 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 27.6 | 25.7 | 29.2 | — | 30.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49197?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 6.0 | 5.9 | 6.2 | — | 4.3 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 62 | 79 | — | PID found | 16.8 | 16.1 | 17.1 | — | 14.0 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 28.1 | 10.0 | 35.4 | — | 6.9 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 25.3 | 24.1 | 26.5 | 0.9× | 25.0 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 7.4 | 5.7 | 23.4 | — | 5.7 | 3.6 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,010 | 20,002 | 20,021 | — | 68.7 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 89.1 | 52.7 | 734 | — | 78.3 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 921 | 770 | 1,000 | — | 5.8 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,180 | 1,090 | 1,331 | — | 41.4 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 963 | 848 | 1,017 | — | 64.4 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 931 | 795 | 1,072 | — | 73.1 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 934 | 880 | 1,027 | — | 78.3 | 25.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 1,870 | 1,675 | 1,870 | — | 1,657 | 190.9 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 2,975 | 2,700 | 2,985 | — | 3,032 | 187.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 903 | 860 | 1,030 | — | 1,308 | 188.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,403 | 1,359 | 1,533 | — | 1,510 | 181.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
