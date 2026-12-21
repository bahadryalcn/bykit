# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.5 | 2.5 |
| rg --version | 2.2 | 2.1 |
| git --version | 2.2 | 2.1 |
| python -c pass | 11.8 | 11.8 |
| node -e 0 | 26.9 | 25.0 |
| bash -c : | 2.5 | 2.4 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 28.5 | 28.2 | 28.9 | — | 19.2 | 8.7 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 28.0 | 26.3 | 32.5 | 1.0× | 18.3 | 8.8 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 95.2 | 94.8 | 95.5 | — | 87.1 | 9.3 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 248 | 243 | 249 | — | 244 | 45.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 4.1 | 3.8 | 4.2 | — | 2.8 | 9.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.9 | 32.7 | 33.4 | — | 32.2 | 11.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 18.8 | 18.3 | 21.6 | 4.6× | 17.9 | 10.4 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.3 | 4.2 | 4.3 | — | 3.1 | 9.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 27.1 | 27.0 | 29.3 | — | 26.8 | 11.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 42.6 | 41.7 | 44.6 | 9.9× | 42.1 | 13.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 19.2 | 18.1 | 19.4 | 4.5× | 18.0 | 10.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.9 | 3.9 | 3.9 | — | 3.8 | 9.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.7 | 3.7 | 4.0 | — | 3.3 | 9.4 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.0 | 5.9 | 6.9 | 1.6× | 5.6 | 5.4 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 3.5 | 3.4 | 3.6 | 0.9× | 4.1 | 5.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 3.2 | 3.2 | 3.2 | — | 2.7 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 3.2 | 3.1 | 3.2 | 0.8× | 2.5 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 3.7 | 3.6 | 3.8 | — | 3.2 | 9.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.6 | 3.6 | 3.7 | — | 3.1 | 8.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.3 | 3.2 | 3.3 | — | 2.7 | 7.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.4 | 2.2 | 3.1 | — | 1.8 | 2.6 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 3.6 | 3.5 | 3.7 | — | 3.1 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 4/4 runs | 3.9 | 3.8 | 5.9 | — | 3.2 | 8.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 3/3 runs | 3.7 | 3.6 | 3.8 | 1.0× | 3.2 | 9.2 |
| bykit read -cs | 12 | 402 | 414 | +0% | 4/4 runs | 3.7 | 3.6 | 3.9 | 1.0× | 3.1 | 9.1 |
| sed -n method | 19 | 398 | 417 | +1% | 4/4 runs | 2.3 | 2.2 | 2.3 | 0.6× | 1.7 | 2.6 |
| python script | 60 | 398 | 458 | +11% | 4/4 runs | 18.6 | 17.6 | 18.8 | 4.8× | 17.7 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.8 | 3.0 | — | 2.2 | 7.9 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.3 | 3.3 | 3.5 | 1.1× | 2.7 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 19.7 | 19.6 | 19.9 | 6.8× | 19.0 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 29.9 | 29.7 | 32.4 | 10.3× | 30.7 | 44.9 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.1 | 3.1 | 5.8 | — | 2.5 | 7.5 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 19.6 | 19.4 | 20.1 | 6.2× | 19.0 | 10.7 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 30.2 | 29.7 | 32.7 | 9.6× | 31.2 | 47.1 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.7 | 5.2 | 5.8 | — | 4.7 | 8.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 23.1 | 22.6 | 23.3 | 4.0× | 21.3 | 10.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 28.3 | 27.3 | 28.9 | 4.9× | 27.1 | 42.8 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 4/4 runs | 2.8 | 2.7 | 3.0 | — | 2.2 | 9.0 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 4/4 runs | 2.5 | 2.4 | 2.5 | 0.9× | 1.9 | 4.5 |
| python script | 55 | 124 | 179 | +58% | 4/4 runs | 16.0 | 15.9 | 16.6 | 5.8× | 15.5 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 2.9 | 2.7 | 3.0 | — | 2.3 | 9.0 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 4.9 | 4.8 | 8.8 | 1.7× | 3.8 | 4.5 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 17.1 | 16.4 | 17.2 | 5.9× | 16.3 | 11.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 12.4 | 12.1 | 12.9 | — | 8.8 | 9.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 12.4 | 12.4 | 12.9 | 1.0× | 8.6 | 9.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 33.8 | 33.8 | 34.3 | 2.7× | 28.1 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 56.5 | 52.8 | 58.0 | 4.6× | 35.6 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 13.6 | 13.4 | 19.6 | 1.1× | 8.5 | 3.4 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 16.3 | 16.0 | 16.5 | 1.3× | 12.0 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.2 | 4.1 | 4.3 | — | 3.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 4.4 | 4.2 | 4.6 | 1.1× | 3.8 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 2.8 | 2.8 | 3.0 | 0.7× | 2.3 | 5.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 4.8 | 4.7 | 4.8 | — | 5.8 | 8.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.6 | 3.3 | 6.3 | 0.7× | 2.6 | 5.3 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.7 | 3.7 | 3.8 | — | 3.3 | 8.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.9 | 3.8 | 4.1 | 1.0× | 3.5 | 8.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.4 | 2.3 | 2.4 | 0.6× | 1.8 | 5.2 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 18.1 | 17.7 | 19.5 | — | 17.2 | 10.0 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.6 | 12.3 | 12.9 | — | 11.9 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 14.0 | 13.4 | 18.2 | — | 17.0 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 13.8 | 13.6 | 16.0 | — | 14.8 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 17.5 | 16.4 | 17.6 | — | 16.0 | 10.0 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 12.1 | 12.1 | 12.4 | — | 11.5 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.7 | 13.6 | 13.9 | — | 15.4 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 13.3 | 12.8 | 14.1 | — | 13.9 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 18.5 | 18.4 | 19.5 | — | 35.2 | 11.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.0 | 12.3 | 14.7 | — | 28.5 | 10.2 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 17.6 | 17.5 | 17.8 | 1.4× | 42.2 | 5.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 42.4 | 41.2 | 43.3 | 3.3× | 62.0 | 36.5 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 54.9 | 51.6 | 56.0 | — | 53.1 | 2.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 49.8 | 49.5 | 50.7 | 3.8× | 49.2 | 2.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 5.1 | 4.9 | 5.1 | — | 4.5 | 9.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.0 | 4.8 | 5.2 | — | 4.5 | 9.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 3.3 | 3.3 | 3.4 | — | 2.8 | 7.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.2 | 3.3 | — | 2.7 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 3.6 | 3.6 | 3.7 | — | 3.1 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 4/4 runs | 5.2 | 5.1 | 5.4 | — | 4.7 | 9.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 3/3 runs | 5.4 | 5.1 | 6.6 | 1.0× | 4.6 | 9.1 |
| bykit read -cs | 12 | 430 | 442 | +0% | 4/4 runs | 5.3 | 5.1 | 5.6 | 1.0× | 4.7 | 9.1 |
| sed -n method | 19 | 424 | 443 | +0% | 4/4 runs | 2.6 | 2.6 | 2.6 | 0.5× | 2.1 | 2.5 |
| python script | 60 | 424 | 484 | +10% | 4/4 runs | 19.8 | 19.7 | 19.9 | 3.8× | 19.1 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 3.0 | 3.0 | — | 2.4 | 7.8 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.4 | 3.4 | 3.6 | 1.1× | 2.8 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 19.8 | 19.6 | 20.6 | 6.6× | 19.4 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 33.0 | 31.6 | 33.8 | 11.0× | 32.8 | 45.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 5.9 | 5.6 | 6.3 | — | 5.3 | 8.9 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 22.9 | 22.3 | 23.2 | 3.9× | 22.0 | 11.7 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 36.2 | 33.9 | 37.9 | 6.1× | 36.5 | 48.2 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.2 | 11.8 | 12.3 | — | 11.7 | 11.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 40.3 | 37.1 | 41.7 | 3.3× | 34.8 | 12.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 45.6 | 42.6 | 46.2 | 3.7× | 43.9 | 47.4 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 4/4 runs | 2.9 | 2.8 | 3.1 | — | 2.4 | 8.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 4/4 runs | 2.6 | 2.4 | 2.6 | 0.9× | 2.0 | 4.4 |
| python script | 55 | 140 | 195 | +51% | 4/4 runs | 16.3 | 15.9 | 17.2 | 5.6× | 15.9 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 9.3 | 8.4 | 9.9 | — | 8.6 | 10.4 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 18.4 | 17.6 | 19.2 | 2.0× | 17.2 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 23.2 | 22.6 | 23.3 | 2.5× | 22.4 | 13.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 92.5 | 87.7 | 92.9 | — | 86.2 | 11.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 88.3 | 86.8 | 104 | 1.0× | 85.5 | 11.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 219 | 214 | 223 | 2.4× | 115 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 534 | 531 | 557 | 5.8× | 175 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 159 | 158 | 173 | 1.7× | 59.7 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 176 | 174 | 178 | 1.9× | 92.2 | 5.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 7.5 | 7.4 | 7.5 | — | 10.4 | 7.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 7.3 | 7.2 | 7.9 | 1.0× | 10.5 | 7.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.2 | 5.6 | 8.3 | 0.8× | 8.9 | 5.9 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 10.9 | 10.3 | 11.2 | — | 18.8 | 8.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 8.0 | 7.9 | 8.5 | 0.7× | 10.7 | 6.0 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.8 | 4.6 | 4.8 | — | 5.1 | 8.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.8 | 4.7 | 4.9 | 1.0× | 5.2 | 8.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.1 | 3.1 | 3.2 | 0.7× | 2.9 | 5.9 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 22.7 | 22.3 | 23.7 | — | 21.7 | 10.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.5 | 14.8 | 16.4 | — | 14.8 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.0 | 16.6 | 17.1 | — | 18.8 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 16.4 | 16.0 | 16.4 | — | 17.1 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 22.7 | 22.6 | 23.9 | — | 22.1 | 10.0 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 15.5 | 15.3 | 15.6 | — | 14.6 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.5 | 16.1 | 17.8 | — | 19.1 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 16.6 | 16.1 | 17.4 | — | 17.6 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 59673?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.7 | 4.5 | 4.8 | — | 4.1 | 7.4 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 8.8 | 7.6 | 12.9 | — | 7.5 | 3.8 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 21.1 | 20.7 | 23.4 | — | 10.0 | 7.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 18.2 | 17.2 | 22.3 | 0.9× | 11.1 | 3.6 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 757 | 757 | 757 | — | 5.2 | 7.5 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,028 | 1,028 | 1,029 | — | 26.6 | 12.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 773 | 772 | 773 | — | 71.5 | 12.7 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 865 | 865 | 866 | — | 63.6 | 23.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 767 | 766 | 767 | — | 64.6 | 23.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 737 | 732 | 740 | — | 1,057 | 222.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,713 | 1,704 | 1,743 | — | 2,871 | 216.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 454 | 438 | 463 | — | 847 | 220.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 866 | 863 | 893 | — | 1,341 | 211.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
