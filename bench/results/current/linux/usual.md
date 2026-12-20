# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.5 | 1.3 |
| rg --version | 1.0 | 0.9 |
| git --version | 1.2 | 1.1 |
| python -c pass | 10.5 | 10.2 |
| node -e 0 | 25.6 | 24.7 |
| bash -c : | 1.4 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 17.5 | 16.4 | 18.3 | — | 12.9 | 121.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 17.0 | 16.3 | 17.1 | 1.0× | 12.6 | 121.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 85.4 | 83.8 | 86.8 | — | 82.4 | 121.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 237 | 230 | 241 | — | 237 | 121.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.8 | 2.6 | 2.9 | — | 2.1 | 121.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 34.1 | 34.0 | 34.2 | — | 33.6 | 121.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 17.6 | 17.3 | 18.0 | 6.2× | 17.4 | 121.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.0 | 2.9 | 3.1 | — | 2.3 | 121.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 27.6 | 27.1 | 27.9 | — | 27.2 | 121.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 43.8 | 42.8 | 45.2 | 14.6× | 43.5 | 121.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 18.0 | 17.5 | 18.5 | 6.0× | 17.6 | 121.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.9 | 2.8 | 3.0 | — | 3.3 | 122.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.8 | 2.7 | 2.8 | — | 2.6 | 122.3 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.0 | 4.8 | 5.1 | 1.8× | 5.0 | 122.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.5 | 2.4 | 2.7 | 0.9× | 3.6 | 122.3 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 3.3 | 3.2 | 3.3 | — | 2.0 | 122.3 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.1 | 3.1 | 3.1 | 1.1× | 1.9 | 122.3 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.7 | 2.7 | 2.8 | — | 2.5 | 122.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.6 | 2.6 | 2.8 | — | 2.5 | 122.3 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.1 | 2.0 | 2.1 | — | 2.0 | 122.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.4 | 2.3 | 2.5 | — | 1.2 | 122.3 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.7 | 2.6 | 2.7 | — | 2.5 | 122.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 3.1 | 2.9 | 3.2 | — | 2.8 | 122.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.8 | 2.8 | 3.1 | 0.9× | 2.7 | 122.3 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.9 | 2.8 | 3.1 | 0.9× | 2.6 | 122.3 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 1.4 | 1.3 | 1.6 | 0.4× | 1.1 | 122.3 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 17.8 | 17.0 | 18.1 | 5.7× | 17.4 | 122.3 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.7 | 2.0 | — | 1.6 | 122.3 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.4 | 2.1 | 2.5 | 1.3× | 2.1 | 122.3 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.9 | 18.3 | 19.2 | 10.0× | 18.6 | 122.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 29.8 | 28.2 | 30.2 | 15.8× | 29.9 | 122.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.0 | 1.9 | 2.1 | — | 1.7 | 122.3 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 19.2 | 19.0 | 19.8 | 9.6× | 19.6 | 122.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 30.9 | 29.6 | 33.3 | 15.4× | 32.1 | 122.3 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.5 | 4.0 | 4.7 | — | 4.3 | 122.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 21.8 | 21.1 | 22.2 | 4.9× | 21.0 | 122.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 27.9 | 26.8 | 28.3 | 6.2× | 27.6 | 122.3 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 2.0 | 1.8 | 2.1 | — | 1.7 | 122.3 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.7 | 1.5 | 2.0 | 0.9× | 1.5 | 122.3 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 16.4 | 15.5 | 16.9 | 8.3× | 16.1 | 122.3 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.9 | 1.7 | 2.0 | — | 1.7 | 122.3 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.1 | 2.7 | 3.2 | 1.6× | 2.6 | 122.3 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 15.5 | 15.3 | 15.9 | 8.0× | 15.4 | 122.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 9.0 | 8.7 | 11.2 | — | 8.6 | 123.0 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 9.2 | 8.6 | 10.3 | 1.0× | 8.7 | 123.0 |
| python script | 66 | 0 | 66 | +230% | all files identical | 32.0 | 30.8 | 32.4 | 3.6× | 29.6 | 123.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 48.8 | 47.2 | 49.7 | 5.4× | 37.9 | 123.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 9.0 | 8.4 | 9.6 | 1.0× | 8.6 | 123.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 12.3 | 12.0 | 13.0 | 1.4× | 12.7 | 123.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.2 | 3.1 | 3.3 | — | 3.0 | 123.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.3 | 3.2 | 3.3 | 1.0× | 3.0 | 123.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.9 | 1.8 | 2.0 | 0.6× | 1.6 | 123.0 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 3.8 | 3.7 | 4.0 | — | 5.2 | 123.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.3 | 2.2 | 2.3 | 0.6× | 2.0 | 123.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.9 | 2.8 | 3.1 | — | 2.8 | 123.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 2.8 | 3.1 | 1.0× | 2.9 | 123.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.5 | 1.4 | 1.6 | 0.5× | 1.2 | 123.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 16.3 | 15.3 | 16.7 | — | 15.5 | 123.0 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.2 | 10.9 | 11.5 | — | 10.9 | 123.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.0 | 12.7 | 13.4 | — | 15.0 | 123.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 12.9 | 12.4 | 13.0 | — | 13.6 | 123.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 15.4 | 15.0 | 16.4 | — | 14.9 | 123.0 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 11.2 | 10.8 | 11.3 | — | 10.9 | 123.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.9 | 12.4 | 13.4 | — | 15.0 | 123.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 12.9 | 11.8 | 14.1 | — | 13.7 | 123.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 17.0 | 16.8 | 17.9 | — | 34.8 | 128.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.8 | 11.6 | 13.0 | — | 29.7 | 128.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.3 | 15.6 | 17.7 | 1.4× | 43.5 | 128.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 35.3 | 34.2 | 35.9 | 2.8× | 55.2 | 128.7 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 48.5 | 48.0 | 48.8 | — | 47.1 | 128.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 47.0 | 45.9 | 47.5 | 3.7× | 45.6 | 128.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 4.2 | 4.1 | 4.4 | — | 4.0 | 133.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.1 | 4.0 | 4.3 | — | 3.9 | 133.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.1 | 2.1 | 2.2 | — | 1.9 | 133.0 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.4 | 3.3 | 3.5 | — | 2.2 | 133.0 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.9 | 2.7 | 2.9 | — | 2.6 | 133.0 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 4.5 | 4.4 | 4.6 | — | 4.2 | 133.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 4.5 | 4.2 | 4.5 | 1.0× | 4.2 | 133.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 4.4 | 4.3 | 4.6 | 1.0× | 4.1 | 133.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.7 | 1.6 | 1.7 | 0.4× | 1.5 | 133.0 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 18.4 | 18.1 | 18.6 | 4.1× | 18.2 | 133.0 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.8 | 2.0 | — | 1.6 | 133.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.4 | 2.2 | 2.6 | 1.2× | 2.1 | 133.0 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 19.3 | 18.7 | 20.3 | 9.9× | 19.1 | 133.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 30.8 | 28.6 | 32.0 | 15.8× | 30.8 | 133.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 5.0 | 4.6 | 5.1 | — | 4.6 | 133.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 21.7 | 20.8 | 22.0 | 4.3× | 21.3 | 133.0 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 34.5 | 32.4 | 37.9 | 6.9× | 36.0 | 133.0 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.9 | 10.7 | 11.5 | — | 11.5 | 133.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.9 | 35.0 | 36.8 | 3.3× | 35.1 | 133.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.2 | 41.5 | 44.7 | 3.9× | 43.3 | 133.0 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 2.1 | 1.9 | 2.2 | — | 1.8 | 133.0 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.8 | 1.5 | 1.9 | 0.9× | 1.5 | 133.0 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 16.6 | 15.4 | 17.0 | 7.9× | 16.3 | 133.0 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 8.5 | 8.4 | 8.5 | — | 8.2 | 133.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 17.9 | 17.7 | 18.1 | 2.1× | 17.4 | 133.0 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 22.8 | 22.6 | 23.1 | 2.7× | 22.6 | 133.0 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 63.1 | 55.7 | 136 | — | 107 | 133.9 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 58.2 | 56.2 | 110 | 0.9× | 104 | 133.9 |
| python script | 66 | 0 | 66 | +214% | all files identical | 185 | 172 | 188 | 2.9× | 151 | 133.9 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 426 | 400 | 444 | 6.8× | 220 | 133.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 107 | 95.0 | 108 | 1.7× | 77.0 | 133.9 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 105 | 97.2 | 107 | 1.7× | 114 | 133.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.6 | 7.8 | 9.1 | — | 12.6 | 133.9 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 8.8 | 7.8 | 9.0 | 1.0× | 12.0 | 133.9 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 7.2 | 6.3 | 7.4 | 0.8× | 10.6 | 133.9 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 13.1 | 12.1 | 13.7 | — | 22.5 | 133.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.8 | 9.6 | 10.1 | 0.7× | 13.8 | 133.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 3.8 | 4.1 | — | 4.7 | 133.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.9 | 3.8 | 4.0 | 1.0× | 4.6 | 133.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.3 | 2.2 | 2.3 | 0.6× | 2.4 | 133.9 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 23.1 | 23.0 | 23.3 | — | 22.4 | 133.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.0 | 14.4 | 15.1 | — | 14.5 | 133.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 16.9 | 16.3 | 17.0 | — | 18.8 | 133.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 16.4 | 16.1 | 16.7 | — | 17.6 | 133.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 24.3 | 22.9 | 24.7 | — | 23.2 | 133.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 15.8 | 14.9 | 16.3 | — | 15.2 | 133.9 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 17.8 | 16.7 | 18.0 | — | 19.9 | 133.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 17.4 | 16.4 | 18.1 | — | 18.8 | 133.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 39297?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.5 | 4.2 | 4.7 | — | 4.2 | 133.9 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 7.7 | 7.0 | 8.0 | — | 7.2 | 133.9 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 19.8 | 19.6 | 19.9 | — | 9.2 | 133.9 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 13.6 | 12.4 | 14.6 | 0.7× | 10.3 | 133.9 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | — | 200 OK | 2.1 | 2.1 | 2.2 | — | 2.0 | 133.9 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 52.3 | 51.5 | 53.9 | — | 53.4 | 133.9 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 37.1 | 35.4 | 42.8 | — | 42.8 | 133.9 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 756 | 756 | — | 5.3 | 133.9 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,026 | 1,025 | 1,026 | — | 25.1 | 133.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 769 | 768 | 770 | — | 68.9 | 133.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 864 | 862 | 865 | — | 62.5 | 133.9 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 765 | 762 | 767 | — | 63.8 | 133.9 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 745 | 632 | 757 | — | 1,114 | 220.5 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,776 | 1,742 | 1,793 | — | 3,038 | 214.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 457 | 450 | 471 | — | 904 | 219.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 915 | 883 | 920 | — | 1,378 | 210.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
