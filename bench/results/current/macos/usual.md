# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.6 | 6.5 |
| rg --version | 8.9 | 7.0 |
| git --version | 15.5 | 10.2 |
| python -c pass | 32.9 | 26.4 |
| node -e 0 | 67.4 | 50.1 |
| bash -c : | 7.5 | 4.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 87.3 | 80.7 | 102 | — | 51.9 | 4.1 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 83.1 | 77.0 | 89.0 | 1.0× | 52.6 | 4.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 251 | 218 | 264 | — | 214 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 524 | 502 | 539 | — | 487 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 12.2 | 8.8 | 16.1 | — | 7.5 | 4.6 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 65.7 | 59.1 | 78.8 | — | 60.2 | 15.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 42.3 | 33.1 | 49.4 | 3.5× | 35.6 | 14.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 11.8 | 9.5 | 13.0 | — | 6.7 | 4.5 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 56.7 | 45.6 | 58.5 | — | 49.5 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 73.7 | 61.8 | 86.0 | 6.3× | 67.6 | 17.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 39.6 | 34.1 | 46.8 | 3.4× | 36.0 | 13.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 20.3 | 14.6 | 22.0 | — | 12.5 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.3 | 18.0 | 22.8 | — | 11.4 | 5.8 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 20.1 | 17.3 | 23.9 | 1.0× | 11.5 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 26.7 | 14.0 | 30.8 | 1.4× | 16.6 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 18.0 | 15.5 | 24.3 | — | 14.2 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 21.3 | 14.3 | 31.9 | 1.1× | 15.7 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 16.5 | 13.0 | 17.0 | — | 12.4 | 8.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 16.4 | 13.2 | 18.3 | — | 13.7 | 8.1 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 6.8 | 4.5 | 9.7 | — | 5.5 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 7.9 | 6.2 | 10.5 | — | 5.6 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.7 | 7.4 | 12.1 | — | 7.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 16.0 | 13.3 | 20.8 | — | 14.0 | 8.2 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 14.4 | 12.7 | 16.2 | 0.9× | 12.0 | 8.1 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 9.0 | 7.6 | 12.2 | 0.6× | 5.4 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 35.6 | 30.2 | 37.4 | 2.2× | 32.2 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 9.7 | 7.5 | 11.9 | — | 6.2 | 3.8 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.7 | 7.8 | 10.1 | 1.0× | 6.6 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 41.5 | 33.1 | 45.2 | 4.3× | 35.6 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 62.8 | 47.6 | 72.6 | 6.5× | 58.9 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.5 | 7.4 | 10.1 | — | 6.3 | 3.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 40.2 | 38.1 | 46.9 | 4.2× | 37.9 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 62.6 | 57.3 | 79.4 | 6.6× | 60.0 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 16.3 | 15.3 | 19.5 | — | 13.5 | 4.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 47.7 | 34.8 | 75.2 | 2.9× | 38.5 | 14.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 62.9 | 59.1 | 64.9 | 3.8× | 54.9 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 7.8 | 6.2 | 10.5 | — | 5.2 | 4.5 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 20.4 | 14.2 | 23.4 | 2.6× | 16.6 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 40.5 | 31.8 | 45.6 | 5.2× | 33.6 | 14.8 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 7.4 | 5.8 | 9.3 | — | 5.3 | 4.6 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 35.2 | 29.3 | 40.5 | 4.8× | 27.6 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 32.8 | 28.7 | 38.4 | 4.5× | 30.6 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 38.6 | 28.5 | 48.7 | — | 33.6 | 6.5 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 44.1 | 30.6 | 47.2 | 1.1× | 35.0 | 6.4 |
| python script | 66 | 0 | 66 | -71% | all files identical | 63.8 | 47.6 | 71.0 | 1.7× | 56.1 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 91.0 | 70.3 | 93.4 | 2.4× | 79.4 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 39.5 | 28.3 | 42.4 | 1.0× | 36.1 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 51.6 | 34.8 | 57.9 | 1.3× | 39.3 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 32.6 | 27.6 | 37.7 | — | 20.1 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 14.8 | 12.0 | 17.3 | 0.5× | 12.5 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 31.0 | 24.0 | 39.6 | — | 33.4 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 16.4 | 15.4 | 21.9 | 0.5× | 15.1 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 27.1 | 20.6 | 29.0 | — | 27.4 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 15.4 | 12.4 | 17.2 | 0.6× | 12.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 43.9 | 39.6 | 47.2 | — | 34.9 | 12.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 28.4 | 26.0 | 32.7 | — | 24.1 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 37.2 | 31.8 | 40.4 | — | 35.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 34.4 | 28.2 | 36.8 | — | 32.7 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 45.0 | 34.4 | 47.8 | — | 33.6 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 30.0 | 26.5 | 34.2 | — | 26.2 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 36.1 | 27.2 | 50.5 | — | 32.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 36.4 | 31.4 | 38.9 | — | 33.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 5.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 69.2 | 58.7 | 73.4 | — | 122 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 64.1 | 57.2 | 67.8 | — | 116 | 6.5 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 58.4 | 47.6 | 66.9 | 0.9× | 108 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 64.2 | 53.8 | 78.9 | 1.0× | 122 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 705 | 666 | 746 | — | 711 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 733 | 679 | 778 | 11.4× | 740 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 19.6 | 16.1 | 26.3 | — | 17.7 | 8.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 18.4 | 14.8 | 21.0 | — | 15.5 | 8.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 4.9 | 4.5 | 5.7 | — | 3.1 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 11.2 | 10.2 | 15.3 | — | 9.4 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.2 | 6.9 | 10.4 | — | 7.0 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 22.3 | 17.1 | 26.0 | — | 19.6 | 8.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 23.1 | 17.9 | 24.5 | 1.0× | 19.7 | 8.4 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 11.7 | 8.4 | 14.8 | 0.5× | 7.9 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 43.3 | 37.9 | 49.6 | 1.9× | 39.6 | 14.8 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.9 | 6.0 | 11.6 | — | 5.4 | 3.7 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.3 | 8.5 | 12.0 | 1.2× | 6.7 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 39.8 | 31.4 | 42.2 | 5.1× | 32.9 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 80.5 | 59.0 | 84.4 | 10.2× | 63.3 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 11.2 | 8.8 | 14.7 | — | 8.1 | 6.1 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 44.7 | 35.4 | 53.4 | 4.0× | 40.1 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 63.6 | 54.3 | 74.6 | 5.7× | 62.4 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 20.6 | 18.6 | 21.6 | — | 18.4 | 8.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 57.5 | 54.1 | 69.5 | 2.8× | 57.1 | 16.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 68.7 | 60.2 | 85.9 | 3.3× | 70.4 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 6.9 | 5.7 | 10.1 | — | 5.4 | 4.5 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 17.4 | 14.9 | 18.0 | 2.5× | 13.7 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 30.8 | 26.7 | 34.0 | 4.5× | 27.7 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 14.6 | 10.4 | 19.5 | — | 12.8 | 6.9 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 43.4 | 37.0 | 46.7 | 3.0× | 37.4 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 37.8 | 29.4 | 44.8 | 2.6× | 33.3 | 16.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 306 | 247 | 309 | — | 390 | 12.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 305 | 284 | 330 | 1.0× | 421 | 12.8 |
| python script | 66 | 0 | 66 | -72% | all files identical | 220 | 201 | 235 | 0.7× | 216 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 455 | 421 | 500 | 1.5× | 381 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -91% | all files identical | 304 | 269 | 321 | 1.0× | 293 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -91% | all files identical | 262 | 228 | 268 | 0.9× | 301 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 54.2 | 38.8 | 56.5 | — | 50.9 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 34.0 | 29.4 | 44.3 | 0.6× | 45.6 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 59.9 | 56.2 | 71.4 | — | 90.5 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 40.6 | 35.8 | 43.4 | 0.7× | 48.1 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.9 | 18.7 | 75.8 | — | 31.5 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 15.9 | 12.3 | 37.1 | 0.4× | 14.5 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 41.8 | 38.1 | 53.5 | — | 37.0 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 36.3 | 27.9 | 38.9 | — | 28.7 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 40.1 | 32.8 | 62.0 | — | 45.4 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 41.7 | 35.5 | 50.1 | — | 44.3 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 39.5 | 33.2 | 49.9 | — | 34.5 | 12.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 31.3 | 24.8 | 31.6 | — | 25.9 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 41.9 | 31.1 | 46.0 | — | 40.6 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 35.1 | 27.6 | 38.4 | — | 37.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49206?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.7 | 6.5 | 8.6 | — | 5.4 | 3.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 65 | 82 | — | PID found | 25.4 | 17.7 | 31.1 | — | 20.6 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 44.7 | 11.8 | 95.6 | — | 10.3 | 3.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 48.6 | 28.6 | 66.0 | 1.1× | 41.8 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 52 | 61 | — | 200 OK | 9.8 | 6.6 | 12.7 | — | 6.8 | 3.5 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,015 | 20,006 | 20,018 | — | 71.9 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 96.0 | 59.6 | 122 | — | 79.6 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 905 | 869 | 935 | — | 9.2 | 3.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,251 | 1,102 | 1,319 | — | 59.1 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 984 | 859 | 1,030 | — | 111 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,006 | 926 | 1,072 | — | 109 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 975 | 871 | 995 | — | 104 | 25.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 156 | 198 | — | 4/4 PNGs | 2,201 | 2,026 | 2,623 | — | 2,299 | 194.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,798 | 3,564 | 3,920 | — | 4,281 | 186.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,125 | 1,045 | 1,199 | — | 1,682 | 190.3 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,796 | 1,422 | 2,274 | — | 2,009 | 182.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
