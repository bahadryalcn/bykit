# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.6 | 1.6 |
| rg --version | 1.2 | 1.1 |
| git --version | 1.4 | 1.3 |
| python -c pass | 9.1 | 8.7 |
| node -e 0 | 22.7 | 20.9 |
| bash -c : | 1.7 | 1.6 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 20.8 | 18.6 | 21.7 | — | 15.9 | 121.7 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 19.9 | 17.4 | 20.2 | 1.0× | 14.7 | 121.7 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 75.4 | 70.8 | 76.9 | — | 72.2 | 121.7 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 203 | 193 | 205 | — | 202 | 121.7 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.2 | 3.0 | 3.3 | — | 2.4 | 121.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 26.7 | 25.6 | 27.1 | — | 26.1 | 121.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 15.1 | 14.0 | 15.4 | 4.8× | 14.3 | 121.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.2 | 3.1 | 3.2 | — | 2.5 | 121.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.4 | 19.5 | 20.9 | — | 20.0 | 121.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 31.7 | 30.7 | 33.6 | 10.0× | 31.7 | 121.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 13.7 | 13.4 | 14.8 | 4.3× | 13.4 | 121.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.4 | 3.3 | 5.7 | — | 5.2 | 122.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.5 | 3.2 | 7.2 | — | 4.3 | 122.5 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.0 | 4.8 | 8.3 | 1.7× | 6.7 | 122.5 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 3.0 | 2.7 | 7.0 | 0.9× | 5.8 | 122.5 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 3.9 | 3.7 | 6.0 | — | 3.4 | 122.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.6 | 3.5 | 5.8 | 1.0× | 3.4 | 122.5 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.4 | 2.3 | 3.4 | — | 2.3 | 122.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.4 | 2.3 | 2.5 | — | 2.2 | 122.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.3 | 2.2 | 2.4 | — | 2.2 | 122.5 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.3 | 2.3 | 2.4 | — | 1.2 | 122.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.3 | 2.2 | 2.3 | — | 2.2 | 122.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 2.7 | 2.4 | 2.8 | — | 2.5 | 122.5 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.6 | 2.4 | 2.6 | 1.0× | 2.4 | 122.5 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.5 | 2.4 | 2.6 | 0.9× | 2.3 | 122.5 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 2.4 | 2.3 | 2.4 | 0.9× | 1.2 | 122.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 13.4 | 13.2 | 13.5 | 5.0× | 13.2 | 122.5 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.9 | 2.0 | — | 1.7 | 122.5 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 3.2 | 2.1 | 3.3 | 1.6× | 2.0 | 122.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.5 | 14.2 | 14.9 | 7.3× | 14.3 | 122.5 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 23.2 | 22.9 | 23.9 | 11.7× | 23.9 | 122.5 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.1 | 1.9 | 2.1 | — | 1.8 | 122.5 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 14.9 | 14.3 | 15.0 | 7.2× | 14.7 | 122.5 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 23.6 | 22.5 | 24.8 | 11.3× | 24.4 | 122.5 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.5 | 4.3 | 9.5 | — | 4.3 | 122.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 18.1 | 16.5 | 18.2 | 4.1× | 16.6 | 122.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 24.2 | 22.5 | 25.6 | 5.4× | 23.5 | 122.5 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 2.2 | 1.9 | 2.3 | — | 1.9 | 122.5 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.8 | 1.6 | 1.9 | 0.8× | 1.6 | 122.5 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 13.2 | 12.5 | 13.4 | 5.9× | 13.0 | 122.5 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 2.2 | 1.9 | 2.2 | — | 1.9 | 122.5 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.4 | 3.2 | 3.6 | 1.6× | 3.0 | 122.5 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 12.8 | 12.6 | 13.2 | 5.9× | 12.7 | 122.5 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 11.7 | 11.5 | 12.2 | — | 9.6 | 123.1 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 11.8 | 11.4 | 11.9 | 1.0× | 9.3 | 123.1 |
| python script | 66 | 0 | 66 | +230% | all files identical | 27.8 | 27.0 | 29.3 | 2.4× | 23.6 | 123.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 47.0 | 43.1 | 49.9 | 4.0× | 31.4 | 123.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 13.2 | 12.1 | 13.3 | 1.1× | 9.5 | 123.1 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 16.8 | 15.5 | 17.0 | 1.4× | 12.8 | 123.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.4 | 3.3 | 3.7 | — | 3.4 | 123.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.4 | 3.3 | 3.6 | 1.0× | 3.3 | 123.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.1 | 2.0 | 2.4 | 0.6× | 1.9 | 123.1 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 3.8 | 3.7 | 4.0 | — | 5.2 | 123.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.3 | 2.3 | 2.3 | 0.6× | 2.2 | 123.1 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.0 | 3.0 | 3.0 | — | 3.0 | 123.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 3.0 | 3.0 | 1.0× | 2.9 | 123.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.5 | 1.5 | 1.5 | 0.5× | 1.3 | 123.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 12.5 | 12.4 | 13.5 | — | 12.2 | 123.1 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.4 | 8.3 | 8.7 | — | 8.2 | 123.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 10.6 | 10.3 | 10.7 | — | 12.6 | 123.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 10.0 | 9.9 | 10.5 | — | 11.1 | 123.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 14.0 | 12.5 | 14.2 | — | 13.2 | 123.1 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 8.8 | 8.6 | 9.9 | — | 9.0 | 123.1 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 10.9 | 10.4 | 11.3 | — | 13.2 | 123.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 10.7 | 10.1 | 12.3 | — | 12.2 | 123.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.7s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 16.8 | 16.2 | 17.0 | — | 36.1 | 129.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.8 | 12.5 | 13.4 | — | 32.4 | 129.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.5 | 15.2 | 16.9 | 1.3× | 42.8 | 129.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 31.4 | 30.7 | 32.0 | 2.5× | 55.0 | 129.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 48.8 | 48.0 | 49.2 | — | 47.5 | 129.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 45.8 | 45.2 | 46.2 | 3.6× | 44.7 | 129.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 4.0 | 3.9 | 4.1 | — | 3.8 | 132.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.0 | 3.9 | 4.0 | — | 3.8 | 132.4 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.8 | 2.7 | 2.9 | — | 2.6 | 132.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.3 | 3.4 | — | 2.2 | 132.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.8 | 2.7 | 2.9 | — | 2.6 | 132.4 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 4.2 | 4.0 | 4.3 | — | 3.9 | 132.4 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 4.0 | 4.0 | 4.2 | 1.0× | 3.8 | 132.4 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 4.0 | 4.0 | 4.2 | 1.0× | 4.0 | 132.4 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.9 | 1.9 | 2.0 | 0.5× | 1.7 | 132.4 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 16.2 | 15.5 | 16.6 | 3.8× | 15.8 | 132.4 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 2.0 | 2.2 | — | 1.8 | 132.4 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.4 | 2.3 | 3.2 | 1.2× | 2.1 | 132.4 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.8 | 14.4 | 16.8 | 7.3× | 15.3 | 132.4 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 24.5 | 23.8 | 24.9 | 12.0× | 24.9 | 132.4 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.5 | 4.3 | 4.9 | — | 4.4 | 132.4 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 18.1 | 17.0 | 18.7 | 4.1× | 18.0 | 132.4 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 28.9 | 26.8 | 32.7 | 6.5× | 29.6 | 132.4 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 9.7 | 9.3 | 14.8 | — | 10.1 | 132.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 28.2 | 27.4 | 28.9 | 2.9× | 26.9 | 132.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 37.4 | 36.0 | 38.1 | 3.8× | 37.4 | 132.4 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 2.5 | 2.2 | 2.5 | — | 2.3 | 132.4 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 2.1 | 1.9 | 2.2 | 0.8× | 1.8 | 132.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 14.7 | 14.2 | 14.9 | 5.9× | 14.3 | 132.4 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 7.3 | 7.0 | 7.4 | — | 7.0 | 132.4 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 13.0 | 12.4 | 13.2 | 1.8× | 12.5 | 132.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 17.8 | 17.3 | 18.0 | 2.4× | 17.6 | 132.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 137 | 94.1 | 174 | — | 111 | 133.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 140 | 89.1 | 141 | 1.0× | 111 | 133.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 210 | 183 | 215 | 1.5× | 117 | 133.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 501 | 459 | 1,292 | 3.6× | 181 | 133.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 168 | 154 | 178 | 1.2× | 81.7 | 133.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 164 | 154 | 216 | 1.2× | 105 | 133.5 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 13.5 | 12.2 | 14.0 | — | 17.5 | 133.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 13.3 | 12.8 | 13.5 | 1.0× | 17.3 | 133.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 11.8 | 11.6 | 12.1 | 0.9× | 16.0 | 133.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 17.0 | 16.1 | 18.5 | — | 27.0 | 133.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 14.3 | 13.9 | 14.7 | 0.8× | 18.6 | 133.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.6 | 3.6 | 3.7 | — | 4.2 | 133.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.7 | 3.6 | 3.8 | 1.0× | 4.3 | 133.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.1 | 2.1 | 2.1 | 0.6× | 2.2 | 133.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 16.5 | 16.3 | 16.9 | — | 16.0 | 133.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.4 | 10.1 | 10.8 | — | 10.3 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.3 | 11.7 | 12.8 | — | 14.6 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 12.5 | 11.7 | 12.8 | — | 13.7 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 16.5 | 16.3 | 16.6 | — | 15.8 | 133.5 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 10.5 | 10.2 | 10.7 | — | 10.3 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 12.4 | 12.0 | 12.6 | — | 14.6 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 11.8 | 11.6 | 11.9 | — | 13.1 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 39471?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.6 | 3.4 | 3.6 | — | 3.4 | 133.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 11.9 | 8.3 | 12.9 | — | 8.1 | 133.5 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.4 | 18.2 | 18.5 | — | 8.0 | 133.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 24.0 | 16.7 | 25.5 | 1.3× | 11.4 | 133.5 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | — | 200 OK | 2.0 | 1.9 | 2.1 | — | 2.0 | 133.5 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 35.2 | 34.6 | 35.6 | — | 36.9 | 133.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 25.4 | 23.8 | 26.1 | — | 29.3 | 133.5 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 730 | 730 | 755 | — | 4.3 | 133.5 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,023 | 1,023 | 1,023 | — | 22.5 | 133.5 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 763 | 762 | 764 | — | 62.6 | 133.5 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 844 | 844 | 846 | — | 43.7 | 133.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 747 | 744 | 748 | — | 45.2 | 133.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 554 | 515 | 635 | — | 810 | 221.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,452 | 1,414 | 1,470 | — | 2,393 | 215.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 371 | 344 | 397 | — | 668 | 218.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 664 | 654 | 687 | — | 1,067 | 211.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
