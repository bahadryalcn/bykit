# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.26; commit: 27f2f89; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.7 | 2.7 |
| rg --version | 2.2 | 2.2 |
| git --version | 2.3 | 2.3 |
| python -c pass | 12.3 | 12.1 |
| node -e 0 | 27.1 | 24.1 |
| bash -c : | 2.7 | 2.7 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 29.7 | 29.2 | 30.6 | — | 20.0 | 8.8 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 28.9 | 28.5 | 30.1 | 1.0× | 19.4 | 8.7 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 98.9 | 97.1 | 99.3 | — | 90.4 | 9.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 250 | 242 | 251 | — | 243 | 45.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 4.3 | 4.3 | 4.6 | — | 3.0 | 9.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 36.0 | 35.5 | 36.2 | — | 34.7 | 11.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 19.7 | 19.6 | 19.8 | 4.5× | 18.6 | 10.4 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.4 | 4.4 | 4.4 | — | 3.0 | 9.1 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 32.0 | 28.3 | 32.0 | — | 28.1 | 11.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 45.2 | 44.5 | 45.5 | 10.2× | 43.9 | 13.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 19.0 | 19.0 | 19.9 | 4.3× | 18.3 | 10.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.4 | 4.3 | 4.4 | — | 4.9 | 10.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.3 | 4.2 | 4.4 | — | 3.6 | 9.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.3 | 6.2 | 6.4 | 1.5× | 6.0 | 5.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 3.8 | 3.7 | 3.9 | 0.9× | 4.5 | 5.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 3.7 | 3.7 | 7.5 | — | 3.0 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 3.4 | 3.3 | 3.4 | 0.8× | 2.8 | 2.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 10.2 | 10.1 | 10.7 | — | 9.5 | 11.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.3 | 10.0 | 10.6 | — | 9.6 | 11.1 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.5 | 3.4 | 3.7 | — | 2.9 | 7.5 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.6 | 2.5 | 2.7 | — | 2.0 | 2.6 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 4.0 | 4.0 | 4.0 | — | 3.3 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 4/4 runs | 10.3 | 10.1 | 10.4 | — | 9.6 | 10.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 3/3 runs | 10.3 | 10.0 | 10.4 | 1.0× | 9.6 | 11.0 |
| sed -n method | 19 | 398 | 417 | -11% | 4/4 runs | 2.5 | 2.4 | 2.5 | 0.2× | 1.8 | 2.5 |
| python script | 60 | 398 | 458 | -3% | 4/4 runs | 18.8 | 18.4 | 18.9 | 1.8× | 18.0 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 3.0 | 4.7 | — | 2.5 | 7.8 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.4 | 3.3 | 3.6 | 1.1× | 2.8 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 20.2 | 19.8 | 20.3 | 6.8× | 19.3 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 29.8 | 28.8 | 30.9 | 10.0× | 29.8 | 44.9 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.0 | 2.9 | 3.0 | — | 2.3 | 7.9 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 19.9 | 19.6 | 20.1 | 6.7× | 19.2 | 10.6 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 29.2 | 29.1 | 29.2 | 9.8× | 29.2 | 47.2 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.7 | 5.6 | 5.7 | — | 5.1 | 8.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 23.6 | 23.2 | 24.7 | 4.1× | 21.5 | 10.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 27.9 | 26.6 | 28.4 | 4.9× | 26.2 | 43.1 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 4/4 runs | 2.8 | 2.7 | 2.9 | — | 2.2 | 8.7 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 4/4 runs | 2.5 | 2.4 | 2.6 | 0.9× | 1.9 | 4.4 |
| python script | 55 | 124 | 179 | +41% | 4/4 runs | 16.5 | 16.4 | 17.3 | 5.8× | 16.1 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 2.9 | 2.7 | 3.0 | — | 2.2 | 9.0 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 5.0 | 4.9 | 5.0 | 1.7× | 3.7 | 4.5 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 16.4 | 16.4 | 16.8 | 5.7× | 15.9 | 11.9 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 14.5 | 14.1 | 14.5 | — | 11.1 | 10.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 14.7 | 14.4 | 15.0 | 1.0× | 11.0 | 10.0 |
| python script | 66 | 0 | 66 | -71% | all files identical | 37.3 | 36.8 | 37.5 | 2.6× | 29.7 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 60.7 | 58.4 | 61.8 | 4.2× | 39.2 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 18.0 | 17.7 | 18.3 | 1.2× | 9.5 | 3.4 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 20.9 | 20.5 | 21.9 | 1.4× | 13.6 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 5.0 | 5.0 | 5.2 | — | 3.9 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 2.9 | 2.9 | 3.1 | 0.6× | 2.4 | 5.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.2 | 5.1 | 5.2 | — | 6.0 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.2 | 3.2 | 3.3 | 0.6× | 2.7 | 5.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.2 | 5.1 | 5.2 | — | 5.1 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.7 | 2.5 | 2.7 | 0.5× | 2.0 | 5.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 17.3 | 17.2 | 17.4 | — | 15.8 | 9.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.6 | 12.5 | 12.7 | — | 11.8 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 14.0 | 14.0 | 14.2 | — | 15.7 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 13.9 | 13.6 | 14.1 | — | 14.3 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 16.2 | 16.1 | 16.3 | — | 15.4 | 9.7 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 12.2 | 12.0 | 12.6 | — | 11.6 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.7 | 13.6 | 14.7 | — | 15.6 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 13.8 | 13.2 | 14.4 | — | 14.2 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 19.8 | 19.6 | 19.8 | — | 39.9 | 11.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 14.1 | 14.0 | 14.3 | — | 34.1 | 10.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 16.6 | 15.6 | 17.3 | 1.2× | 41.3 | 5.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 37.9 | 36.7 | 38.1 | 2.7× | 56.6 | 36.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 53.1 | 50.8 | 53.9 | — | 50.9 | 2.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 49.4 | 49.3 | 49.5 | 3.5× | 48.5 | 2.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.6 | 12.5 | 12.9 | — | 11.9 | 11.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.8 | 12.5 | 13.0 | — | 12.1 | 11.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 3.3 | 3.3 | 3.5 | — | 2.7 | 7.5 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.5 | 3.4 | 3.5 | — | 2.8 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 4.0 | 4.0 | 6.5 | — | 3.3 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 4/4 runs | 13.4 | 12.6 | 15.3 | — | 13.1 | 11.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 3/3 runs | 12.7 | 12.4 | 13.4 | 0.9× | 12.1 | 11.0 |
| sed -n method | 19 | 424 | 443 | -16% | 4/4 runs | 3.0 | 2.9 | 3.2 | 0.2× | 2.3 | 2.5 |
| python script | 60 | 424 | 484 | -8% | 4/4 runs | 20.2 | 19.9 | 20.9 | 1.5× | 19.4 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.9 | 2.9 | — | 2.3 | 8.1 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.4 | 3.4 | 3.5 | 1.2× | 2.8 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 20.1 | 19.9 | 20.4 | 6.9× | 19.3 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 29.3 | 29.2 | 29.9 | 10.0× | 29.3 | 44.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 5.9 | 5.8 | 6.0 | — | 5.3 | 9.3 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 22.0 | 21.9 | 22.4 | 3.7× | 21.4 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 32.1 | 31.0 | 33.9 | 5.4× | 32.8 | 48.5 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.1 | 13.5 | 14.1 | — | 14.5 | 13.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 37.6 | 37.1 | 37.9 | 2.7× | 35.4 | 12.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 44.2 | 43.5 | 46.3 | 3.1× | 42.7 | 47.4 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 4/4 runs | 2.9 | 2.8 | 3.0 | — | 2.3 | 8.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 4/4 runs | 2.6 | 2.6 | 2.7 | 0.9× | 2.0 | 4.5 |
| python script | 55 | 140 | 195 | +36% | 4/4 runs | 16.6 | 16.5 | 17.1 | 5.7× | 16.1 | 11.9 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 8.9 | 8.2 | 9.0 | — | 8.1 | 10.5 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 18.1 | 17.8 | 18.9 | 2.0× | 16.9 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 23.6 | 22.7 | 23.9 | 2.6× | 22.7 | 13.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 115 | 108 | 128 | — | 101 | 13.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 118 | 115 | 121 | 1.0× | 100 | 13.1 |
| python script | 66 | 0 | 66 | -72% | all files identical | 265 | 257 | 266 | 2.3× | 132 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 606 | 603 | 610 | 5.3× | 209 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 251 | 250 | 257 | 2.2× | 66.8 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 252 | 248 | 259 | 2.2× | 99.1 | 5.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 8.4 | 7.9 | 8.5 | — | 10.8 | 7.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.0 | 6.0 | 6.4 | 0.7× | 9.2 | 6.0 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 12.0 | 11.5 | 12.9 | — | 20.3 | 7.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 8.9 | 8.8 | 9.1 | 0.7× | 11.9 | 6.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.2 | 5.1 | 5.2 | — | 6.7 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.3 | 3.3 | 3.4 | 0.6× | 3.1 | 6.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 23.2 | 23.2 | 23.4 | — | 21.8 | 10.1 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.9 | 15.7 | 16.6 | — | 15.2 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.4 | 17.4 | 17.9 | — | 19.4 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 17.4 | 17.2 | 17.8 | — | 18.1 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 23.5 | 23.3 | 23.6 | — | 22.0 | 10.1 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 16.1 | 16.0 | 16.3 | — | 15.2 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.7 | 17.3 | 17.9 | — | 19.4 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 17.4 | 17.3 | 17.6 | — | 18.1 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49317?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.9 | 4.7 | 4.9 | — | 4.2 | 7.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 8.5 | 8.0 | 12.3 | — | 7.5 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 20.0 | 19.8 | 23.4 | — | 9.1 | 7.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 17.4 | 16.3 | 18.0 | 0.9× | 10.7 | 3.5 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 757 | 757 | 759 | — | 5.5 | 7.4 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,026 | 1,025 | 1,026 | — | 24.3 | 12.7 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 766 | 766 | 767 | — | 65.1 | 12.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 863 | 863 | 865 | — | 61.7 | 23.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 766 | 765 | 766 | — | 63.6 | 23.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 736 | 640 | 787 | — | 1,089 | 224.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,687 | 1,684 | 1,704 | — | 2,822 | 217.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 463 | 459 | 469 | — | 883 | 224.3 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 882 | 871 | 897 | — | 1,347 | 214.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
