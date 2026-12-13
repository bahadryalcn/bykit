# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.23; commit: 24d7070; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.7 | 1.6 |
| rg --version | 1.2 | 1.1 |
| git --version | 1.4 | 1.4 |
| python -c pass | 11.5 | 11.1 |
| node -e 0 | 24.6 | 22.6 |
| bash -c : | 1.6 | 1.5 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 21.3 | 20.5 | 21.6 | — | 16.3 | 120.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 20.4 | 20.2 | 20.7 | 1.0× | 15.8 | 120.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 92.3 | 91.8 | 92.7 | — | 89.3 | 120.4 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 235 | 231 | 239 | — | 238 | 120.4 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.0 | 2.9 | 3.2 | — | 2.3 | 120.6 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 37.4 | 37.1 | 37.7 | — | 37.0 | 120.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 19.2 | 19.0 | 19.6 | 6.3× | 18.9 | 120.6 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.2 | 3.0 | 3.8 | — | 2.5 | 120.6 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 28.6 | 28.4 | 29.5 | — | 29.0 | 120.6 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 45.2 | 44.7 | 46.6 | 14.3× | 45.3 | 120.6 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 18.7 | 18.2 | 19.1 | 5.9× | 18.3 | 120.6 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.7 | 3.6 | 3.7 | — | 5.0 | 121.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.1 | 3.9 | 4.1 | — | 3.8 | 121.1 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.5 | 5.3 | 6.4 | 1.3× | 6.4 | 121.1 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 3.0 | 2.9 | 3.1 | 0.7× | 4.5 | 121.1 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 4.3 | 4.2 | 4.3 | — | 3.1 | 121.1 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 4.0 | 4.0 | 4.1 | 1.0× | 2.8 | 121.1 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 9.5 | 9.4 | 9.6 | — | 9.2 | 121.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.5 | 9.4 | 9.6 | — | 9.2 | 121.1 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.6 | 2.5 | 2.6 | — | 2.3 | 121.1 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.7 | 2.7 | 2.8 | — | 1.5 | 121.1 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.8 | 2.8 | 2.9 | — | 2.6 | 121.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 9.6 | 9.5 | 9.7 | — | 9.4 | 121.1 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 9.5 | 9.5 | 9.6 | 1.0× | 9.3 | 121.1 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.2× | 1.3 | 121.1 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 18.1 | 17.9 | 18.2 | 1.9× | 17.9 | 121.1 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 121.1 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.6 | 2.4 | 2.6 | 1.3× | 2.3 | 121.1 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 20.0 | 19.6 | 20.4 | 10.2× | 19.8 | 121.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 28.5 | 27.1 | 29.2 | 14.6× | 28.7 | 121.1 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.1 | 2.0 | 2.1 | — | 1.8 | 121.1 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 20.3 | 20.0 | 20.7 | 9.7× | 20.1 | 121.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 28.6 | 27.9 | 29.4 | 13.6× | 29.5 | 121.1 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.0 | 4.9 | 5.0 | — | 5.2 | 121.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 23.3 | 22.7 | 23.4 | 4.7× | 22.5 | 121.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 26.9 | 26.0 | 28.4 | 5.4× | 27.2 | 121.1 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 1.9 | 1.9 | 1.9 | — | 1.7 | 121.1 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 1.7 | 1.6 | 1.8 | 0.9× | 1.5 | 121.1 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 16.5 | 16.3 | 16.8 | 8.5× | 16.3 | 121.1 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 2.0 | 1.9 | 2.0 | — | 1.7 | 121.1 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.3 | 3.3 | 3.3 | 1.7× | 2.8 | 121.1 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 16.7 | 16.4 | 16.9 | 8.4× | 16.4 | 121.1 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 12.3 | 11.8 | 12.4 | — | 13.5 | 121.8 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 12.2 | 12.0 | 12.3 | 1.0× | 13.6 | 121.8 |
| python script | 66 | 0 | 66 | -71% | all files identical | 36.5 | 35.8 | 36.8 | 3.0× | 34.7 | 121.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 55.4 | 52.9 | 56.5 | 4.5× | 42.7 | 121.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 12.8 | 12.4 | 13.0 | 1.0× | 12.0 | 121.8 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 15.4 | 15.1 | 16.0 | 1.2× | 16.7 | 121.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.2 | 4.1 | 5.2 | — | 4.0 | 121.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.6 | 2.5 | 2.6 | 0.5× | 2.3 | 121.8 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.3 | 5.3 | 5.3 | — | 6.8 | 121.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.1 | 3.1 | 3.1 | 0.6× | 2.8 | 121.8 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.3 | 4.3 | 4.3 | — | 5.3 | 121.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.9 | 1.9 | 1.9 | 0.4× | 1.6 | 121.8 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 16.3 | 16.2 | 16.4 | — | 15.7 | 121.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.7 | 11.5 | 11.8 | — | 11.4 | 121.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.4 | 13.3 | 13.7 | — | 15.9 | 121.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 13.2 | 13.0 | 13.3 | — | 14.3 | 121.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 16.3 | 16.2 | 16.5 | — | 15.7 | 121.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 11.6 | 11.4 | 11.7 | — | 11.4 | 121.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.4 | 13.3 | 13.6 | — | 15.9 | 121.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 13.1 | 13.0 | 13.3 | — | 14.3 | 121.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.7s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 21.5 | 21.2 | 21.9 | — | 50.9 | 128.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 16.7 | 16.2 | 17.4 | — | 46.5 | 128.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.9 | 19.8 | 23.4 | 1.3× | 58.5 | 128.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 38.7 | 38.4 | 39.7 | 2.3× | 69.2 | 128.7 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 58.4 | 57.9 | 58.5 | — | 57.0 | 128.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 55.3 | 55.2 | 55.6 | 3.3× | 54.8 | 128.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 13.0 | 12.8 | 13.0 | — | 12.7 | 131.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.8 | 12.7 | 12.8 | — | 12.5 | 131.9 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.5 | 2.5 | 2.5 | — | 2.2 | 131.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.7 | 3.7 | 3.8 | — | 2.6 | 131.9 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.9 | 2.9 | 2.9 | — | 2.7 | 131.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 12.9 | 12.8 | 13.0 | — | 12.7 | 131.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 12.8 | 12.7 | 13.0 | 1.0× | 12.6 | 131.9 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 1.8 | 1.8 | 1.9 | 0.1× | 1.6 | 131.9 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 19.1 | 19.0 | 19.2 | 1.5× | 18.9 | 131.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.9 | 2.0 | — | 1.7 | 131.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.6 | 2.5 | 2.9 | 1.3× | 2.4 | 131.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 19.9 | 19.5 | 20.1 | 10.2× | 19.7 | 131.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 27.5 | 26.8 | 28.1 | 14.1× | 28.0 | 131.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 5.6 | 5.3 | 5.6 | — | 5.3 | 131.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 22.5 | 21.9 | 22.6 | 4.0× | 22.1 | 131.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 31.7 | 31.2 | 32.6 | 5.7× | 32.7 | 131.9 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.8 | 13.2 | 14.3 | — | 15.1 | 131.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 37.3 | 36.7 | 37.4 | 2.7× | 36.5 | 131.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.1 | 40.5 | 44.8 | 3.1× | 42.6 | 131.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 2.0 | 1.9 | 2.0 | — | 1.7 | 131.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 1.7 | 1.6 | 1.7 | 0.8× | 1.4 | 131.9 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 16.6 | 16.5 | 16.8 | 8.4× | 16.4 | 131.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 8.9 | 8.6 | 9.0 | — | 8.6 | 131.9 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 19.6 | 19.5 | 19.7 | 2.2× | 19.1 | 131.9 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 23.8 | 23.5 | 24.1 | 2.7× | 23.6 | 131.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 92.1 | 90.8 | 95.7 | — | 157 | 132.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 91.3 | 90.4 | 93.6 | 1.0× | 161 | 132.6 |
| python script | 66 | 0 | 66 | -72% | all files identical | 275 | 253 | 279 | 3.0× | 227 | 132.6 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 535 | 526 | 543 | 5.8× | 297 | 132.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 170 | 165 | 172 | 1.8× | 132 | 132.6 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 170 | 163 | 171 | 1.8× | 177 | 132.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 16.6 | 16.2 | 17.4 | — | 21.7 | 132.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 14.7 | 14.0 | 14.9 | 0.9× | 19.8 | 132.6 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 22.0 | 22.0 | 22.7 | — | 34.6 | 132.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 18.6 | 17.8 | 18.9 | 0.8× | 23.7 | 132.6 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.4 | 5.4 | 5.4 | — | 7.3 | 132.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.8 | 2.8 | 2.8 | 0.5× | 2.9 | 132.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 23.1 | 22.9 | 24.0 | — | 22.9 | 132.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.1 | 14.8 | 15.2 | — | 14.8 | 132.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.1 | 16.8 | 17.6 | — | 20.0 | 132.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 16.8 | 16.5 | 16.9 | — | 18.4 | 132.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 24.1 | 22.8 | 24.2 | — | 23.0 | 132.6 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 15.1 | 15.0 | 15.2 | — | 14.9 | 132.6 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.1 | 16.8 | 17.1 | — | 19.8 | 132.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 16.8 | 16.6 | 17.0 | — | 18.4 | 132.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 33687?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.1 | 4.0 | 4.1 | — | 3.8 | 132.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 10.0 | 9.5 | 16.7 | — | 9.5 | 132.6 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 19.5 | 19.4 | 19.6 | — | 9.1 | 132.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 17.9 | 15.0 | 18.6 | 0.9× | 12.8 | 132.6 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 2.2 | 2.2 | 2.3 | — | 2.2 | 132.6 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 54.0 | 53.6 | 54.4 | — | 55.0 | 132.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 39.4 | 38.0 | 40.1 | — | 44.1 | 132.6 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 755 | 756 | — | 4.2 | 132.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,027 | 1,027 | 1,027 | — | 26.5 | 132.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 766 | 765 | 767 | — | 66.5 | 132.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 865 | 864 | 865 | — | 66.6 | 132.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 765 | 765 | 766 | — | 64.2 | 132.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 675 | 653 | 739 | — | 1,122 | 225.2 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,797 | 1,767 | 1,800 | — | 2,968 | 217.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 498 | 482 | 498 | — | 944 | 222.8 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 936 | 927 | 945 | — | 1,425 | 213.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
