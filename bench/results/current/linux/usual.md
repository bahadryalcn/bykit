# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1018-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.1 | 1.1 |
| rg --version | 0.8 | 0.7 |
| git --version | 0.9 | 0.9 |
| python -c pass | 8.3 | 8.0 |
| node -e 0 | 18.3 | 17.2 |
| bash -c : | 1.1 | 1.0 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 13.3 | 13.0 | 13.5 | — | 10.5 | 120.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 12.7 | 12.4 | 12.9 | 1.0× | 10.0 | 120.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 66.9 | 65.5 | 67.8 | — | 64.7 | 120.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 176 | 167 | 178 | — | 177 | 120.4 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 1.9 | 1.8 | 2.0 | — | 1.5 | 120.5 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 24.4 | 24.2 | 24.7 | — | 24.4 | 120.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 12.8 | 12.8 | 13.1 | 6.9× | 12.7 | 120.5 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.3 | 2.1 | 2.4 | — | 1.8 | 120.5 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.4 | 20.1 | 20.9 | — | 20.3 | 120.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 32.5 | 32.1 | 32.6 | 14.3× | 32.1 | 120.5 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 13.2 | 12.9 | 14.2 | 5.8× | 13.0 | 120.5 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.3 | 2.3 | 2.4 | — | 3.1 | 121.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.3 | 2.2 | 2.3 | — | 2.1 | 121.0 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.1 | 3.1 | 4.2 | 1.4× | 3.3 | 121.0 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 1.9 | 1.8 | 2.1 | 0.8× | 2.8 | 121.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 2.8 | 2.8 | 2.8 | — | 1.6 | 121.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 2.7 | 2.6 | 2.7 | 1.2× | 1.5 | 121.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 6.7 | 6.6 | 6.7 | — | 6.6 | 121.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.7 | 6.7 | 6.8 | — | 6.6 | 121.0 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 1.7 | 1.6 | 1.7 | — | 1.5 | 121.0 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.1 | 2.1 | 2.2 | — | 1.0 | 121.0 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.0 | 2.0 | 2.0 | — | 1.9 | 121.0 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 7.1 | 6.7 | 7.5 | — | 7.1 | 121.0 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 6.8 | 6.7 | 7.4 | 1.0× | 6.8 | 121.0 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.0 | 1.0 | 1.2 | 0.1× | 0.9 | 121.0 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 13.3 | 12.9 | 14.3 | 1.9× | 13.4 | 121.0 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.4 | — | 1.1 | 121.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.7 | 1.6 | 1.7 | 1.3× | 1.5 | 121.0 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.0 | 13.9 | 14.3 | 10.7× | 13.9 | 121.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 20.9 | 20.3 | 21.5 | 16.0× | 21.3 | 121.0 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.4 | 1.4 | 1.5 | — | 1.2 | 121.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 14.3 | 14.1 | 14.8 | 10.1× | 14.3 | 121.0 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 22.4 | 20.5 | 22.8 | 15.8× | 22.5 | 121.0 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 3.0 | 2.8 | 3.0 | — | 3.3 | 121.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 16.0 | 15.6 | 16.3 | 5.3× | 15.7 | 121.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 20.5 | 18.2 | 20.7 | 6.8× | 20.1 | 121.1 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 1.3 | 1.3 | 1.3 | — | 1.1 | 121.1 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 1.1 | 1.1 | 1.2 | 0.9× | 1.0 | 121.1 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 11.7 | 11.6 | 11.8 | 9.1× | 11.5 | 121.1 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 121.1 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.2 | 2.1 | 2.3 | 1.7× | 1.9 | 121.1 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 11.7 | 11.6 | 11.7 | 9.0× | 11.6 | 121.1 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 7.5 | 7.0 | 8.0 | — | 7.5 | 121.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 7.6 | 6.9 | 8.0 | 1.0× | 7.3 | 121.7 |
| python script | 66 | 0 | 66 | -71% | all files identical | 21.4 | 21.1 | 21.8 | 2.8× | 21.2 | 121.7 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 33.5 | 31.3 | 34.4 | 4.4× | 27.2 | 121.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 5.3 | 5.0 | 5.4 | 0.7× | 5.9 | 121.7 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 7.5 | 7.3 | 7.6 | 1.0× | 8.7 | 121.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.5 | 3.5 | 3.5 | — | 2.4 | 121.7 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.4 | 1.4 | 1.4 | 0.4× | 1.2 | 121.7 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 3.6 | 3.5 | 3.6 | — | 4.0 | 121.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 1.7 | 1.6 | 1.7 | 0.5× | 1.5 | 121.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.6 | 2.6 | 2.6 | — | 3.4 | 121.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.1 | 1.1 | 1.2 | 0.4× | 1.0 | 121.7 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 11.8 | 11.6 | 11.8 | — | 11.0 | 121.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.2 | 8.1 | 8.3 | — | 8.1 | 121.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.4 | 9.4 | 9.5 | — | 11.1 | 121.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 9.3 | 9.3 | 9.3 | — | 9.9 | 121.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 11.6 | 11.5 | 11.7 | — | 10.9 | 121.7 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 8.2 | 8.1 | 8.3 | — | 8.0 | 121.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.5 | 9.3 | 9.5 | — | 11.0 | 121.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 9.3 | 9.2 | 9.4 | — | 10.0 | 121.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 16.0 | 14.9 | 16.0 | — | 30.4 | 128.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 11.3 | 10.9 | 11.5 | — | 24.5 | 128.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 12.0 | 10.7 | 12.8 | 1.1× | 28.9 | 128.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 26.8 | 26.2 | 27.2 | 2.4× | 43.0 | 128.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 39.7 | 38.1 | 40.9 | — | 38.4 | 128.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 37.6 | 36.1 | 39.4 | 3.3× | 37.5 | 128.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 8.9 | 8.9 | 9.0 | — | 8.8 | 131.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.9 | 8.8 | 9.0 | — | 8.7 | 131.8 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 1.9 | 1.8 | 1.9 | — | 1.7 | 131.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.1 | 3.1 | 3.2 | — | 1.9 | 131.8 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.2 | 2.2 | 2.2 | — | 2.0 | 131.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 8.9 | 8.8 | 8.9 | — | 8.7 | 131.8 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 8.9 | 8.7 | 8.9 | 1.0× | 8.7 | 131.8 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 1.3 | 1.2 | 1.3 | 0.1× | 1.1 | 131.8 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 13.4 | 13.4 | 13.6 | 1.5× | 13.4 | 131.8 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.4 | 1.3 | 1.4 | — | 1.2 | 131.8 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.7 | 1.6 | 1.7 | 1.2× | 1.6 | 131.8 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.4 | 14.0 | 14.6 | 10.4× | 14.2 | 131.8 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 22.4 | 21.1 | 22.9 | 16.2× | 22.6 | 131.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 3.7 | 3.6 | 3.9 | — | 3.5 | 131.8 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 16.2 | 15.9 | 16.7 | 4.3× | 16.1 | 131.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 23.9 | 23.6 | 25.1 | 6.4× | 25.1 | 131.8 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 9.5 | 8.8 | 9.8 | — | 10.9 | 131.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 27.2 | 26.8 | 27.7 | 2.9× | 27.1 | 131.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 33.2 | 30.9 | 34.9 | 3.5× | 33.9 | 131.8 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 1.3 | 1.3 | 1.4 | — | 1.2 | 131.8 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 1.1 | 1.1 | 1.2 | 0.8× | 1.0 | 131.8 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 11.7 | 11.6 | 11.9 | 8.7× | 11.6 | 131.8 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 5.0 | 4.7 | 5.3 | — | 4.8 | 131.8 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 11.3 | 11.2 | 11.6 | 2.3× | 11.0 | 131.8 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 15.4 | 15.1 | 16.2 | 3.1× | 15.5 | 131.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 76.2 | 73.3 | 77.0 | — | 95.3 | 133.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 77.2 | 74.8 | 77.9 | 1.0× | 93.9 | 133.0 |
| python script | 66 | 0 | 66 | -72% | all files identical | 87.5 | 84.6 | 87.9 | 1.1× | 86.3 | 133.0 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 233 | 227 | 234 | 3.1× | 134 | 133.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 43.8 | 42.0 | 45.6 | 0.6× | 44.9 | 133.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 44.4 | 44.0 | 44.9 | 0.6× | 66.8 | 133.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.2 | 8.1 | 8.2 | — | 10.4 | 133.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 7.0 | 6.7 | 7.1 | 0.8× | 9.1 | 133.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 10.1 | 9.8 | 10.5 | — | 15.6 | 133.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.2 | 8.1 | 8.4 | 0.8× | 10.4 | 133.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.7 | 3.6 | 3.7 | — | 4.5 | 133.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.7 | 1.8 | 0.5× | 1.8 | 133.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 16.2 | 16.1 | 16.2 | — | 15.7 | 133.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.6 | 10.4 | 10.6 | — | 10.4 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.9 | 11.7 | 12.0 | — | 13.9 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 11.7 | 11.5 | 11.8 | — | 12.9 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 16.1 | 16.0 | 16.1 | — | 15.5 | 133.0 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 10.8 | 10.5 | 10.9 | — | 10.5 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.7 | 11.6 | 11.9 | — | 13.8 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 11.7 | 11.5 | 11.8 | — | 12.9 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 59699?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 2.3 | 2.3 | 2.5 | — | 2.2 | 133.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 4.3 | 4.2 | 9.9 | — | 4.1 | 133.0 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 15.6 | 15.5 | 15.7 | — | 5.3 | 133.0 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 14.3 | 12.2 | 15.9 | 0.9× | 7.2 | 133.0 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 1.7 | 1.6 | 1.8 | — | 1.6 | 133.0 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 38.7 | 37.8 | 39.3 | — | 40.3 | 133.0 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 29.2 | 28.1 | 30.6 | — | 32.3 | 133.0 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 755 | 756 | — | 4.3 | 133.0 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,022 | 1,021 | 1,022 | — | 20.7 | 133.0 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 758 | 756 | 759 | — | 56.3 | 133.0 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 850 | 850 | 851 | — | 49.0 | 133.0 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 752 | 751 | 752 | — | 50.3 | 133.0 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 515 | 488 | 601 | — | 738 | 225.2 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,299 | 1,279 | 1,312 | — | 2,061 | 216.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 332 | 329 | 339 | — | 596 | 222.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 662 | 650 | 665 | — | 952 | 213.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
