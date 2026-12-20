# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.4 | 2.3 |
| rg --version | 1.9 | 1.9 |
| git --version | 2.1 | 2.0 |
| python -c pass | 9.1 | 8.6 |
| node -e 0 | 20.1 | 19.2 |
| bash -c : | 2.6 | 2.4 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 26.0 | 25.3 | 27.5 | — | 19.7 | 8.7 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 24.5 | 24.0 | 26.7 | 0.9× | 18.6 | 8.8 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 78.8 | 74.1 | 80.0 | — | 71.9 | 9.3 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 204 | 197 | 204 | — | 198 | 45.1 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.7 | 3.7 | 7.3 | — | 2.6 | 8.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 23.9 | 23.1 | 24.1 | — | 23.1 | 11.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 13.6 | 13.5 | 13.8 | 3.6× | 13.0 | 10.5 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.1 | 4.0 | 4.2 | — | 3.1 | 9.4 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.7 | 20.3 | 33.9 | — | 23.6 | 11.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 34.3 | 32.6 | 50.2 | 8.4× | 36.9 | 13.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 14.2 | 14.1 | 14.5 | 3.5× | 13.5 | 10.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.0 | 3.9 | 4.0 | — | 4.3 | 9.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.2 | 4.2 | 4.2 | — | 3.8 | 9.4 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 5.7 | 5.6 | 6.7 | 1.4× | 5.5 | 5.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 3.3 | 3.2 | 3.6 | 0.8× | 4.2 | 5.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 3.5 | 3.5 | 3.8 | — | 3.1 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 3.4 | 3.3 | 3.5 | 0.8× | 2.9 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 3.5 | 3.2 | 5.9 | — | 2.9 | 8.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.3 | 3.1 | 3.6 | — | 2.9 | 9.0 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.3 | 3.2 | 3.3 | — | 2.8 | 7.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.2 | 2.2 | 2.4 | — | 1.8 | 2.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 3.2 | 3.1 | 3.4 | — | 2.8 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 4/4 runs | 3.6 | 3.2 | 3.9 | — | 3.1 | 8.8 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 3/3 runs | 3.5 | 3.1 | 3.7 | 1.0× | 3.0 | 8.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 4/4 runs | 3.3 | 3.1 | 3.4 | 0.9× | 2.9 | 8.7 |
| sed -n method | 19 | 398 | 417 | +1% | 4/4 runs | 2.1 | 2.0 | 2.2 | 0.6× | 1.7 | 2.5 |
| python script | 60 | 398 | 458 | +11% | 4/4 runs | 13.5 | 13.5 | 13.7 | 3.7× | 13.1 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.1 | 3.1 | 3.2 | — | 2.6 | 7.8 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.1 | 3.1 | 3.3 | 1.0× | 2.7 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 15.6 | 15.4 | 15.9 | 5.0× | 15.0 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 25.2 | 23.9 | 25.8 | 8.0× | 24.9 | 45.0 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.1 | 3.0 | 3.1 | — | 2.5 | 7.8 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 15.3 | 15.2 | 16.1 | 4.9× | 14.9 | 10.7 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 24.7 | 24.2 | 25.1 | 8.0× | 24.8 | 47.1 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.2 | 5.2 | 5.2 | — | 4.7 | 8.6 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 17.9 | 17.7 | 18.8 | 3.4× | 16.2 | 10.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 23.8 | 23.0 | 24.8 | 4.6× | 22.8 | 43.1 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 4/4 runs | 3.2 | 2.8 | 3.2 | — | 2.5 | 8.9 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 4/4 runs | 2.9 | 2.6 | 3.6 | 0.9× | 2.2 | 4.5 |
| python script | 55 | 124 | 179 | +58% | 4/4 runs | 13.6 | 13.6 | 13.7 | 4.3× | 13.1 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 3.4 | 3.1 | 3.6 | — | 2.8 | 8.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 5.2 | 5.1 | 9.9 | 1.5× | 4.3 | 4.6 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 14.4 | 14.0 | 14.6 | 4.2× | 13.7 | 11.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 12.2 | 12.1 | 12.6 | — | 9.6 | 9.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 12.3 | 12.2 | 12.5 | 1.0× | 9.6 | 9.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 27.9 | 27.9 | 28.7 | 2.3× | 23.5 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 44.0 | 43.9 | 44.7 | 3.6× | 30.6 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 13.2 | 13.1 | 36.5 | 1.1× | 9.7 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 16.3 | 15.9 | 19.6 | 1.3× | 12.8 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.5 | 4.4 | 5.7 | — | 4.4 | 7.5 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 5.4 | 4.7 | 13.8 | 1.2× | 4.4 | 7.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.0 | 2.9 | 3.4 | 0.7× | 2.6 | 5.1 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.5 | 5.3 | 5.5 | — | 6.5 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.5 | 3.5 | 3.6 | 0.6× | 3.0 | 5.3 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.0 | 4.0 | 4.1 | — | 3.7 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.2 | 4.2 | 7.3 | 1.0× | 3.8 | 8.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.5 | 2.4 | 3.3 | 0.6× | 2.0 | 5.4 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 13.7 | 13.6 | 13.8 | — | 12.9 | 9.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.7 | 9.7 | 9.8 | — | 9.2 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 11.7 | 11.4 | 11.8 | — | 13.4 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 11.1 | 11.1 | 11.2 | — | 11.7 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 130 | 138 | — | 100% | 13.5 | 13.4 | 13.6 | — | 12.5 | 9.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 9.6 | 9.4 | 9.7 | — | 9.0 | 9.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 11.2 | 11.2 | 11.2 | — | 12.9 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 11.1 | 11.0 | 11.1 | — | 11.7 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.7s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.8 | 16.6 | 16.9 | — | 34.7 | 11.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.6 | 13.1 | 14.2 | — | 31.6 | 10.1 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 15.8 | 15.7 | 18.5 | 1.2× | 40.9 | 5.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 31.8 | 30.7 | 32.3 | 2.3× | 51.4 | 36.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 46.8 | 46.4 | 48.0 | — | 46.3 | 2.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 45.1 | 44.6 | 49.8 | 3.3× | 43.7 | 2.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 4.6 | 4.4 | 4.7 | — | 4.1 | 9.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.5 | 4.2 | 4.6 | — | 4.0 | 9.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 3.4 | 3.3 | 3.4 | — | 2.9 | 7.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.0 | 2.9 | 3.3 | — | 2.6 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 3.5 | 3.3 | 3.6 | — | 3.0 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 4/4 runs | 5.0 | 4.4 | 5.1 | — | 4.3 | 9.2 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 3/3 runs | 4.8 | 4.4 | 4.9 | 1.0× | 4.2 | 9.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 4/4 runs | 4.6 | 4.3 | 4.7 | 0.9× | 4.0 | 9.2 |
| sed -n method | 19 | 424 | 443 | +0% | 4/4 runs | 2.5 | 2.4 | 2.6 | 0.5× | 2.0 | 2.4 |
| python script | 60 | 424 | 484 | +10% | 4/4 runs | 15.5 | 15.1 | 15.6 | 3.1× | 14.8 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.1 | 3.0 | 3.3 | — | 2.5 | 7.9 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 3.2 | 3.1 | 3.5 | 1.1× | 2.8 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 15.7 | 15.4 | 16.1 | 5.1× | 15.1 | 10.4 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 23.6 | 23.2 | 24.0 | 7.7× | 23.4 | 45.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 5.2 | 5.0 | 5.2 | — | 4.6 | 8.9 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 16.7 | 16.7 | 17.7 | 3.2× | 16.5 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 25.7 | 25.5 | 26.5 | 5.0× | 26.1 | 48.6 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.8 | 10.7 | 20.3 | — | 10.2 | 11.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 31.0 | 26.5 | 98.3 | 1.7× | 25.4 | 11.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 34.0 | 33.6 | 119 | 1.9× | 36.0 | 47.6 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 4/4 runs | 3.0 | 2.7 | 3.0 | — | 2.4 | 8.6 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 4/4 runs | 2.5 | 2.4 | 2.7 | 0.8× | 2.1 | 4.4 |
| python script | 55 | 140 | 195 | +51% | 4/4 runs | 13.3 | 13.0 | 13.9 | 4.5× | 12.9 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 8.3 | 8.3 | 10.5 | — | 7.5 | 10.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 16.0 | 14.8 | 16.2 | 1.9× | 14.2 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 19.1 | 18.0 | 19.2 | 2.3× | 18.1 | 13.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 101 | 90.4 | 149 | — | 101 | 11.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 89.7 | 89.3 | 91.9 | 0.9× | 94.9 | 11.6 |
| python script | 66 | 0 | 66 | +214% | all files identical | 203 | 189 | 245 | 2.0× | 112 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 454 | 445 | 465 | 4.5× | 168 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 164 | 161 | 167 | 1.6× | 77.7 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 163 | 159 | 177 | 1.6× | 101 | 5.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 13.7 | 13.5 | 13.7 | — | 17.1 | 7.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 13.2 | 13.2 | 13.3 | 1.0× | 17.1 | 7.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 12.2 | 12.0 | 12.2 | 0.9× | 15.6 | 5.9 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 17.5 | 17.0 | 18.2 | — | 26.8 | 8.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 15.4 | 14.8 | 15.5 | 0.9× | 19.4 | 6.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.4 | 4.3 | 4.4 | — | 4.6 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.3 | 4.3 | 4.5 | 1.0× | 4.7 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.9 | 2.8 | 3.0 | 0.7× | 2.7 | 6.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 17.2 | 17.0 | 17.3 | — | 15.9 | 9.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.2 | 11.1 | 11.6 | — | 10.8 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.6 | 12.2 | 12.9 | — | 14.4 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 12.2 | 12.0 | 12.8 | — | 13.3 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 15.9 | 15.8 | 16.1 | — | 15.4 | 9.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 10.9 | 10.6 | 11.0 | — | 10.3 | 9.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.2 | 12.0 | 12.6 | — | 14.1 | 9.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 11.9 | 11.9 | 11.9 | — | 12.8 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 58197?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.9 | 4.8 | 4.9 | — | 4.5 | 7.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 9.7 | 9.3 | 18.1 | — | 9.0 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 20.0 | 19.6 | 20.5 | — | 9.4 | 7.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 14.5 | 14.2 | 17.3 | 0.7× | 11.2 | 3.5 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 731 | 756 | — | 5.8 | 7.4 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,025 | 1,024 | 1,026 | — | 23.8 | 12.5 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 766 | 766 | 767 | — | 65.2 | 12.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 848 | 846 | 848 | — | 44.9 | 23.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 748 | 747 | 753 | — | 46.4 | 23.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 133 | 175 | — | 4/4 PNGs | 554 | 527 | 656 | — | 883 | 222.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,376 | 1,289 | 1,392 | — | 2,263 | 215.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 392 | 387 | 424 | — | 670 | 221.1 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 689 | 674 | 705 | — | 1,070 | 210.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
