# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.22; commit: c77e3d8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.9 | 2.8 |
| rg --version | 2.4 | 2.3 |
| git --version | 2.5 | 2.4 |
| python -c pass | 12.5 | 12.5 |
| node -e 0 | 26.0 | 25.4 |
| bash -c : | 2.9 | 2.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 30.2 | 30.2 | 30.2 | — | 23.5 | 8.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 28.9 | 28.5 | 41.7 | 1.0× | 22.4 | 8.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 104 | 101 | 106 | — | 98.2 | 9.3 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 257 | 247 | 261 | — | 255 | 45.3 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 4.1 | 3.9 | 4.3 | — | 3.3 | 8.5 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 38.4 | 38.3 | 38.5 | — | 37.7 | 11.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 20.7 | 20.0 | 20.7 | 5.1× | 19.7 | 10.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.4 | 4.3 | 4.5 | — | 3.4 | 8.6 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 31.1 | 31.0 | 31.5 | — | 30.5 | 11.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 47.3 | 47.2 | 48.3 | 10.8× | 46.9 | 13.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 20.6 | 20.4 | 20.9 | 4.7× | 19.9 | 10.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.9 | 4.8 | 5.0 | — | 6.1 | 8.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.2 | 5.1 | 5.5 | — | 4.7 | 8.5 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.9 | 6.7 | 7.7 | 1.3× | 7.7 | 5.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 4.3 | 4.0 | 8.7 | 0.8× | 5.7 | 5.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 4.6 | 4.6 | 4.7 | — | 4.1 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 4.3 | 4.2 | 4.4 | 0.8× | 3.8 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 11.0 | 10.7 | 11.1 | — | 10.5 | 10.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.8 | 10.8 | 11.1 | — | 10.3 | 10.6 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.0 | 3.8 | 4.1 | — | 3.4 | 7.2 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.8 | 2.8 | 2.8 | — | 2.3 | 2.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 3.9 | 3.9 | 4.0 | — | 3.5 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 4/4 runs | 11.0 | 10.8 | 11.3 | — | 10.5 | 10.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 3/3 runs | 11.1 | 10.9 | 11.3 | 1.0× | 10.5 | 10.4 |
| sed -n method | 19 | 398 | 417 | -11% | 4/4 runs | 2.8 | 2.7 | 2.8 | 0.3× | 2.2 | 2.4 |
| python script | 60 | 398 | 458 | -3% | 4/4 runs | 19.9 | 19.6 | 20.1 | 1.8× | 19.3 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.4 | 3.2 | 3.5 | — | 2.8 | 7.7 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.7 | 3.7 | 3.9 | 1.1× | 3.2 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 21.5 | 21.3 | 22.0 | 6.3× | 21.1 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 31.0 | 30.7 | 32.9 | 9.2× | 31.6 | 45.2 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.3 | 3.2 | 3.4 | — | 2.7 | 7.5 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 21.7 | 21.2 | 21.7 | 6.5× | 21.0 | 10.7 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 31.4 | 30.3 | 31.8 | 9.4× | 31.6 | 47.3 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 6.4 | 6.2 | 6.6 | — | 6.3 | 8.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.9 | 25.1 | 28.4 | 4.0× | 24.7 | 10.6 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 30.1 | 30.0 | 30.6 | 4.7× | 29.7 | 43.3 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 4/4 runs | 3.2 | 3.2 | 6.4 | — | 2.7 | 8.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 4/4 runs | 2.8 | 2.8 | 3.3 | 0.9× | 2.4 | 4.4 |
| python script | 55 | 124 | 179 | +41% | 4/4 runs | 18.4 | 18.2 | 18.8 | 5.7× | 17.9 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 3.2 | 3.1 | 3.6 | — | 2.6 | 8.5 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 5.5 | 5.5 | 5.7 | 1.7× | 4.5 | 4.5 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 17.9 | 17.9 | 19.3 | 5.6× | 17.8 | 11.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 14.3 | 14.1 | 15.0 | — | 14.7 | 9.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 14.4 | 14.0 | 16.5 | 1.0× | 14.5 | 9.0 |
| python script | 66 | 0 | 66 | -71% | all files identical | 40.4 | 37.6 | 40.7 | 2.8× | 35.6 | 11.3 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 59.2 | 56.6 | 61.0 | 4.1× | 44.5 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 14.8 | 14.5 | 17.8 | 1.0× | 13.1 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 18.0 | 17.8 | 18.6 | 1.3× | 18.4 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.3 | 6.2 | 6.4 | — | 4.8 | 7.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.8 | 3.7 | 3.8 | 0.6× | 3.2 | 5.3 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 6.6 | 6.5 | 6.6 | — | 7.9 | 7.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.2 | 4.2 | 4.4 | 0.6× | 3.7 | 5.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.6 | 5.4 | 5.6 | — | 6.3 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.9 | 2.9 | 3.2 | 0.5× | 2.5 | 5.3 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 18.7 | 17.7 | 30.4 | — | 17.0 | 9.2 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.3 | 13.2 | 13.5 | — | 12.8 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 15.2 | 15.2 | 15.8 | — | 17.9 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 14.9 | 14.5 | 15.0 | — | 15.7 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 130 | 138 | — | 100% | 18.9 | 18.9 | 19.1 | — | 17.6 | 9.2 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 13.9 | 13.3 | 26.6 | — | 12.7 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 15.6 | 15.2 | 16.5 | — | 18.0 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 15.5 | 15.2 | 15.9 | — | 16.3 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 25.0 | 24.0 | 25.1 | — | 54.7 | 10.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 18.3 | 17.8 | 19.0 | — | 49.3 | 9.4 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 22.0 | 21.7 | 23.2 | 1.2× | 61.4 | 5.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 42.0 | 41.5 | 42.4 | 2.3× | 72.0 | 36.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 61.7 | 60.3 | 64.2 | — | 61.3 | 2.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 58.0 | 57.5 | 58.4 | 3.2× | 57.3 | 2.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 14.4 | 14.3 | 14.5 | — | 13.9 | 10.7 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.2 | 13.9 | 14.3 | — | 13.6 | 10.7 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 3.8 | 3.8 | 4.4 | — | 3.3 | 7.2 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.9 | 3.9 | 3.9 | — | 3.4 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 4.1 | 4.0 | 4.1 | — | 3.5 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 4/4 runs | 14.5 | 14.1 | 15.0 | — | 13.9 | 10.6 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 3/3 runs | 15.0 | 14.3 | 15.5 | 1.0× | 14.3 | 10.6 |
| sed -n method | 19 | 424 | 443 | -16% | 4/4 runs | 3.4 | 3.1 | 3.5 | 0.2× | 2.8 | 2.4 |
| python script | 60 | 424 | 484 | -8% | 4/4 runs | 21.6 | 21.5 | 22.3 | 1.5× | 21.1 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.4 | 3.3 | 3.4 | — | 2.8 | 7.5 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 4.0 | 4.0 | 4.1 | 1.2× | 3.5 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 22.5 | 21.8 | 23.8 | 6.7× | 21.6 | 10.5 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 32.1 | 30.7 | 33.3 | 9.5× | 32.1 | 45.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 7.1 | 7.1 | 7.3 | — | 6.5 | 8.8 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 25.1 | 24.5 | 25.5 | 3.5× | 24.3 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 34.6 | 34.0 | 38.1 | 4.9× | 36.1 | 48.6 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.9 | 14.8 | 20.2 | — | 16.6 | 13.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 39.0 | 38.6 | 39.0 | 2.6× | 37.8 | 12.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 45.5 | 44.4 | 46.5 | 3.0× | 45.3 | 47.7 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 4/4 runs | 3.3 | 3.1 | 3.3 | — | 2.7 | 8.5 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 4/4 runs | 2.9 | 2.8 | 3.1 | 0.9× | 2.4 | 4.4 |
| python script | 55 | 140 | 195 | +36% | 4/4 runs | 18.4 | 18.0 | 18.5 | 5.6× | 17.8 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 10.4 | 10.3 | 11.1 | — | 10.0 | 10.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 22.5 | 22.2 | 23.0 | 2.2× | 21.5 | 6.4 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 25.4 | 25.4 | 26.2 | 2.4× | 25.1 | 13.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 101 | 96.9 | 101 | — | 162 | 12.3 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 96.3 | 95.7 | 98.7 | 1.0× | 165 | 12.6 |
| python script | 66 | 0 | 66 | -72% | all files identical | 282 | 266 | 304 | 2.8× | 230 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 543 | 543 | 554 | 5.4× | 303 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 177 | 177 | 180 | 1.8× | 136 | 3.6 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 172 | 172 | 177 | 1.7× | 181 | 5.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 18.9 | 18.7 | 19.3 | — | 24.0 | 7.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 16.8 | 15.9 | 17.8 | 0.9× | 22.5 | 6.1 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 24.5 | 24.3 | 24.6 | — | 36.9 | 7.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 20.9 | 20.2 | 21.1 | 0.9× | 26.2 | 6.0 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.5 | 6.5 | 6.8 | — | 8.6 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.9 | 3.8 | 4.0 | 0.6× | 3.8 | 6.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 25.3 | 25.3 | 26.6 | — | 24.4 | 9.3 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.9 | 16.5 | 17.3 | — | 16.3 | 9.3 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 19.1 | 18.7 | 19.1 | — | 21.4 | 9.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 18.4 | 18.1 | 19.0 | — | 20.0 | 9.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 25.3 | 25.2 | 25.4 | — | 24.3 | 9.3 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 16.7 | 16.7 | 16.8 | — | 16.1 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 18.7 | 18.2 | 19.0 | — | 21.1 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 19.2 | 18.4 | 19.2 | — | 20.4 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 53533?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 5.3 | 5.2 | 5.5 | — | 4.7 | 7.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 11.3 | 11.0 | 16.5 | — | 10.5 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 22.0 | 21.5 | 22.5 | — | 11.1 | 7.1 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 19.6 | 19.3 | 22.4 | 0.9× | 14.9 | 3.6 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 757 | 757 | 757 | — | 5.4 | 7.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,030 | 1,029 | 1,030 | — | 28.5 | 12.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 778 | 777 | 778 | — | 76.7 | 12.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 867 | 867 | 868 | — | 65.9 | 23.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 769 | 768 | 770 | — | 67.0 | 23.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 745 | 732 | 810 | — | 1,160 | 225.9 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,827 | 1,813 | 1,833 | — | 3,096 | 217.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 541 | 540 | 559 | — | 930 | 223.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 952 | 947 | 956 | — | 1,478 | 213.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
