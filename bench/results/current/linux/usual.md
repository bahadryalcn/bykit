# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.9 | 1.9 |
| rg --version | 1.4 | 1.3 |
| git --version | 1.6 | 1.5 |
| python -c pass | 13.1 | 13.0 |
| node -e 0 | 28.7 | 27.6 |
| bash -c : | 2.0 | 1.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 24.5 | 24.2 | 25.0 | — | 20.0 | 120.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 23.8 | 23.1 | 24.2 | 1.0× | 19.4 | 120.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 118 | 114 | 118 | — | 113 | 120.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 279 | 275 | 279 | — | 280 | 120.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.6 | 3.5 | 3.7 | — | 2.9 | 120.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 44.3 | 42.6 | 44.8 | — | 43.5 | 120.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 23.2 | 22.7 | 23.5 | 6.5× | 22.7 | 120.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.7 | 3.7 | 3.8 | — | 3.1 | 120.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 35.2 | 34.2 | 35.5 | — | 34.5 | 120.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 54.5 | 50.7 | 55.6 | 14.5× | 53.6 | 120.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 23.1 | 21.8 | 23.7 | 6.2× | 22.6 | 120.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.7 | 4.5 | 4.7 | — | 5.6 | 121.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.9 | 4.7 | 5.1 | — | 4.7 | 121.2 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.6 | 6.2 | 7.2 | 1.3× | 7.7 | 121.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 3.9 | 3.7 | 4.0 | 0.8× | 5.5 | 121.2 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 5.2 | 5.1 | 5.3 | — | 4.0 | 121.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 4.9 | 4.8 | 5.0 | 1.0× | 3.7 | 121.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 3.6 | 3.6 | 3.7 | — | 3.4 | 121.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.5 | 3.5 | 3.6 | — | 3.3 | 121.2 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 3.1 | 3.1 | 3.3 | — | 2.9 | 121.2 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 3.0 | 2.9 | 3.0 | — | 1.8 | 121.2 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 3.5 | 3.4 | 3.5 | — | 3.2 | 121.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 3.9 | 3.4 | 3.9 | — | 3.5 | 121.2 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 3.5 | 3.4 | 3.8 | 0.9× | 3.3 | 121.2 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.9 | 1.7 | 1.9 | 0.5× | 1.6 | 121.2 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 21.9 | 20.9 | 22.2 | 5.7× | 21.3 | 121.2 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.5 | 2.5 | 2.6 | — | 2.2 | 121.2 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 3.1 | 3.0 | 3.2 | 1.2× | 2.9 | 121.2 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 24.5 | 23.7 | 24.7 | 9.6× | 24.0 | 121.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 34.9 | 33.5 | 36.4 | 13.7× | 35.5 | 121.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.7 | 2.6 | 2.8 | — | 2.4 | 121.2 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 24.9 | 23.9 | 25.3 | 9.2× | 24.5 | 121.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 35.3 | 34.7 | 36.5 | 13.1× | 36.1 | 121.2 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.2 | 5.1 | 5.4 | — | 5.8 | 121.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 27.6 | 27.0 | 27.7 | 5.3× | 26.7 | 121.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 32.6 | 31.0 | 32.8 | 6.2× | 32.3 | 121.2 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 2.7 | 2.3 | 2.7 | — | 2.3 | 121.2 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 2.1 | 1.9 | 2.2 | 0.8× | 1.9 | 121.2 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 20.4 | 19.8 | 20.8 | 7.6× | 20.1 | 121.2 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 2.6 | 2.3 | 2.7 | — | 2.3 | 121.2 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 4.1 | 3.8 | 4.2 | 1.6× | 3.6 | 121.2 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 20.3 | 19.7 | 20.4 | 7.8× | 19.9 | 121.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 13.0 | 12.1 | 13.4 | — | 13.7 | 121.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 13.1 | 12.1 | 13.7 | 1.0× | 14.0 | 121.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 40.4 | 39.4 | 41.7 | 3.1× | 39.1 | 121.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 60.7 | 58.8 | 61.9 | 4.7× | 49.4 | 121.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 14.3 | 13.6 | 14.9 | 1.1× | 13.9 | 121.7 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 17.4 | 16.2 | 17.9 | 1.3× | 18.8 | 121.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.7 | 5.6 | 5.8 | — | 4.9 | 121.7 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.1 | 3.0 | 3.1 | 0.5× | 2.8 | 121.7 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.8 | 6.7 | 6.9 | — | 7.9 | 121.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.6 | 3.5 | 3.7 | 0.5× | 3.3 | 121.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.6 | 4.6 | 4.7 | — | 6.1 | 121.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.1 | 2.1 | 2.2 | 0.5× | 1.8 | 121.7 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 19.4 | 19.1 | 20.5 | — | 19.2 | 121.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 14.3 | 14.0 | 14.4 | — | 14.0 | 121.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 16.7 | 16.5 | 17.0 | — | 19.6 | 121.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 16.1 | 15.9 | 16.3 | — | 17.4 | 121.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 20.4 | 19.5 | 20.5 | — | 19.5 | 121.7 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 14.7 | 14.4 | 14.9 | — | 14.3 | 121.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 17.3 | 16.7 | 17.9 | — | 20.3 | 121.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 16.8 | 16.1 | 16.9 | — | 18.0 | 121.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.6s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 22.3 | 22.0 | 22.6 | — | 50.6 | 128.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 16.8 | 16.4 | 17.3 | — | 45.1 | 128.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.9 | 21.2 | 22.6 | 1.3× | 62.2 | 128.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 40.0 | 39.9 | 41.2 | 2.4× | 72.0 | 128.7 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 68.1 | 67.9 | 68.3 | — | 67.1 | 128.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 65.0 | 64.5 | 65.0 | 3.9× | 63.6 | 128.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 5.0 | 4.9 | 5.2 | — | 4.8 | 132.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.9 | 4.9 | 5.0 | — | 4.7 | 132.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.8 | 2.7 | 2.9 | — | 2.6 | 132.0 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.9 | 3.9 | 4.0 | — | 2.8 | 132.0 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 3.3 | 3.1 | 3.5 | — | 3.1 | 132.0 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 5.4 | 4.9 | 5.4 | — | 5.1 | 132.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 5.1 | 5.0 | 5.3 | 0.9× | 4.9 | 132.0 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 2.2 | 2.0 | 2.2 | 0.4× | 1.9 | 132.0 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 22.1 | 21.8 | 22.2 | 4.1× | 21.8 | 132.0 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.5 | 2.4 | 2.5 | — | 2.2 | 132.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 3.0 | 2.9 | 3.2 | 1.2× | 2.8 | 132.0 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 23.7 | 23.2 | 23.7 | 9.6× | 23.3 | 132.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 34.7 | 31.7 | 35.4 | 14.1× | 34.7 | 132.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 6.2 | 6.0 | 6.3 | — | 5.8 | 132.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 26.4 | 25.8 | 27.0 | 4.3× | 26.2 | 132.0 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 37.7 | 36.7 | 38.3 | 6.1× | 38.4 | 132.0 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.9 | 12.6 | 12.9 | — | 13.7 | 132.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 43.2 | 41.8 | 43.8 | 3.4× | 42.2 | 132.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.6 | 48.0 | 49.1 | 3.8× | 49.1 | 132.0 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 2.4 | 2.2 | 2.5 | — | 2.1 | 132.0 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 2.0 | 1.8 | 2.1 | 0.8× | 1.7 | 132.0 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 19.3 | 18.9 | 19.6 | 8.0× | 19.0 | 132.0 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 11.3 | 10.8 | 11.4 | — | 11.0 | 132.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 23.0 | 22.6 | 23.7 | 2.0× | 22.6 | 132.0 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 28.5 | 27.7 | 28.5 | 2.5× | 28.1 | 132.0 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 82.3 | 81.8 | 135 | — | 153 | 133.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 82.5 | 81.0 | 90.4 | 1.0× | 154 | 133.0 |
| python script | 66 | 0 | 66 | +214% | all files identical | 252 | 246 | 259 | 3.1× | 216 | 133.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 485 | 478 | 498 | 5.9× | 302 | 133.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 172 | 162 | 174 | 2.1× | 140 | 133.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 159 | 154 | 159 | 1.9× | 177 | 133.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 10.1 | 9.8 | 10.7 | — | 16.6 | 133.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 8.4 | 7.9 | 8.7 | 0.8× | 14.4 | 133.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 16.8 | 16.0 | 18.1 | — | 32.3 | 133.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 12.9 | 12.5 | 13.0 | 0.8× | 19.3 | 133.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.8 | 5.8 | 5.9 | — | 8.2 | 133.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 3.2 | 3.1 | 3.2 | 0.5× | 3.2 | 133.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 27.0 | 26.7 | 28.2 | — | 26.7 | 133.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 18.3 | 18.0 | 18.4 | — | 17.9 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 20.7 | 19.9 | 21.1 | — | 23.7 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 20.8 | 19.7 | 21.1 | — | 22.6 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 27.0 | 26.7 | 28.1 | — | 26.6 | 133.0 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 18.3 | 17.2 | 18.3 | — | 17.7 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 21.0 | 20.0 | 21.2 | — | 23.9 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 20.3 | 18.6 | 20.6 | — | 21.8 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 52129?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.9 | 4.6 | 5.1 | — | 4.6 | 133.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 18.1 | 11.6 | 22.4 | — | 11.4 | 133.0 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 21.6 | 21.4 | 21.6 | — | 10.9 | 133.0 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 30.7 | 18.7 | 32.2 | 1.4× | 15.4 | 133.0 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | — | 200 OK | 2.7 | 2.6 | 2.7 | — | 2.6 | 133.0 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 61.0 | 59.1 | 62.1 | — | 62.3 | 133.0 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 44.4 | 42.5 | 45.7 | — | 49.6 | 133.0 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 756 | 756 | — | 6.1 | 133.0 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,031 | 1,030 | 1,031 | — | 29.8 | 133.0 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 783 | 782 | 783 | — | 82.0 | 133.0 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 871 | 870 | 872 | — | 69.8 | 133.0 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 773 | 772 | 775 | — | 71.8 | 133.0 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 777 | 719 | 804 | — | 1,236 | 225.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,851 | 1,813 | 1,853 | — | 3,176 | 216.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 530 | 516 | 532 | — | 1,006 | 222.1 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 967 | 944 | 971 | — | 1,486 | 213.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
