# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.5 | 1.5 |
| rg --version | 1.1 | 1.0 |
| git --version | 1.3 | 1.3 |
| python -c pass | 10.3 | 10.0 |
| node -e 0 | 22.5 | 20.9 |
| bash -c : | 1.7 | 1.4 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 19.6 | 19.1 | 20.8 | — | 14.4 | 120.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 18.3 | 18.0 | 19.0 | 0.9× | 13.7 | 120.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 83.4 | 82.9 | 86.9 | — | 80.6 | 120.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 211 | 206 | 214 | — | 212 | 120.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.9 | 2.7 | 3.2 | — | 2.3 | 120.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.9 | 31.4 | 41.6 | — | 34.5 | 120.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 17.0 | 16.2 | 18.1 | 5.9× | 16.5 | 120.9 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.1 | 2.9 | 3.2 | — | 2.4 | 120.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 24.9 | 24.4 | 25.2 | — | 24.5 | 120.9 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 39.0 | 37.1 | 39.4 | 12.6× | 38.3 | 120.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 16.7 | 16.1 | 16.8 | 5.4× | 16.2 | 120.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.3 | 3.2 | 3.4 | — | 4.5 | 121.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.7 | 3.5 | 3.7 | — | 3.5 | 121.3 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.0 | 4.8 | 6.1 | 1.6× | 5.5 | 121.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.7 | 2.5 | 2.8 | 0.7× | 3.9 | 121.3 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 4.0 | 3.9 | 4.0 | — | 2.8 | 121.3 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.8 | 3.7 | 3.9 | 1.0× | 2.6 | 121.3 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 8.0 | 7.9 | 8.1 | — | 7.8 | 121.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.1 | 8.0 | 8.2 | — | 7.9 | 121.3 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.4 | 2.4 | 2.5 | — | 2.3 | 121.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.5 | 2.4 | 2.5 | — | 1.3 | 121.3 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.5 | 2.4 | 2.6 | — | 2.3 | 121.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 8.3 | 8.2 | 8.5 | — | 8.2 | 121.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 8.3 | 8.0 | 8.4 | 1.0× | 8.0 | 121.3 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.2× | 1.3 | 121.3 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 16.6 | 16.5 | 16.7 | 2.0× | 16.4 | 121.3 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.7 | 2.0 | — | 1.7 | 121.3 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.2 | 2.4 | 1.2× | 2.2 | 121.3 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.3 | 17.7 | 18.7 | 9.7× | 18.1 | 121.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 27.0 | 25.3 | 28.1 | 14.3× | 27.4 | 121.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.1 | 1.9 | 2.1 | — | 1.8 | 121.3 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 18.7 | 18.0 | 18.9 | 9.0× | 18.4 | 121.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 27.3 | 25.2 | 27.8 | 13.1× | 27.4 | 121.3 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.9 | 4.6 | 8.3 | — | 5.6 | 121.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 21.2 | 21.0 | 30.4 | 4.3× | 20.2 | 121.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 25.7 | 24.5 | 26.5 | 5.2× | 25.0 | 121.3 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 1.9 | 1.6 | 2.0 | — | 1.6 | 121.3 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 1.5 | 1.4 | 1.6 | 0.8× | 1.3 | 121.3 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 14.8 | 14.3 | 15.0 | 7.8× | 14.5 | 121.3 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.8 | 1.6 | 1.9 | — | 1.6 | 121.3 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.9 | 2.8 | 3.1 | 1.6× | 2.6 | 121.3 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 14.7 | 14.5 | 15.2 | 8.1× | 14.6 | 121.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 13.3 | 11.9 | 13.3 | — | 10.7 | 121.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 12.3 | 12.1 | 12.6 | 0.9× | 10.6 | 121.9 |
| python script | 66 | 0 | 66 | -71% | all files identical | 33.5 | 32.5 | 33.8 | 2.5× | 28.7 | 121.9 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 50.0 | 48.6 | 50.6 | 3.8× | 36.6 | 121.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 13.5 | 13.2 | 13.5 | 1.0× | 10.3 | 121.9 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 15.6 | 15.4 | 16.7 | 1.2× | 14.0 | 121.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.8 | 3.8 | 3.9 | — | 3.4 | 121.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.2 | 2.1 | 2.2 | 0.6× | 2.0 | 121.9 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.0 | 5.0 | 5.0 | — | 5.8 | 121.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.6 | 2.6 | 2.6 | 0.5× | 2.4 | 121.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 4.0 | 4.0 | — | 4.6 | 121.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.6 | 1.6 | 0.4× | 1.4 | 121.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 14.7 | 14.6 | 14.8 | — | 14.0 | 121.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.6 | 10.4 | 10.6 | — | 10.3 | 121.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.2 | 11.9 | 12.5 | — | 14.5 | 121.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 11.8 | 11.6 | 12.0 | — | 12.8 | 121.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 14.8 | 14.6 | 14.9 | — | 14.0 | 121.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 10.7 | 10.5 | 11.3 | — | 10.6 | 121.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.5 | 12.0 | 12.5 | — | 14.6 | 121.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 12.1 | 11.8 | 12.2 | — | 13.0 | 121.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 19.5 | 19.0 | 19.6 | — | 45.7 | 128.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 15.4 | 14.7 | 15.8 | — | 41.2 | 128.8 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.3 | 16.8 | 17.7 | 1.1× | 47.9 | 128.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 33.5 | 33.1 | 33.9 | 2.2× | 58.6 | 128.8 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 55.6 | 53.7 | 56.1 | — | 54.1 | 128.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 53.0 | 50.8 | 53.3 | 3.4× | 51.2 | 128.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.5 | 10.4 | 10.8 | — | 10.4 | 131.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.5 | 10.4 | 10.6 | — | 10.4 | 131.9 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.4 | 2.4 | 2.5 | — | 2.2 | 131.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.3 | 3.4 | — | 2.2 | 131.9 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.6 | 2.5 | 2.6 | — | 2.4 | 131.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 10.7 | 10.5 | 10.9 | — | 10.5 | 131.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 10.6 | 10.4 | 10.9 | 1.0× | 10.4 | 131.9 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 1.7 | 1.6 | 1.9 | 0.2× | 1.6 | 131.9 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 17.1 | 16.4 | 17.2 | 1.6× | 16.7 | 131.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.7 | 1.9 | — | 1.6 | 131.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.1 | 2.3 | 1.2× | 2.1 | 131.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 17.7 | 17.2 | 17.8 | 9.1× | 17.4 | 131.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 25.1 | 24.1 | 25.6 | 12.9× | 25.3 | 131.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.9 | 4.6 | 5.0 | — | 4.6 | 131.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 20.0 | 19.2 | 20.2 | 4.1× | 19.7 | 131.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 27.3 | 26.8 | 29.1 | 5.6× | 28.5 | 131.9 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 52.4 | 14.3 | 97.8 | — | 13.7 | 131.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 140 | 33.2 | 333 | 2.7× | 33.4 | 131.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 128 | 38.6 | 318 | 2.4× | 39.9 | 131.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 1.8 | 1.6 | 1.8 | — | 1.5 | 131.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.8× | 1.3 | 131.9 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 14.5 | 14.2 | 14.5 | 8.3× | 14.3 | 131.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 9.2 | 9.0 | 9.3 | — | 9.0 | 131.9 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 18.2 | 17.6 | 18.5 | 2.0× | 17.9 | 131.9 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 22.4 | 22.2 | 22.8 | 2.4× | 22.3 | 131.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 173 | 136 | 450 | — | 126 | 132.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 135 | 134 | 180 | 0.8× | 125 | 132.6 |
| python script | 66 | 0 | 66 | -72% | all files identical | 250 | 244 | 251 | 1.4× | 165 | 132.6 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 506 | 466 | 1,340 | 2.9× | 231 | 133.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 184 | 182 | 185 | 1.1× | 104 | 132.6 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 189 | 173 | 427 | 1.1× | 133 | 132.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 14.7 | 14.6 | 14.9 | — | 19.0 | 133.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.1 | 12.8 | 13.3 | 0.9× | 17.3 | 133.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 19.3 | 19.1 | 19.6 | — | 29.6 | 133.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 16.8 | 15.2 | 17.0 | 0.9× | 20.7 | 133.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 3.9 | 4.0 | — | 5.9 | 133.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.3 | 2.3 | 2.4 | 0.6× | 2.4 | 133.0 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 20.1 | 20.0 | 20.2 | — | 19.3 | 133.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.0 | 12.8 | 13.1 | — | 12.8 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.0 | 14.7 | 15.1 | — | 17.3 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 14.6 | 14.5 | 14.6 | — | 15.9 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 20.3 | 19.0 | 20.5 | — | 19.5 | 133.0 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 13.5 | 12.8 | 13.8 | — | 13.2 | 133.0 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.3 | 14.6 | 15.6 | — | 17.6 | 133.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 14.7 | 14.3 | 15.4 | — | 16.3 | 133.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 39005?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.6 | 3.5 | 3.6 | — | 3.4 | 133.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 14.7 | 8.3 | 15.6 | — | 8.2 | 133.0 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.9 | 18.5 | 19.0 | — | 8.4 | 133.0 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 14.7 | 14.0 | 17.3 | 0.8× | 11.7 | 133.0 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 2.2 | 2.1 | 2.2 | — | 2.2 | 133.0 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 45.8 | 44.6 | 46.3 | — | 47.1 | 133.0 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 33.6 | 31.8 | 33.8 | — | 37.6 | 133.0 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 4.5 | 133.0 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,026 | 1,026 | 1,026 | — | 25.3 | 133.0 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 770 | 768 | 771 | — | 69.1 | 133.0 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 857 | 855 | 857 | — | 55.5 | 133.0 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 758 | 757 | 758 | — | 56.3 | 133.0 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 720 | 574 | 744 | — | 970 | 231.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,533 | 1,478 | 1,575 | — | 2,488 | 219.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 456 | 426 | 457 | — | 804 | 230.9 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 799 | 781 | 800 | — | 1,198 | 219.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
