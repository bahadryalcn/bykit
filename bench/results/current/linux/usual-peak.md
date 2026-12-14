# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1018-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.9 | 1.8 |
| rg --version | 1.6 | 1.5 |
| git --version | 1.6 | 1.6 |
| python -c pass | 8.9 | 8.8 |
| node -e 0 | 18.4 | 17.7 |
| bash -c : | 1.8 | 1.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 18.5 | 18.4 | 18.7 | — | 14.9 | 8.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 18.4 | 17.8 | 18.6 | 1.0× | 14.6 | 8.5 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 71.3 | 70.9 | 71.5 | — | 68.4 | 9.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 174 | 172 | 176 | — | 176 | 45.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.5 | 2.4 | 2.6 | — | 2.0 | 8.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 25.3 | 25.2 | 25.4 | — | 25.0 | 12.0 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 13.7 | 13.5 | 13.9 | 5.4× | 13.3 | 10.5 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.8 | 2.7 | 3.0 | — | 2.3 | 8.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 21.1 | 20.9 | 21.1 | — | 20.6 | 11.9 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 33.3 | 33.3 | 33.6 | 11.9× | 32.9 | 14.0 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 13.8 | 13.7 | 14.1 | 4.9× | 13.5 | 10.5 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.1 | 3.0 | 3.3 | — | 3.6 | 9.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.0 | 3.0 | 3.1 | — | 2.7 | 9.1 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 4.9 | 3.8 | 4.9 | 1.6× | 3.9 | 5.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 2.6 | 2.5 | 2.6 | 0.8× | 3.4 | 5.4 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 2.5 | 2.5 | 2.6 | — | 2.2 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 2.5 | 2.4 | 2.5 | 0.8× | 2.1 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 7.5 | 7.5 | 7.5 | — | 7.2 | 10.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.5 | 7.5 | 7.8 | — | 7.2 | 10.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.5 | 2.4 | 2.6 | — | 2.2 | 7.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 1.9 | 1.9 | 1.9 | — | 1.6 | 2.6 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.7 | 2.7 | 2.8 | — | 2.4 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 4/4 runs | 7.5 | 7.5 | 7.6 | — | 7.2 | 10.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 3/3 runs | 7.5 | 7.5 | 7.9 | 1.0× | 7.3 | 10.8 |
| sed -n method | 19 | 398 | 417 | -11% | 4/4 runs | 1.7 | 1.7 | 1.7 | 0.2× | 1.4 | 2.4 |
| python script | 60 | 398 | 458 | -3% | 4/4 runs | 13.8 | 13.7 | 13.9 | 1.8× | 13.4 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 2.1 | 2.0 | 2.1 | — | 1.8 | 7.7 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 2.5 | 2.5 | 2.6 | 1.2× | 2.2 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 15.2 | 15.2 | 15.8 | 7.2× | 15.0 | 10.7 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 22.8 | 21.8 | 24.9 | 10.8× | 23.4 | 45.1 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 2.0 | 2.0 | 2.0 | — | 1.7 | 7.5 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 14.9 | 14.8 | 14.9 | 7.3× | 14.5 | 10.8 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 21.6 | 20.8 | 23.4 | 10.7× | 22.3 | 47.0 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 3.4 | 3.4 | 3.5 | — | 3.8 | 8.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 16.2 | 15.9 | 16.5 | 4.7× | 15.9 | 10.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 18.7 | 17.9 | 20.8 | 5.5× | 19.3 | 43.1 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 4/4 runs | 2.1 | 2.0 | 2.2 | — | 1.8 | 8.7 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 4/4 runs | 1.9 | 1.9 | 2.0 | 0.9× | 1.6 | 4.4 |
| python script | 55 | 124 | 179 | +41% | 4/4 runs | 12.7 | 12.6 | 12.9 | 6.0× | 12.4 | 11.9 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 2.1 | 2.1 | 2.1 | — | 1.7 | 8.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 3.7 | 3.7 | 3.7 | 1.8× | 3.0 | 4.6 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 12.6 | 12.5 | 12.9 | 6.1× | 12.3 | 11.9 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 7.7 | 7.6 | 7.8 | — | 7.9 | 9.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 8.6 | 7.8 | 8.6 | 1.1× | 7.6 | 9.6 |
| python script | 66 | 0 | 66 | -71% | all files identical | 21.7 | 21.5 | 21.9 | 2.8× | 21.4 | 11.5 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 32.3 | 31.8 | 32.8 | 4.2× | 27.0 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 5.9 | 5.8 | 6.1 | 0.8× | 6.5 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 8.2 | 8.1 | 9.3 | 1.1× | 9.3 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.3 | 4.3 | 4.3 | — | 3.0 | 7.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 2.2 | 2.1 | 2.2 | 0.5× | 1.8 | 5.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 4.4 | 4.3 | 4.4 | — | 4.7 | 7.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 2.4 | 2.4 | 2.4 | 0.6× | 2.1 | 5.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.4 | 3.3 | 3.4 | — | 4.1 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 1.9 | 1.8 | 1.9 | 0.6× | 1.6 | 5.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 137 | 145 | — | 100% | 12.5 | 12.5 | 12.6 | — | 11.7 | 9.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.3 | 9.0 | 9.4 | — | 8.9 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 10.2 | 10.0 | 10.5 | — | 11.8 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 10.1 | 10.0 | 10.1 | — | 10.6 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 12.4 | 12.4 | 12.5 | — | 11.7 | 9.3 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 9.0 | 8.8 | 9.1 | — | 8.6 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 10.1 | 10.1 | 10.2 | — | 11.7 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 10.0 | 9.9 | 10.3 | — | 10.6 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.1 | 15.3 | 16.5 | — | 28.9 | 11.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 11.9 | 11.8 | 12.1 | — | 24.1 | 10.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 12.6 | 11.7 | 13.1 | 1.1× | 29.7 | 5.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 28.8 | 28.7 | 29.0 | 2.4× | 44.5 | 36.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 39.3 | 39.2 | 40.0 | — | 38.9 | 2.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 37.8 | 37.3 | 38.5 | 3.2× | 37.4 | 2.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 9.8 | 9.7 | 9.9 | — | 9.4 | 11.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 9.8 | 9.6 | 10.0 | — | 9.4 | 11.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.5 | 2.5 | 2.7 | — | 2.2 | 7.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 2.9 | 2.9 | 3.0 | — | 2.5 | 2.8 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.9 | 2.9 | 3.0 | — | 2.6 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 4/4 runs | 9.6 | 9.6 | 9.7 | — | 9.3 | 11.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 3/3 runs | 9.5 | 9.5 | 9.6 | 1.0× | 9.2 | 10.9 |
| sed -n method | 19 | 424 | 443 | -16% | 4/4 runs | 2.0 | 2.0 | 2.0 | 0.2× | 1.7 | 2.4 |
| python script | 60 | 424 | 484 | -8% | 4/4 runs | 14.2 | 14.1 | 14.9 | 1.5× | 14.1 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 2.0 | 2.0 | 2.0 | — | 1.7 | 7.6 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 2.5 | 2.4 | 2.5 | 1.2× | 2.1 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 14.7 | 14.7 | 15.1 | 7.4× | 14.5 | 10.6 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 22.2 | 21.4 | 23.4 | 11.1× | 22.6 | 45.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 4.2 | 4.2 | 4.2 | — | 3.9 | 8.7 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 16.5 | 16.4 | 16.8 | 3.9× | 16.2 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 23.8 | 22.5 | 27.9 | 5.7× | 25.3 | 48.6 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 9.5 | 9.0 | 9.7 | — | 10.7 | 13.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 27.2 | 26.9 | 27.4 | 2.9× | 26.8 | 12.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 31.8 | 31.6 | 32.6 | 3.3× | 32.4 | 47.8 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 4/4 runs | 2.1 | 2.0 | 2.1 | — | 1.8 | 8.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 4/4 runs | 1.9 | 1.8 | 2.0 | 0.9× | 1.6 | 4.5 |
| python script | 55 | 140 | 195 | +36% | 4/4 runs | 12.4 | 12.3 | 12.7 | 6.0× | 12.1 | 11.9 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 5.5 | 5.4 | 5.6 | — | 5.2 | 10.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 12.6 | 12.6 | 12.8 | 2.3× | 12.0 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 15.8 | 15.7 | 16.0 | 2.9× | 15.5 | 13.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 46.2 | 45.7 | 46.9 | — | 76.8 | 13.1 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 45.8 | 45.6 | 46.7 | 1.0× | 76.2 | 12.9 |
| python script | 66 | 0 | 66 | -72% | all files identical | 87.4 | 86.9 | 87.6 | 1.9× | 86.7 | 11.7 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 237 | 236 | 244 | 5.1× | 134 | 12.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 44.8 | 43.1 | 44.9 | 1.0× | 44.8 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 44.3 | 44.1 | 44.4 | 1.0× | 65.7 | 5.4 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.1 | 9.0 | 9.9 | — | 11.2 | 7.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.8 | 7.7 | 8.3 | 0.9× | 10.2 | 6.0 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 10.9 | 10.7 | 11.3 | — | 16.5 | 8.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 9.1 | 9.0 | 9.1 | 0.8× | 11.1 | 6.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.4 | 4.4 | 4.5 | — | 5.3 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.5 | 2.5 | 2.6 | 0.6× | 2.4 | 6.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 16.9 | 16.8 | 16.9 | — | 16.1 | 9.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.2 | 11.2 | 11.4 | — | 10.9 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.4 | 12.3 | 12.6 | — | 14.3 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 12.4 | 12.4 | 12.5 | — | 13.6 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 147 | 155 | — | 100% | 17.0 | 16.9 | 17.1 | — | 16.2 | 9.7 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 11.3 | 11.2 | 11.4 | — | 10.9 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.5 | 12.2 | 13.0 | — | 14.5 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 12.3 | 12.3 | 13.0 | — | 13.6 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 53749?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.5 | 3.4 | 3.6 | — | 3.2 | 7.4 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 6.2 | 5.6 | 13.9 | — | 5.5 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 17.2 | 17.2 | 17.3 | — | 6.7 | 7.4 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 13.6 | 13.4 | 18.2 | 0.8× | 7.8 | 3.5 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 756 | 756 | — | 4.2 | 7.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,022 | 1,022 | 1,022 | — | 21.0 | 12.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 752 | 746 | 756 | — | 49.5 | 12.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 851 | 851 | 851 | — | 49.1 | 23.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 752 | 751 | 753 | — | 49.8 | 23.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 519 | 474 | 591 | — | 743 | 226.2 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,284 | 1,232 | 1,304 | — | 1,913 | 217.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 323 | 320 | 334 | — | 570 | 222.8 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 663 | 660 | 667 | — | 1,004 | 214.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
