# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 7.6 | 6.4 |
| rg --version | 8.0 | 5.4 |
| git --version | 13.8 | 8.5 |
| python -c pass | 33.1 | 25.5 |
| node -e 0 | 66.0 | 51.6 |
| bash -c : | 8.2 | 5.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 115 | 81.7 | 155 | — | 66.5 | 4.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 118 | 67.8 | 129 | 1.0× | 61.7 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 227 | 201 | 351 | — | 222 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 551 | 414 | 649 | — | 463 | 42.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 11.4 | 9.1 | 15.3 | — | 6.9 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 59.7 | 46.7 | 68.2 | — | 52.2 | 15.4 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 46.9 | 27.6 | 52.1 | 4.1× | 35.8 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 14.9 | 11.0 | 15.5 | — | 8.3 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 70.7 | 48.5 | 73.6 | — | 58.2 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 77.5 | 60.6 | 109 | 5.2× | 77.8 | 18.1 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 45.7 | 36.6 | 62.7 | 3.1× | 42.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.4s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 27.2 | 20.9 | 47.2 | — | 15.7 | 6.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 30.4 | 17.5 | 51.9 | — | 13.0 | 6.0 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 27.4 | 16.2 | 34.0 | 0.9× | 18.2 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 30.6 | 13.0 | 39.9 | 1.0× | 19.2 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 19.0 | 13.8 | 25.6 | — | 17.1 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 18.4 | 13.9 | 23.3 | 0.6× | 14.8 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 11.1 | 8.7 | 11.7 | — | 7.5 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.1 | 10.0 | 14.6 | — | 7.7 | 5.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 7.8 | 4.5 | 8.9 | — | 3.3 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 11.0 | 8.9 | 12.6 | — | 6.4 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 10.5 | 9.1 | 11.9 | — | 6.4 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 8.7 | 7.8 | 9.3 | — | 6.2 | 5.6 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 11.9 | 8.0 | 14.4 | 1.4× | 8.0 | 5.6 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 7.6 | 5.6 | 9.0 | 0.9× | 4.5 | 1.5 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 32.8 | 29.9 | 42.7 | 3.8× | 29.8 | 14.2 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.7 | 5.8 | 10.5 | — | 5.1 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.6 | 5.7 | 10.4 | 1.1× | 5.6 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 34.3 | 30.6 | 42.5 | 5.1× | 31.5 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 55.7 | 50.0 | 77.5 | 8.3× | 59.5 | 43.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.3 | 6.3 | 10.9 | — | 5.9 | 4.1 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 41.2 | 27.6 | 56.2 | 4.9× | 36.1 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 64.3 | 60.6 | 70.1 | 7.7× | 60.4 | 43.2 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.8 | 12.4 | 21.8 | — | 11.3 | 4.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 47.6 | 37.4 | 55.1 | 3.2× | 39.3 | 14.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 62.3 | 45.8 | 65.9 | 4.2× | 51.7 | 41.0 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 8.5 | 6.8 | 16.0 | — | 6.2 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 18.9 | 16.0 | 27.7 | 2.2× | 15.9 | 8.4 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 38.8 | 32.4 | 41.5 | 4.5× | 32.9 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 9.1 | 8.5 | 13.5 | — | 7.1 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 45.9 | 35.1 | 65.9 | 5.1× | 36.1 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 35.1 | 31.0 | 40.9 | 3.9× | 30.9 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 47.1 | 31.3 | 48.5 | — | 32.8 | 6.2 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 40.0 | 34.7 | 60.0 | 0.8× | 30.0 | 6.1 |
| python script | 66 | 0 | 66 | +230% | all files identical | 58.4 | 45.3 | 74.2 | 1.2× | 55.1 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 94.5 | 71.7 | 108 | 2.0× | 82.3 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 53.0 | 39.6 | 57.0 | 1.1× | 38.7 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 52.6 | 41.8 | 66.4 | 1.1× | 39.1 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 37.8 | 23.2 | 43.0 | — | 21.0 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 24.0 | 18.8 | 26.3 | 0.6× | 14.2 | 7.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 33.6 | 27.9 | 36.2 | — | 35.0 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 20.5 | 16.5 | 24.4 | 0.6× | 15.0 | 8.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.8 | 18.5 | 25.3 | — | 24.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.5 | 10.4 | 16.5 | 0.6× | 11.7 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 49.7 | 33.6 | 55.6 | — | 35.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 38.9 | 27.6 | 41.5 | — | 29.2 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 42.8 | 36.7 | 50.3 | — | 38.0 | 12.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 36.5 | 31.9 | 39.6 | — | 32.4 | 12.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 46.9 | 39.7 | 48.0 | — | 37.6 | 12.6 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 32.0 | 24.7 | 35.3 | — | 26.7 | 13.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 37.9 | 29.3 | 40.2 | — | 34.2 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 38.8 | 35.7 | 41.2 | — | 33.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 6.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 63.1 | 52.5 | 68.9 | — | 106 | 8.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 69.9 | 56.9 | 78.5 | — | 135 | 6.8 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 63.7 | 58.1 | 68.7 | 0.9× | 123 | 4.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 82.6 | 61.2 | 83.9 | 1.2× | 146 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 839 | 741 | 840 | — | 803 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 830 | 692 | 882 | 11.9× | 822 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.1 | 8.4 | 12.1 | — | 7.7 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.6 | 8.3 | 16.9 | — | 8.6 | 6.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 5.5 | 4.7 | 14.8 | — | 2.8 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 13.6 | 10.7 | 15.6 | — | 10.1 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.1 | 7.3 | 10.8 | — | 5.7 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 13.5 | 8.8 | 17.7 | — | 10.2 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 13.1 | 8.6 | 15.3 | 1.0× | 8.0 | 6.0 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 12.1 | 8.0 | 16.7 | 0.9× | 7.8 | 1.5 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 40.9 | 36.7 | 56.2 | 3.0× | 38.9 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.8 | 5.7 | 11.5 | — | 6.9 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.5 | 6.2 | 12.3 | 1.1× | 6.5 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 41.4 | 32.8 | 50.5 | 4.7× | 37.9 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.0 | 52.3 | 60.0 | 6.7× | 59.0 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 15.8 | 11.0 | 19.3 | — | 11.6 | 6.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 44.7 | 37.8 | 49.2 | 2.8× | 38.4 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 75.2 | 66.2 | 82.3 | 4.8× | 70.5 | 44.3 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 26.5 | 19.1 | 33.4 | — | 21.8 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 54.3 | 44.0 | 57.2 | 2.1× | 49.2 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 65.9 | 60.3 | 68.5 | 2.5× | 67.4 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 9.4 | 6.6 | 12.1 | — | 6.8 | 4.7 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 21.4 | 18.6 | 22.5 | 2.3× | 16.8 | 8.4 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 38.2 | 28.0 | 40.2 | 4.1× | 33.0 | 14.6 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 15.4 | 12.1 | 20.0 | — | 13.2 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 55.8 | 50.6 | 63.7 | 3.6× | 49.5 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 42.1 | 35.1 | 43.3 | 2.7× | 37.2 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 347 | 275 | 371 | — | 451 | 8.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 329 | 245 | 373 | 1.0× | 428 | 8.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 253 | 226 | 327 | 0.7× | 285 | 15.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 523 | 475 | 810 | 1.5× | 477 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 314 | 291 | 351 | 0.9× | 321 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 310 | 262 | 378 | 0.9× | 388 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 37.2 | 27.5 | 45.8 | — | 38.2 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 25.0 | 21.5 | 27.5 | 0.7× | 32.6 | 8.6 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 45.6 | 33.6 | 54.3 | — | 63.7 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 30.7 | 25.1 | 34.1 | 0.7× | 36.6 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.9 | 16.9 | 28.6 | — | 25.3 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.4 | 9.1 | 15.0 | 0.6× | 11.1 | 8.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 42.8 | 31.3 | 43.6 | — | 32.1 | 12.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 24.8 | 22.9 | 26.6 | — | 21.8 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 32.8 | 31.2 | 34.7 | — | 38.3 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 32.0 | 26.8 | 38.4 | — | 38.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 41.6 | 37.9 | 49.0 | — | 35.9 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 24.5 | 23.8 | 26.6 | — | 23.2 | 12.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 39.9 | 28.6 | 46.6 | — | 41.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 31.7 | 28.2 | 36.6 | — | 36.2 | 12.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49206?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.7 | 7.2 | 8.5 | — | 5.7 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 22.2 | 20.9 | 22.8 | — | 18.2 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.3 | 9.5 | 82.3 | — | 8.1 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 32.7 | 30.1 | 33.8 | 1.8× | 30.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 53 | 62 | — | 200 OK | 9.5 | 7.4 | 12.3 | — | 7.4 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,013 | 20,003 | 20,021 | — | 88.7 | 22.4 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 110 | 55.0 | 120 | — | 84.2 | 45.6 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 933 | 810 | 1,007 | — | 7.7 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,258 | 1,195 | 1,336 | — | 55.2 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,000 | 814 | 1,006 | — | 90.7 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 977 | 923 | 1,056 | — | 92.0 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 945 | 816 | 986 | — | 95.7 | 25.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 157 | 199 | — | 4/4 PNGs | 3,029 | 2,594 | 3,158 | — | 3,033 | 192.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 5,125 | 4,397 | 5,253 | — | 5,997 | 185.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,519 | 1,102 | 1,569 | — | 2,016 | 190.4 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 2,027 | 1,718 | 2,049 | — | 2,364 | 181.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
