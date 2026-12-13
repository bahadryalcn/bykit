# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.4 | 1.4 |
| rg --version | 1.0 | 0.9 |
| git --version | 1.2 | 1.1 |
| python -c pass | 10.0 | 9.7 |
| node -e 0 | 19.7 | 19.3 |
| bash -c : | 1.4 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 18.6 | 18.2 | 18.9 | — | 13.8 | 120.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 18.6 | 17.6 | 18.7 | 1.0× | 13.4 | 120.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 82.1 | 81.3 | 82.3 | — | 79.0 | 120.2 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 198 | 195 | 199 | — | 198 | 120.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.5 | 2.5 | 2.7 | — | 2.0 | 120.4 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 31.8 | 31.5 | 32.0 | — | 31.4 | 120.4 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 16.2 | 15.8 | 16.3 | 6.4× | 15.8 | 120.4 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.8 | 2.8 | 2.9 | — | 2.2 | 120.4 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 25.0 | 24.7 | 25.5 | — | 24.8 | 120.4 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 38.8 | 37.3 | 39.1 | 13.7× | 38.2 | 120.4 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 16.3 | 15.7 | 16.5 | 5.7× | 15.9 | 120.4 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.2 | 3.1 | 3.2 | — | 4.4 | 120.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.5 | 3.4 | 3.6 | — | 3.3 | 120.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 4.8 | 4.7 | 5.8 | 1.4× | 5.3 | 120.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.5 | 2.4 | 2.7 | 0.7× | 3.9 | 120.9 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 3.8 | 3.8 | 3.8 | — | 2.7 | 120.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.8 | 2.8 | 3.8 | 1.1× | 2.6 | 120.9 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 8.0 | 7.8 | 8.1 | — | 7.8 | 120.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.9 | 7.8 | 8.0 | — | 7.7 | 120.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.2 | 2.2 | 2.3 | — | 2.1 | 120.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.4 | 2.4 | 2.4 | — | 1.3 | 120.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.4 | 2.3 | 2.4 | — | 2.2 | 120.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 8.0 | 7.8 | 8.1 | — | 7.8 | 120.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | -12% | 8/8 runs | 8.0 | 7.8 | 8.1 | 1.0× | 7.8 | 120.9 |
| sed -n method | 19 | 398 | 417 | -11% | 9/9 runs | 1.3 | 1.2 | 1.4 | 0.2× | 1.1 | 120.9 |
| python script | 60 | 398 | 458 | -3% | 9/9 runs | 15.8 | 15.4 | 15.8 | 2.0× | 15.5 | 120.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.8 | — | 1.6 | 120.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.1 | 2.5 | 1.3× | 2.1 | 120.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 17.6 | 17.0 | 17.6 | 9.8× | 17.2 | 120.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 24.2 | 23.8 | 25.2 | 13.5× | 24.7 | 120.9 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.9 | 1.7 | 2.1 | — | 1.7 | 120.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 17.5 | 16.9 | 17.8 | 9.0× | 17.3 | 120.9 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 25.5 | 24.7 | 26.2 | 13.1× | 26.1 | 120.9 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.6 | 4.4 | 4.6 | — | 4.3 | 120.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 20.5 | 20.2 | 21.0 | 4.5× | 19.4 | 120.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 23.6 | 22.6 | 24.9 | 5.1× | 23.2 | 120.9 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 1.7 | 1.6 | 1.8 | — | 1.5 | 120.9 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.8× | 1.3 | 120.9 |
| python script | 55 | 124 | 179 | +41% | 9/9 runs | 14.7 | 14.4 | 15.1 | 8.5× | 14.6 | 120.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.7 | 1.6 | 1.8 | — | 1.5 | 120.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.8 | 2.7 | 2.8 | 1.6× | 2.4 | 120.9 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 14.4 | 14.0 | 14.5 | 8.3× | 14.2 | 120.9 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 12.3 | 11.6 | 18.3 | — | 10.3 | 121.5 |
| bykit replace --apply --quiet | 12 | 10 | 22 | -90% | all files identical | 12.9 | 11.9 | 13.5 | 1.0× | 10.1 | 121.5 |
| python script | 66 | 0 | 66 | -71% | all files identical | 32.7 | 31.5 | 33.5 | 2.7× | 28.3 | 121.5 |
| python script (temp + fsync) | 93 | 0 | 93 | -59% | all files identical | 48.9 | 47.0 | 49.7 | 4.0× | 35.3 | 121.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -91% | all files identical | 13.1 | 12.7 | 13.2 | 1.1× | 9.8 | 121.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -91% | all files identical | 15.2 | 15.0 | 15.7 | 1.2× | 13.3 | 121.5 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.8 | 3.8 | 3.9 | — | 3.3 | 121.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.2 | 2.2 | 2.2 | 0.6× | 2.0 | 121.5 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.0 | 4.9 | 5.0 | — | 5.7 | 121.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.7 | 2.6 | 2.7 | 0.5× | 2.5 | 121.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 3.9 | 4.0 | — | 4.4 | 121.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.6 | 1.6 | 0.4× | 1.4 | 121.5 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 14.7 | 14.4 | 14.8 | — | 13.9 | 121.5 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.5 | 10.3 | 10.6 | — | 10.3 | 121.5 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.1 | 11.8 | 12.4 | — | 14.4 | 121.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 11.8 | 11.6 | 12.0 | — | 12.8 | 121.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 130 | 138 | — | 100% | 14.5 | 14.4 | 14.5 | — | 13.6 | 121.5 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 10.3 | 10.2 | 10.5 | — | 10.1 | 121.5 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 11.9 | 11.8 | 12.1 | — | 14.1 | 121.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 11.6 | 11.5 | 11.7 | — | 12.6 | 121.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 19.1 | 18.7 | 19.8 | — | 44.5 | 128.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 15.3 | 14.4 | 15.4 | — | 40.2 | 128.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.2 | 15.8 | 17.4 | 1.1× | 46.8 | 128.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 34.3 | 33.0 | 34.5 | 2.2× | 58.6 | 128.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 55.2 | 54.7 | 55.7 | — | 54.1 | 128.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 52.6 | 51.9 | 53.1 | 3.4× | 51.4 | 128.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.4 | 10.2 | 10.4 | — | 10.1 | 131.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.3 | 10.2 | 10.4 | — | 10.2 | 131.9 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.3 | 2.2 | 2.4 | — | 2.1 | 131.9 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.2 | 3.3 | — | 2.1 | 131.9 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.4 | 2.4 | 2.5 | — | 2.3 | 131.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 10.4 | 10.2 | 10.7 | — | 10.3 | 131.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -16% | 8/8 runs | 10.4 | 10.2 | 10.5 | 1.0× | 10.2 | 131.9 |
| sed -n method | 19 | 424 | 443 | -16% | 9/9 runs | 1.6 | 1.6 | 1.6 | 0.2× | 1.4 | 131.9 |
| python script | 60 | 424 | 484 | -8% | 9/9 runs | 16.6 | 16.5 | 17.0 | 1.6× | 16.5 | 131.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.6 | 1.9 | — | 1.6 | 131.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.2 | 2.2 | 2.2 | 1.3× | 2.0 | 131.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 17.5 | 16.9 | 17.7 | 10.0× | 17.2 | 131.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 24.5 | 23.3 | 25.4 | 14.0× | 24.7 | 131.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.8 | 4.4 | 4.8 | — | 4.5 | 131.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 19.6 | 18.7 | 19.8 | 4.1× | 19.3 | 131.9 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 27.5 | 25.6 | 27.9 | 5.8× | 27.7 | 131.9 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.4 | 13.5 | 14.8 | — | 12.9 | 131.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 32.7 | 32.3 | 33.2 | 2.3× | 31.6 | 131.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 37.1 | 35.6 | 38.5 | 2.6× | 36.6 | 131.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 1.8 | 1.6 | 1.8 | — | 1.5 | 131.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.8× | 1.3 | 131.9 |
| python script | 55 | 140 | 195 | +36% | 9/9 runs | 14.5 | 14.3 | 14.7 | 8.3× | 14.3 | 131.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 9.0 | 8.7 | 9.3 | — | 8.8 | 131.9 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 17.9 | 17.7 | 18.2 | 2.0× | 17.6 | 131.9 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 21.8 | 21.5 | 22.1 | 2.4× | 21.7 | 131.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 138 | 134 | 200 | — | 129 | 132.8 |
| bykit replace --apply --quiet | 12 | 11 | 23 | -90% | all files identical | 135 | 132 | 174 | 1.0× | 128 | 132.8 |
| python script | 66 | 0 | 66 | -72% | all files identical | 248 | 244 | 251 | 1.8× | 164 | 132.8 |
| python script (temp + fsync) | 93 | 0 | 93 | -61% | all files identical | 491 | 472 | 496 | 3.6× | 225 | 132.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -92% | all files identical | 182 | 181 | 184 | 1.3× | 103 | 132.8 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -92% | all files identical | 174 | 172 | 177 | 1.3× | 132 | 132.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.3 | 8.1 | 8.3 | — | 11.7 | 132.9 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 6.1 | 5.5 | 6.2 | 0.7× | 10.2 | 132.9 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 11.9 | 11.6 | 12.9 | — | 22.8 | 132.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.5 | 9.3 | 9.8 | 0.8× | 13.7 | 132.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.1 | 4.0 | 4.1 | — | 6.1 | 132.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.3 | 2.3 | 2.4 | 0.6× | 2.4 | 132.9 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 20.3 | 19.0 | 20.3 | — | 19.3 | 132.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.3 | 13.2 | 13.4 | — | 13.0 | 132.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.0 | 14.5 | 15.1 | — | 17.3 | 132.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 14.6 | 14.2 | 14.7 | — | 16.0 | 132.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 19.2 | 19.0 | 20.2 | — | 19.0 | 132.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 13.4 | 13.3 | 13.4 | — | 13.2 | 132.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 14.7 | 14.3 | 14.9 | — | 17.0 | 132.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 14.6 | 14.5 | 14.8 | — | 16.0 | 132.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 33691?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.5 | 3.4 | 3.6 | — | 3.3 | 132.9 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 8.5 | 8.2 | 15.7 | — | 8.1 | 132.9 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.6 | 18.3 | 18.7 | — | 8.1 | 132.9 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 24.1 | 17.4 | 26.6 | 1.3× | 11.2 | 132.9 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 2.0 | 1.9 | 2.1 | — | 2.0 | 132.9 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 45.3 | 44.1 | 45.5 | — | 46.1 | 132.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 32.6 | 31.9 | 36.2 | — | 37.9 | 132.9 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 4.1 | 132.9 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,025 | 1,025 | 1,025 | — | 24.2 | 132.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 765 | 764 | 765 | — | 64.6 | 132.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 855 | 854 | 856 | — | 54.0 | 132.9 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 757 | 755 | 757 | — | 55.3 | 132.9 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 705 | 574 | 736 | — | 932 | 224.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,486 | 1,451 | 1,507 | — | 2,447 | 215.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 441 | 436 | 442 | — | 792 | 224.0 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 770 | 761 | 782 | — | 1,114 | 213.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
