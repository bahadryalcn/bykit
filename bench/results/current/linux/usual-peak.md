# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 3.1 | 3.0 |
| rg --version | 2.5 | 2.4 |
| git --version | 2.7 | 2.6 |
| python -c pass | 14.9 | 14.5 |
| node -e 0 | 30.9 | 29.7 |
| bash -c : | 3.3 | 3.1 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 31.9 | 31.8 | 32.1 | — | 25.4 | 8.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 31.7 | 30.9 | 34.6 | 1.0× | 25.0 | 8.7 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 117 | 116 | 119 | — | 112 | 9.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 275 | 268 | 275 | — | 273 | 45.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 4.5 | 4.1 | 4.7 | — | 3.6 | 9.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 42.8 | 42.8 | 43.1 | — | 42.2 | 11.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 22.6 | 22.4 | 22.9 | 5.0× | 22.0 | 10.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.8 | 4.8 | 4.9 | — | 4.0 | 9.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 34.7 | 33.3 | 35.2 | — | 33.7 | 11.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 52.6 | 51.6 | 53.1 | 11.0× | 51.7 | 13.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 23.1 | 23.1 | 23.7 | 4.8× | 22.6 | 10.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.4 | 5.3 | 5.5 | — | 6.1 | 10.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.9 | 5.7 | 6.0 | — | 5.3 | 9.5 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.2 | 7.2 | 8.2 | 1.2× | 8.2 | 5.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 4.7 | 4.6 | 5.4 | 0.8× | 6.2 | 5.4 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 5.1 | 5.1 | 5.1 | — | 4.6 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 4.8 | 4.7 | 4.9 | 0.8× | 4.3 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 4.7 | 4.5 | 4.7 | — | 4.2 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.5 | 4.5 | 4.7 | — | 4.1 | 8.8 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.0 | 4.0 | 4.2 | — | 3.6 | 7.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 3.1 | 3.0 | 3.1 | — | 2.6 | 2.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 4.4 | 4.3 | 4.5 | — | 3.9 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 4/4 runs | 5.1 | 4.9 | 5.4 | — | 4.4 | 9.1 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 3/3 runs | 4.8 | 4.7 | 5.0 | 0.9× | 4.3 | 8.7 |
| sed -n method | 19 | 398 | 417 | -11% | 4/4 runs | 3.1 | 2.9 | 3.4 | 0.6× | 2.5 | 2.4 |
| python script | 60 | 398 | 458 | -3% | 4/4 runs | 22.9 | 22.8 | 22.9 | 4.5× | 22.2 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.8 | 3.7 | 4.0 | — | 3.2 | 7.9 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 4.3 | 4.2 | 4.5 | 1.1× | 3.7 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 24.9 | 24.6 | 25.0 | 6.5× | 24.2 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 35.4 | 35.1 | 36.7 | 9.3× | 35.5 | 45.2 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.8 | 3.8 | 4.0 | — | 3.3 | 7.8 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 25.4 | 25.3 | 25.6 | 6.7× | 24.8 | 10.6 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 36.9 | 34.9 | 37.1 | 9.7× | 36.7 | 47.3 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 6.5 | 6.3 | 6.6 | — | 6.6 | 8.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 28.1 | 28.0 | 28.2 | 4.3× | 27.0 | 10.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 34.9 | 31.4 | 35.8 | 5.4× | 33.6 | 43.3 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 4/4 runs | 3.9 | 3.7 | 4.0 | — | 3.3 | 8.7 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 4/4 runs | 3.5 | 3.3 | 3.7 | 0.9× | 2.9 | 4.4 |
| python script | 55 | 124 | 179 | +41% | 4/4 runs | 22.3 | 21.7 | 22.9 | 5.8× | 21.7 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 3.8 | 3.4 | 3.9 | — | 3.2 | 8.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 6.2 | 6.0 | 7.0 | 1.6× | 5.3 | 4.5 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 22.2 | 21.3 | 22.2 | 5.9× | 21.3 | 11.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 13.3 | 12.9 | 14.3 | — | 14.4 | 9.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 13.7 | 12.7 | 14.5 | 1.0× | 14.4 | 9.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 42.9 | 40.9 | 44.0 | 3.2× | 39.6 | 11.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 59.8 | 59.4 | 61.0 | 4.5× | 49.5 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 15.3 | 15.0 | 15.3 | 1.1× | 14.3 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 17.8 | 17.5 | 19.1 | 1.3× | 19.2 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.6 | 6.5 | 6.6 | — | 5.4 | 7.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.0 | 4.0 | 4.1 | 0.6× | 3.5 | 5.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.8 | 7.8 | 7.8 | — | 8.5 | 7.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.5 | 4.5 | 4.5 | 0.6× | 4.1 | 5.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.6 | 5.6 | 5.6 | — | 6.7 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.2 | 3.2 | 3.2 | 0.6× | 2.7 | 5.4 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 20.4 | 20.4 | 20.7 | — | 19.7 | 9.5 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 15.4 | 15.1 | 15.8 | — | 14.8 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 17.2 | 17.2 | 17.8 | — | 19.8 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 17.3 | 17.1 | 17.7 | — | 18.4 | 9.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 20.4 | 20.4 | 21.8 | — | 19.8 | 9.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 15.3 | 14.9 | 15.4 | — | 14.6 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 17.6 | 17.1 | 17.7 | — | 19.8 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 17.5 | 17.2 | 17.5 | — | 18.4 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.6s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 23.5 | 23.5 | 24.1 | — | 50.9 | 11.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 17.3 | 17.1 | 18.5 | — | 45.2 | 10.3 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 22.9 | 21.8 | 24.1 | 1.3× | 61.0 | 5.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 42.5 | 42.3 | 43.5 | 2.5× | 73.8 | 36.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 69.3 | 69.2 | 71.8 | — | 69.3 | 2.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 66.0 | 65.9 | 66.2 | 3.8× | 65.3 | 2.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 6.4 | 6.4 | 6.5 | — | 6.0 | 9.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.5 | 6.4 | 6.5 | — | 5.8 | 9.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 4.2 | 4.2 | 4.3 | — | 3.7 | 7.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 4.3 | 4.3 | 4.4 | — | 3.8 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 4.6 | 4.5 | 4.6 | — | 4.1 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 4/4 runs | 6.3 | 6.1 | 6.5 | — | 5.7 | 9.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 3/3 runs | 6.1 | 5.9 | 6.5 | 1.0× | 5.7 | 9.2 |
| sed -n method | 19 | 424 | 443 | -16% | 4/4 runs | 3.2 | 3.1 | 3.2 | 0.5× | 2.7 | 2.5 |
| python script | 60 | 424 | 484 | -8% | 4/4 runs | 23.0 | 23.0 | 23.8 | 3.6× | 22.7 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.7 | 3.6 | 3.7 | — | 3.1 | 7.8 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 4.1 | 4.0 | 4.4 | 1.1× | 3.6 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 24.2 | 24.1 | 24.8 | 6.6× | 23.8 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 34.0 | 33.5 | 34.4 | 9.3× | 34.0 | 45.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 7.5 | 7.3 | 7.5 | — | 6.8 | 9.0 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 27.8 | 27.3 | 28.5 | 3.7× | 27.2 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 39.2 | 38.4 | 39.7 | 5.3× | 39.6 | 48.8 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.8 | 13.3 | 14.0 | — | 14.2 | 11.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 43.7 | 42.5 | 43.8 | 3.2× | 42.2 | 11.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 46.8 | 46.0 | 47.4 | 3.4× | 46.7 | 47.9 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 4/4 runs | 3.4 | 3.3 | 3.7 | — | 3.0 | 8.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 4/4 runs | 3.1 | 2.9 | 3.2 | 0.9× | 2.6 | 4.5 |
| python script | 55 | 140 | 195 | +36% | 4/4 runs | 20.4 | 19.9 | 21.0 | 5.9× | 19.9 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 12.4 | 12.2 | 12.7 | — | 11.9 | 10.4 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 25.3 | 25.2 | 25.5 | 2.0× | 24.3 | 6.4 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 29.0 | 28.4 | 29.8 | 2.3× | 28.5 | 13.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 82.6 | 82.2 | 82.9 | — | 146 | 11.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 81.7 | 80.4 | 82.8 | 1.0× | 146 | 11.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 240 | 238 | 247 | 2.9× | 207 | 11.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 483 | 483 | 492 | 5.8× | 304 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 177 | 161 | 178 | 2.1× | 138 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 156 | 155 | 160 | 1.9× | 177 | 5.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 20.7 | 20.6 | 20.8 | — | 26.3 | 7.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 18.2 | 17.8 | 18.5 | 0.9× | 24.2 | 6.1 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 27.5 | 26.8 | 28.6 | — | 41.4 | 7.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 23.0 | 22.6 | 23.1 | 0.8× | 28.9 | 6.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.1 | 6.9 | 7.9 | — | 9.4 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 4.2 | 4.1 | 4.2 | 0.6× | 4.0 | 6.1 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 27.9 | 27.2 | 28.1 | — | 26.8 | 9.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 19.1 | 19.0 | 19.3 | — | 18.5 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 21.1 | 20.5 | 21.4 | — | 23.6 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 20.3 | 20.1 | 21.1 | — | 21.9 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 26.7 | 26.7 | 27.7 | — | 26.2 | 9.6 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 19.0 | 18.8 | 19.1 | — | 18.3 | 9.3 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 20.7 | 20.5 | 21.2 | — | 23.4 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 20.4 | 20.2 | 20.5 | — | 21.8 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 60647?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 6.0 | 5.9 | 6.0 | — | 5.5 | 7.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 12.8 | 12.7 | 15.8 | — | 12.2 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 23.0 | 22.9 | 23.2 | — | 12.2 | 7.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 19.9 | 19.1 | 21.8 | 0.9× | 16.3 | 3.5 |

#### Serve a fixture directory: start → first HTTP 200

3 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |
| python -m http.server | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |
| node inline server | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |

#### Wait until a server answers

3 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 757 | 757 | 757 | — | 5.7 | 7.5 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,031 | 1,031 | 1,031 | — | 29.9 | 12.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 780 | 779 | 781 | — | 79.2 | 12.7 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 871 | 869 | 871 | — | 68.5 | 23.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 772 | 771 | 773 | — | 70.5 | 23.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 714 | 669 | 780 | — | 1,200 | 232.5 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,867 | 1,818 | 1,878 | — | 3,133 | 224.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 518 | 502 | 522 | — | 937 | 229.7 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 961 | 959 | 967 | — | 1,485 | 219.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
