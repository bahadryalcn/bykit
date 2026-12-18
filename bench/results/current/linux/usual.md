# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.9 | 1.8 |
| rg --version | 1.3 | 1.2 |
| git --version | 1.6 | 1.5 |
| python -c pass | 12.0 | 11.6 |
| node -e 0 | 28.3 | 26.2 |
| bash -c : | 2.0 | 1.6 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 22.8 | 21.9 | 22.9 | — | 17.4 | 121.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 22.0 | 21.1 | 22.7 | 1.0× | 16.9 | 121.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 99.8 | 96.1 | 101 | — | 95.2 | 121.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 266 | 260 | 269 | — | 265 | 121.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.4 | 3.0 | 3.7 | — | 2.6 | 121.7 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 38.5 | 38.0 | 38.6 | — | 37.9 | 121.7 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 19.6 | 19.2 | 19.9 | 5.8× | 19.2 | 121.7 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.7 | 3.5 | 3.8 | — | 2.9 | 121.7 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 30.8 | 29.9 | 31.6 | — | 30.3 | 121.7 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 48.3 | 47.1 | 48.6 | 13.2× | 47.7 | 121.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 19.9 | 19.6 | 20.2 | 5.4× | 19.5 | 121.7 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.2 | 4.1 | 4.4 | — | 5.1 | 122.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.2 | 4.1 | 4.5 | — | 4.0 | 122.2 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.5 | 6.0 | 6.5 | 1.5× | 7.5 | 122.2 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 3.6 | 3.3 | 3.8 | 0.9× | 5.2 | 122.2 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 4.7 | 4.6 | 4.8 | — | 3.5 | 122.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 4.3 | 4.3 | 4.6 | 1.0× | 3.2 | 122.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 3.4 | 3.2 | 3.7 | — | 3.1 | 122.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.4 | 3.2 | 3.4 | — | 3.0 | 122.2 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.9 | 2.7 | 2.9 | — | 2.6 | 122.2 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.8 | 2.8 | 2.8 | — | 1.6 | 122.2 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 3.2 | 3.1 | 3.4 | — | 2.9 | 122.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 3.9 | 3.4 | 3.9 | — | 3.4 | 122.2 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 3.4 | 3.3 | 3.6 | 0.9× | 3.1 | 122.2 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 3.4 | 3.1 | 3.5 | 0.9× | 3.0 | 122.2 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 1.7 | 1.6 | 1.8 | 0.4× | 1.4 | 122.2 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 19.4 | 18.8 | 19.6 | 5.0× | 19.0 | 122.2 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.3 | 1.9 | 2.4 | — | 1.9 | 122.2 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 3.0 | 2.7 | 3.1 | 1.3× | 2.7 | 122.2 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 21.2 | 20.4 | 21.3 | 9.2× | 20.7 | 122.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 32.0 | 30.8 | 33.6 | 13.9× | 32.8 | 122.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.4 | 2.3 | 2.5 | — | 2.1 | 122.2 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 21.3 | 21.0 | 21.7 | 8.7× | 21.1 | 122.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 32.6 | 31.4 | 33.6 | 13.4× | 33.4 | 122.2 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 5.3 | 5.1 | 5.3 | — | 5.7 | 122.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.3 | 24.1 | 25.6 | 4.8× | 24.2 | 122.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 31.9 | 30.7 | 32.2 | 6.1× | 31.6 | 122.2 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 2.4 | 2.2 | 2.5 | — | 2.0 | 122.2 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 2.1 | 1.9 | 2.2 | 0.9× | 1.7 | 122.2 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 18.3 | 17.8 | 18.5 | 7.6× | 18.1 | 122.2 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 2.4 | 2.1 | 2.5 | — | 2.0 | 122.2 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.9 | 3.6 | 4.0 | 1.6× | 3.2 | 122.2 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 18.0 | 17.3 | 18.5 | 7.5× | 17.7 | 122.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 13.4 | 13.0 | 14.7 | — | 15.1 | 122.8 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 13.9 | 12.8 | 14.5 | 1.0× | 14.3 | 122.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 39.5 | 37.3 | 44.2 | 3.0× | 37.9 | 122.8 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 60.1 | 58.9 | 62.1 | 4.5× | 47.2 | 122.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 14.8 | 13.9 | 15.0 | 1.1× | 13.6 | 122.8 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 18.0 | 16.7 | 18.6 | 1.3× | 18.9 | 122.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 4.9 | 4.6 | 5.0 | — | 4.6 | 122.8 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 4.8 | 4.6 | 4.9 | 1.0× | 4.5 | 122.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.9 | 2.8 | 2.9 | 0.6× | 2.5 | 122.8 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.7 | 5.5 | 5.8 | — | 7.7 | 122.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.5 | 3.4 | 3.5 | 0.6× | 3.0 | 122.8 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.1 | 3.9 | 4.3 | — | 4.0 | 122.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 3.9 | 4.3 | 1.0× | 4.0 | 122.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.1 | 2.0 | 2.3 | 0.5× | 1.8 | 122.8 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 18.7 | 17.3 | 18.8 | — | 17.6 | 122.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.5 | 12.0 | 12.5 | — | 12.0 | 122.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 14.9 | 14.6 | 15.2 | — | 17.5 | 122.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 14.3 | 13.7 | 14.5 | — | 15.5 | 122.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 18.8 | 17.4 | 18.8 | — | 17.8 | 122.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 12.6 | 12.1 | 12.8 | — | 12.3 | 122.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 15.0 | 14.6 | 15.3 | — | 17.5 | 122.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 14.9 | 14.2 | 15.1 | — | 16.3 | 122.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 22.6 | 21.6 | 23.3 | — | 50.0 | 129.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 15.9 | 15.4 | 16.1 | — | 43.5 | 129.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.9 | 20.9 | 22.5 | 1.4× | 63.1 | 129.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 43.0 | 41.1 | 43.6 | 2.7× | 73.2 | 129.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 62.7 | 61.5 | 63.5 | — | 61.8 | 129.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 58.8 | 58.4 | 59.3 | 3.7× | 58.0 | 129.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 5.8 | 5.6 | 6.0 | — | 5.5 | 132.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.5 | 5.3 | 5.9 | — | 5.2 | 132.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 3.3 | 3.2 | 3.4 | — | 2.9 | 132.5 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 4.3 | 4.2 | 4.3 | — | 3.0 | 132.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 3.7 | 3.5 | 3.9 | — | 3.3 | 132.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 5.9 | 5.6 | 6.1 | — | 5.5 | 132.5 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 5.6 | 5.4 | 5.9 | 0.9× | 5.2 | 132.5 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 5.5 | 5.4 | 5.7 | 0.9× | 5.2 | 132.5 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 2.4 | 2.3 | 2.4 | 0.4× | 2.0 | 132.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 21.0 | 20.8 | 21.4 | 3.6× | 20.7 | 132.5 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.5 | 2.3 | 2.5 | — | 2.1 | 132.5 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 3.2 | 3.0 | 3.2 | 1.3× | 2.8 | 132.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 22.4 | 20.9 | 22.7 | 9.1× | 21.9 | 132.5 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 33.4 | 31.9 | 35.0 | 13.6× | 34.0 | 132.5 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 6.2 | 6.1 | 6.6 | — | 5.9 | 132.5 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 24.9 | 24.4 | 25.9 | 4.0× | 24.7 | 132.5 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 37.2 | 36.0 | 37.5 | 6.0× | 37.9 | 132.5 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.8 | 13.3 | 14.0 | — | 14.6 | 132.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.4 | 40.7 | 41.6 | 3.0× | 40.4 | 132.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 48.8 | 47.8 | 49.3 | 3.5× | 49.2 | 132.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 2.7 | 2.3 | 2.8 | — | 2.3 | 132.5 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 2.2 | 2.0 | 2.4 | 0.8× | 1.9 | 132.5 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 19.6 | 19.0 | 19.7 | 7.3× | 19.1 | 132.5 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 10.3 | 10.0 | 10.5 | — | 9.9 | 132.5 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 22.7 | 22.0 | 23.7 | 2.2× | 22.3 | 132.5 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 26.0 | 25.7 | 27.1 | 2.5× | 25.9 | 132.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 90.8 | 87.5 | 101 | — | 158 | 133.5 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 88.9 | 85.9 | 93.1 | 1.0× | 161 | 133.5 |
| python script | 66 | 0 | 66 | +214% | all files identical | 282 | 264 | 290 | 3.1× | 238 | 133.5 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 552 | 539 | 567 | 6.1× | 320 | 133.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 184 | 179 | 186 | 2.0× | 141 | 133.5 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 177 | 173 | 180 | 2.0× | 187 | 133.5 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 20.5 | 18.5 | 24.8 | — | 28.1 | 133.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 20.8 | 18.8 | 24.5 | 1.0× | 27.6 | 133.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.1 | 17.3 | 22.2 | 0.9× | 25.6 | 133.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 26.1 | 24.9 | 26.6 | — | 41.7 | 133.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 21.2 | 20.5 | 21.5 | 0.8× | 28.1 | 133.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.4 | 5.2 | 5.5 | — | 6.4 | 133.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 5.3 | 5.2 | 5.5 | 1.0× | 6.4 | 133.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 3.4 | 3.2 | 3.4 | 0.6× | 3.5 | 133.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 26.7 | 25.7 | 27.2 | — | 25.7 | 133.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.4 | 16.1 | 16.9 | — | 16.1 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 19.1 | 18.7 | 19.3 | — | 21.9 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 18.7 | 18.0 | 19.1 | — | 20.4 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 26.7 | 25.0 | 26.9 | — | 25.7 | 133.5 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 16.6 | 15.8 | 17.0 | — | 16.3 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 19.0 | 18.5 | 19.4 | — | 21.9 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 18.9 | 18.0 | 19.0 | — | 20.5 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57335?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 4.7 | 4.5 | 4.7 | — | 4.3 | 133.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 15.0 | 10.8 | 17.7 | — | 10.5 | 133.6 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 21.3 | 20.5 | 21.7 | — | 10.5 | 133.6 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 21.8 | 17.7 | 27.7 | 1.0× | 14.8 | 133.6 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 32 | 41 | — | 200 OK | 2.6 | 2.4 | 2.6 | — | 2.5 | 133.6 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 58.0 | 56.2 | 59.0 | — | 59.9 | 133.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 40.0 | 38.3 | 41.0 | — | 45.6 | 133.6 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 756 | 756 | — | 6.0 | 133.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,031 | 1,031 | 1,032 | — | 31.2 | 133.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 786 | 783 | 788 | — | 85.3 | 133.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 871 | 868 | 872 | — | 69.5 | 133.6 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 772 | 770 | 772 | — | 70.2 | 133.6 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 136 | 178 | — | 4/4 PNGs | 787 | 684 | 799 | — | 1,208 | 219.3 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,889 | 1,861 | 1,898 | — | 3,263 | 214.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 518 | 502 | 522 | — | 988 | 219.3 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,016 | 999 | 1,018 | — | 1,532 | 210.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
