# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.26; commit: 27f2f89; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.4 | 1.3 |
| rg --version | 1.0 | 0.9 |
| git --version | 1.1 | 1.0 |
| python -c pass | 10.6 | 10.0 |
| node -e 0 | 24.7 | 22.5 |
| bash -c : | 1.4 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 21.2 | 20.3 | 22.1 | — | 13.8 | 120.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 19.8 | 19.0 | 20.8 | 0.9× | 13.1 | 120.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 88.4 | 84.8 | 88.8 | — | 83.3 | 120.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 237 | 232 | 240 | — | 236 | 120.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.9 | 2.7 | 3.0 | — | 2.0 | 120.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.9 | 32.0 | 33.2 | — | 32.2 | 120.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 17.1 | 17.0 | 17.7 | 5.9× | 16.7 | 120.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.3 | 3.0 | 3.4 | — | 2.3 | 120.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 27.4 | 26.2 | 28.1 | — | 26.7 | 120.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 42.9 | 42.0 | 43.2 | 13.0× | 42.3 | 120.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 17.5 | 17.0 | 17.9 | 5.3× | 17.0 | 120.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.0 | 2.9 | 3.1 | — | 3.9 | 121.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.8 | 2.8 | 2.9 | — | 2.6 | 121.2 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.7 | 4.8 | 6.0 | 2.0× | 5.0 | 121.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.5 | 2.4 | 2.7 | 0.9× | 3.6 | 121.2 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 3.3 | 3.2 | 3.3 | — | 2.1 | 121.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.2 | 3.1 | 3.2 | 1.1× | 1.9 | 121.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 8.4 | 8.4 | 8.6 | — | 8.3 | 121.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.4 | 8.4 | 8.5 | — | 8.3 | 121.2 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.1 | 2.0 | 2.2 | — | 1.9 | 121.2 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.3 | 2.3 | 2.3 | — | 1.1 | 121.2 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.5 | 2.5 | 2.6 | — | 2.4 | 121.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 8.6 | 8.6 | 8.6 | — | 8.4 | 121.2 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 8.7 | 8.5 | 8.8 | 1.0× | 8.5 | 121.2 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.3 | 1.2 | 1.4 | 0.1× | 1.1 | 121.2 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 16.6 | 16.5 | 17.3 | 1.9× | 16.6 | 121.2 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.7 | 1.6 | 1.8 | — | 1.5 | 121.2 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.1 | 3.3 | 1.3× | 2.0 | 121.2 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.3 | 17.7 | 18.8 | 10.8× | 18.2 | 121.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 27.3 | 26.4 | 28.6 | 16.1× | 28.3 | 121.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.9 | 1.8 | 1.9 | — | 1.6 | 121.2 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 18.9 | 18.3 | 19.2 | 10.1× | 18.6 | 121.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 28.2 | 27.3 | 28.6 | 15.0× | 29.2 | 121.2 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.1 | 4.9 | 5.3 | — | 4.8 | 121.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 23.6 | 23.3 | 24.0 | 4.7× | 21.2 | 121.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 30.0 | 27.2 | 32.9 | 5.9× | 28.0 | 121.2 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 1.7 | 1.6 | 1.8 | — | 1.5 | 121.2 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 1.4 | 1.3 | 1.5 | 0.8× | 1.2 | 121.2 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 15.5 | 15.2 | 15.6 | 8.9× | 15.3 | 121.2 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 2.0 | 1.7 | 2.1 | — | 1.7 | 121.2 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.1 | 2.9 | 3.2 | 1.6× | 2.8 | 121.2 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 16.6 | 16.0 | 16.8 | 8.4× | 16.3 | 121.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 14.4 | 13.6 | 14.5 | — | 10.5 | 121.8 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 13.8 | 13.5 | 14.0 | 1.0× | 10.3 | 121.8 |
| python script | 66 | 0 | 66 | -71% | all files identical | 37.4 | 37.2 | 37.7 | 2.6× | 28.5 | 121.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 60.9 | 59.0 | 66.4 | 4.2× | 38.0 | 121.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 18.7 | 18.1 | 19.2 | 1.3× | 8.4 | 121.8 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 22.0 | 20.0 | 23.8 | 1.5× | 12.8 | 121.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.8 | 3.8 | 3.8 | — | 2.7 | 121.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.6 | 1.5 | 1.6 | 0.4× | 1.4 | 121.8 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.1 | 4.0 | 4.1 | — | 5.1 | 121.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.0 | 1.9 | 2.0 | 0.5× | 1.8 | 121.8 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 4.0 | 4.0 | — | 4.3 | 121.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.4 | 1.4 | 1.5 | 0.4× | 1.2 | 121.8 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 16.0 | 15.9 | 16.0 | — | 14.9 | 121.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.3 | 10.8 | 11.3 | — | 10.9 | 121.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.9 | 12.4 | 13.1 | — | 14.8 | 121.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 12.3 | 12.0 | 12.7 | — | 13.3 | 121.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 15.9 | 14.8 | 16.1 | — | 15.0 | 121.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 11.2 | 10.9 | 11.6 | — | 11.1 | 121.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.2 | 12.5 | 13.4 | — | 15.3 | 121.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 12.9 | 12.5 | 13.1 | — | 13.6 | 121.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.5 | 18.1 | 19.5 | — | 39.5 | 128.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.7 | 12.4 | 13.8 | — | 32.9 | 128.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 15.8 | 14.6 | 16.7 | 1.2× | 40.9 | 128.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 35.4 | 33.7 | 37.5 | 2.6× | 55.6 | 128.7 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 51.5 | 49.6 | 52.1 | — | 49.8 | 128.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 48.6 | 48.4 | 49.3 | 3.6× | 47.7 | 128.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 11.3 | 11.1 | 11.4 | — | 11.1 | 132.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.5 | 11.3 | 13.0 | — | 11.6 | 132.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.3 | 2.2 | 2.4 | — | 2.1 | 132.1 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.2 | 3.4 | — | 2.2 | 132.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.8 | 2.7 | 2.8 | — | 2.6 | 132.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 11.1 | 10.9 | 11.2 | — | 10.9 | 132.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 11.1 | 11.0 | 11.6 | 1.0× | 11.0 | 132.1 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 1.7 | 1.5 | 1.7 | 0.1× | 1.4 | 132.1 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 17.5 | 17.3 | 17.8 | 1.6× | 17.3 | 132.1 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.7 | 1.6 | 1.8 | — | 1.5 | 132.1 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.2 | 2.1 | 3.3 | 1.3× | 2.0 | 132.1 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.3 | 17.8 | 18.5 | 10.6× | 18.1 | 132.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 29.4 | 26.8 | 31.3 | 17.0× | 29.2 | 132.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.7 | 4.6 | 4.8 | — | 4.5 | 132.1 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 20.6 | 19.9 | 20.7 | 4.4× | 20.3 | 132.1 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 31.7 | 30.5 | 33.5 | 6.7× | 32.6 | 132.1 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.5 | 12.1 | 12.8 | — | 13.4 | 132.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.8 | 35.3 | 38.9 | 2.9× | 34.4 | 132.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 42.5 | 40.3 | 44.0 | 3.4× | 41.4 | 132.1 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 1.7 | 1.5 | 1.7 | — | 1.4 | 132.1 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 1.4 | 1.3 | 1.5 | 0.8× | 1.2 | 132.1 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 15.1 | 14.7 | 15.7 | 9.1× | 15.0 | 132.1 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 6.4 | 6.3 | 6.5 | — | 6.2 | 132.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 15.0 | 14.5 | 15.5 | 2.3× | 14.8 | 132.1 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 20.5 | 19.9 | 21.5 | 3.2× | 20.5 | 132.1 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 109 | 107 | 120 | — | 101 | 133.0 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 114 | 108 | 121 | 1.0× | 104 | 133.0 |
| python script | 66 | 0 | 66 | -72% | all files identical | 265 | 260 | 273 | 2.4× | 130 | 133.0 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 626 | 607 | 813 | 5.7× | 208 | 133.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 251 | 244 | 256 | 2.3× | 65.5 | 133.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 254 | 243 | 259 | 2.3× | 99.4 | 133.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 11.5 | 11.5 | 11.6 | — | 14.7 | 133.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 9.7 | 9.2 | 9.8 | 0.8× | 13.0 | 133.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 15.5 | 14.8 | 15.6 | — | 23.5 | 133.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 12.4 | 11.8 | 12.6 | 0.8× | 15.6 | 133.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 4.0 | 4.1 | — | 5.8 | 133.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.1 | 2.2 | 0.5× | 2.3 | 133.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 20.8 | 20.8 | 21.0 | — | 20.6 | 133.1 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 14.2 | 13.9 | 14.3 | — | 13.9 | 133.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.9 | 15.4 | 16.4 | — | 18.0 | 133.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 15.6 | 15.3 | 15.6 | — | 16.6 | 133.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 21.7 | 20.7 | 21.9 | — | 20.6 | 133.1 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 14.3 | 14.0 | 14.4 | — | 14.0 | 133.1 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 16.0 | 15.7 | 16.4 | — | 18.3 | 133.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 16.0 | 15.4 | 16.1 | — | 17.0 | 133.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 55919?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.1 | 3.0 | 3.4 | — | 3.0 | 133.1 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 6.2 | 6.0 | 6.4 | — | 6.0 | 133.1 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 17.8 | 17.5 | 18.3 | — | 7.4 | 133.1 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 15.1 | 13.2 | 16.3 | 0.9× | 9.7 | 133.1 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 32 | 41 | — | 200 OK | 2.1 | 1.9 | 2.2 | — | 2.0 | 133.1 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 50.6 | 49.4 | 50.8 | — | 50.8 | 133.1 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 38.4 | 37.6 | 39.2 | — | 42.4 | 133.1 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 3.9 | 133.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,024 | 1,024 | 1,024 | — | 23.3 | 133.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 764 | 763 | 765 | — | 63.3 | 133.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 861 | 861 | 862 | — | 60.1 | 133.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 763 | 761 | 764 | — | 61.9 | 133.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 136 | 178 | — | 4/4 PNGs | 645 | 626 | 755 | — | 1,050 | 224.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,717 | 1,639 | 1,718 | — | 2,797 | 216.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 464 | 450 | 477 | — | 872 | 223.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 855 | 852 | 859 | — | 1,292 | 213.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
