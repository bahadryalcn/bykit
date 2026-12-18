# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 3 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.9 | 2.9 |
| rg --version | 2.5 | 2.4 |
| git --version | 2.6 | 2.5 |
| python -c pass | 13.2 | 13.0 |
| node -e 0 | 30.2 | 28.9 |
| bash -c : | 3.2 | 3.1 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 32.2 | 30.9 | 32.5 | — | 24.8 | 8.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 30.8 | 29.6 | 31.6 | 1.0× | 23.5 | 8.7 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 109 | 103 | 110 | — | 102 | 9.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 271 | 263 | 277 | — | 270 | 45.4 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 4.5 | 4.4 | 4.5 | — | 3.5 | 9.2 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 40.0 | 39.4 | 40.2 | — | 39.1 | 11.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 20.9 | 20.6 | 21.0 | 4.7× | 20.1 | 10.4 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 4.8 | 4.8 | 4.9 | — | 3.8 | 9.0 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 32.1 | 31.5 | 32.1 | — | 31.1 | 11.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 50.2 | 49.5 | 50.5 | 10.4× | 49.2 | 13.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 22.0 | 20.9 | 22.7 | 4.5× | 21.1 | 10.3 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.0 | 5.0 | 5.2 | — | 5.6 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.4 | 5.2 | 5.5 | — | 4.9 | 9.2 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.8 | 7.0 | 8.1 | 1.4× | 8.1 | 5.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 4/4 runs | 4.6 | 4.5 | 4.7 | 0.8× | 6.0 | 5.6 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/4 runs | 4.7 | 4.7 | 4.8 | — | 4.2 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 4/4 runs | 4.4 | 4.4 | 4.5 | 0.8× | 3.9 | 2.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 4.7 | 4.7 | 4.8 | — | 4.2 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.5 | 4.5 | 4.8 | — | 4.1 | 8.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 4.1 | 4.1 | 4.2 | — | 3.6 | 7.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 3.0 | 2.9 | 3.1 | — | 2.5 | 2.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 4.5 | 4.4 | 5.8 | — | 3.9 | 4.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 4/4 runs | 4.5 | 4.4 | 4.7 | — | 4.0 | 8.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 3/3 runs | 4.5 | 4.3 | 5.0 | 1.0× | 4.0 | 8.8 |
| bykit read -cs | 12 | 402 | 414 | +0% | 4/4 runs | 4.4 | 4.3 | 4.4 | 1.0× | 3.9 | 9.0 |
| sed -n method | 19 | 398 | 417 | +1% | 4/4 runs | 2.7 | 2.6 | 2.7 | 0.6× | 2.2 | 2.4 |
| python script | 60 | 398 | 458 | +11% | 4/4 runs | 20.2 | 19.9 | 20.8 | 4.5× | 19.8 | 10.5 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.9 | 3.6 | 6.9 | — | 3.0 | 7.8 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 4.3 | 4.0 | 4.3 | 1.1× | 3.7 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 22.5 | 22.2 | 23.0 | 5.8× | 21.9 | 10.5 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 32.8 | 32.7 | 37.8 | 8.4× | 34.6 | 45.3 |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 4/4 runs | 3.6 | 3.5 | 3.7 | — | 3.0 | 7.7 |
| python script | 60 | 14 | 74 | +185% | 4/4 runs | 22.3 | 22.2 | 23.5 | 6.2× | 22.1 | 10.7 |
| node -e | 40 | 14 | 54 | +108% | 4/4 runs | 33.1 | 32.4 | 35.7 | 9.2× | 34.2 | 47.3 |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 6.2 | 6.1 | 6.5 | — | 6.2 | 8.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.2 | 25.0 | 25.4 | 4.0× | 24.1 | 10.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 31.9 | 31.3 | 36.7 | 5.1× | 31.0 | 43.4 |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 4/4 runs | 3.7 | 3.3 | 3.9 | — | 3.0 | 8.9 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 4/4 runs | 3.1 | 2.9 | 3.1 | 0.8× | 2.5 | 4.4 |
| python script | 55 | 124 | 179 | +58% | 4/4 runs | 19.9 | 19.8 | 20.1 | 5.4× | 19.3 | 11.7 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 4/4 runs | 3.5 | 3.1 | 3.6 | — | 2.9 | 9.0 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 4/4 runs | 6.1 | 5.6 | 6.3 | 1.7× | 5.0 | 4.5 |
| python script | 71 | 8 | 79 | +259% | 4/4 runs | 19.1 | 18.9 | 19.7 | 5.5× | 18.6 | 11.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 14.6 | 14.3 | 17.2 | — | 14.7 | 9.8 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 15.4 | 14.4 | 17.0 | 1.1× | 14.9 | 9.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 40.4 | 39.1 | 41.5 | 2.8× | 37.6 | 11.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 59.7 | 59.2 | 59.7 | 4.1× | 47.8 | 12.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 15.2 | 15.2 | 15.8 | 1.0× | 14.0 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 18.6 | 18.4 | 19.4 | 1.3× | 19.5 | 5.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 5.9 | 5.8 | 6.0 | — | 5.3 | 7.6 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 5.6 | 5.5 | 5.8 | 0.9× | 5.1 | 7.6 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.8 | 3.7 | 3.9 | 0.6× | 3.3 | 5.3 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 6.3 | 6.3 | 6.4 | — | 7.9 | 8.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.3 | 4.2 | 4.5 | 0.7× | 3.8 | 5.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.1 | 5.1 | 5.1 | — | 4.7 | 8.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.1 | 5.0 | 5.2 | 1.0× | 4.8 | 8.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.1 | 3.0 | 3.2 | 0.6× | 2.6 | 5.3 |

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 20.1 | 20.1 | 20.1 | — | 19.1 | 9.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 14.0 | 13.8 | 14.6 | — | 13.5 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 16.2 | 16.0 | 16.5 | — | 18.7 | 9.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 15.7 | 15.6 | 16.8 | — | 16.5 | 9.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 19.7 | 18.3 | 20.0 | — | 18.3 | 9.6 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 13.7 | 13.6 | 14.2 | — | 13.2 | 9.2 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 16.1 | 15.5 | 16.5 | — | 18.3 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 15.2 | 15.2 | 16.2 | — | 16.4 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 24.3 | 23.0 | 24.9 | — | 51.1 | 11.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 17.3 | 17.3 | 17.9 | — | 44.4 | 9.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 23.3 | 22.6 | 23.4 | 1.3× | 63.1 | 5.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 4/4 runs | 43.6 | 42.3 | 44.3 | 2.5× | 74.1 | 36.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/4 runs | 62.5 | 62.0 | 65.9 | — | 62.7 | 2.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 4/4 runs | 58.9 | 58.5 | 58.9 | 3.4× | 58.0 | 2.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 6.9 | 6.7 | 7.1 | — | 6.3 | 9.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.6 | 6.2 | 6.9 | — | 6.0 | 9.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 4.1 | 3.9 | 4.2 | — | 3.5 | 7.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 4.4 | 4.4 | 4.5 | — | 3.9 | 2.7 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 4.7 | 4.4 | 4.9 | — | 4.1 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 4/4 runs | 6.8 | 6.2 | 7.0 | — | 6.1 | 9.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 3/3 runs | 6.5 | 5.9 | 6.6 | 1.0× | 5.8 | 9.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 4/4 runs | 6.3 | 6.1 | 6.4 | 0.9× | 5.7 | 9.4 |
| sed -n method | 19 | 424 | 443 | +0% | 4/4 runs | 3.4 | 3.0 | 3.4 | 0.5× | 2.7 | 2.4 |
| python script | 60 | 424 | 484 | +10% | 4/4 runs | 21.4 | 21.1 | 21.7 | 3.1× | 20.8 | 11.1 |

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 4/4 runs | 3.5 | 3.3 | 3.9 | — | 3.0 | 8.0 |
| jq | 5 | 59 | 64 | -2% | 4/4 runs | 4.3 | 4.0 | 4.5 | 1.2× | 3.7 | 3.4 |
| python -c | 25 | 59 | 84 | +29% | 4/4 runs | 22.2 | 22.0 | 23.6 | 6.3× | 22.0 | 10.5 |
| node -e | 19 | 59 | 78 | +20% | 4/4 runs | 32.8 | 32.1 | 34.3 | 9.3× | 33.2 | 45.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 4/4 runs | 7.2 | 7.2 | 7.7 | — | 6.7 | 8.8 |
| python script | 60 | 174 | 234 | +26% | 4/4 runs | 26.0 | 25.2 | 26.2 | 3.6× | 25.1 | 11.8 |
| node -e | 40 | 174 | 214 | +15% | 4/4 runs | 37.6 | 37.4 | 39.2 | 5.2× | 38.5 | 48.8 |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.9 | 13.9 | 14.2 | — | 14.6 | 11.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 42.1 | 40.2 | 42.8 | 3.0× | 40.1 | 11.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 47.3 | 46.4 | 48.1 | 3.4× | 46.7 | 47.9 |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 4/4 runs | 3.8 | 3.5 | 3.8 | — | 3.1 | 9.1 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 4/4 runs | 3.3 | 3.2 | 3.4 | 0.9× | 2.7 | 4.4 |
| python script | 55 | 140 | 195 | +51% | 4/4 runs | 20.1 | 19.9 | 20.2 | 5.3× | 19.5 | 11.8 |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 4/4 runs | 11.5 | 11.2 | 11.8 | — | 10.8 | 10.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 4/4 runs | 25.5 | 25.4 | 26.0 | 2.2× | 24.2 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 4/4 runs | 27.6 | 27.5 | 28.4 | 2.4× | 27.1 | 13.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 88.1 | 86.7 | 89.5 | — | 155 | 11.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 88.1 | 86.4 | 88.5 | 1.0× | 154 | 11.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 265 | 264 | 274 | 3.0× | 223 | 11.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 547 | 537 | 555 | 6.2× | 315 | 12.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 187 | 183 | 189 | 2.1× | 141 | 3.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 180 | 176 | 183 | 2.0× | 187 | 5.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 20.2 | 20.2 | 20.3 | — | 26.7 | 7.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 20.0 | 19.5 | 21.0 | 1.0× | 26.4 | 7.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 17.3 | 16.9 | 17.7 | 0.9× | 24.4 | 6.0 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 26.0 | 24.9 | 26.7 | — | 39.9 | 8.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 21.8 | 20.9 | 23.3 | 0.8× | 28.0 | 6.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.0 | 6.0 | 6.1 | — | 6.8 | 8.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 6.2 | 6.1 | 6.8 | 1.0× | 7.0 | 8.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 4.1 | 4.0 | 4.1 | 0.7× | 4.0 | 6.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 26.7 | 26.3 | 27.8 | — | 25.9 | 9.7 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 18.3 | 17.8 | 20.4 | — | 18.2 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 19.5 | 18.8 | 20.5 | — | 22.1 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 19.4 | 18.3 | 19.7 | — | 20.6 | 9.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 148 | 156 | — | 100% | 26.9 | 26.6 | 27.7 | — | 26.1 | 9.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 17.5 | 17.5 | 18.7 | — | 17.2 | 9.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 20.3 | 20.1 | 20.4 | — | 22.6 | 9.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 19.3 | 19.1 | 19.7 | — | 20.9 | 9.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 34511?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 6.0 | 5.9 | 6.2 | — | 5.4 | 7.4 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | — | PID found | 12.5 | 12.2 | 16.9 | — | 11.8 | 3.9 |

#### Free a port: kill the listener until the port accepts no connection

3 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 4/4 | 23.7 | 23.4 | 23.8 | — | 12.4 | 7.3 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 4/4 | 18.2 | 17.7 | 21.3 | 0.8× | 16.0 | 3.6 |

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
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 757 | 757 | 757 | — | 6.8 | 7.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,032 | 1,032 | 1,032 | — | 30.8 | 12.7 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 785 | 785 | 786 | — | 84.5 | 12.7 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 871 | 870 | 872 | — | 69.5 | 23.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 773 | 772 | 773 | — | 70.9 | 23.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

3 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 754 | 729 | 778 | — | 1,211 | 221.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,889 | 1,874 | 1,896 | — | 3,265 | 215.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 531 | 489 | 537 | — | 1,000 | 220.3 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 972 | 951 | 999 | — | 1,524 | 211.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
