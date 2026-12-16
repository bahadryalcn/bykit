# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.29; commit: 773de2b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 158.0.8127.88; Playwright's browser: google-chrome Google Chrome 158.0.8127.88
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.6 | 1.5 |
| rg --version | 1.1 | 1.0 |
| git --version | 1.3 | 1.2 |
| python -c pass | 10.6 | 10.0 |
| node -e 0 | 23.1 | 21.9 |
| bash -c : | 1.7 | 1.5 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 19.6 | 18.5 | 20.1 | — | 14.9 | 121.6 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 18.6 | 18.1 | 33.2 | 1.0× | 14.3 | 121.6 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 84.6 | 82.3 | 86.0 | — | 82.0 | 121.6 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 213 | 210 | 217 | — | 214 | 121.6 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.7 | 2.6 | 2.9 | — | 2.1 | 121.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.0 | 30.8 | 32.5 | — | 31.6 | 121.9 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 16.6 | 15.8 | 16.7 | 6.1× | 16.0 | 121.9 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.2 | 3.1 | 3.3 | — | 2.5 | 121.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 26.0 | 25.0 | 26.2 | — | 25.4 | 121.9 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 40.4 | 38.9 | 40.8 | 12.8× | 39.8 | 121.9 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 17.0 | 16.3 | 17.2 | 5.4× | 16.5 | 121.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.3 | 3.2 | 3.3 | — | 4.0 | 122.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.5 | 3.5 | 3.6 | — | 3.4 | 122.3 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.9 | 5.0 | 6.0 | 1.7× | 5.7 | 122.3 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.8 | 2.6 | 2.9 | 0.8× | 4.2 | 122.3 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 4.1 | 4.0 | 4.1 | — | 2.9 | 122.3 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.9 | 3.8 | 4.0 | 1.1× | 2.8 | 122.3 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.7 | 2.6 | 2.7 | — | 2.5 | 122.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.6 | 2.6 | 2.8 | — | 2.5 | 122.3 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.4 | 2.4 | 2.4 | — | 2.2 | 122.3 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.4 | 2.4 | 2.5 | — | 1.3 | 122.3 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.5 | 2.4 | 2.5 | — | 2.3 | 122.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 3.1 | 2.8 | 3.2 | — | 2.8 | 122.3 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.9 | 2.7 | 3.6 | 1.0× | 2.9 | 122.3 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 3.0 | 2.7 | 3.1 | 1.0× | 2.7 | 122.3 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 1.6 | 1.3 | 1.8 | 0.5× | 1.3 | 122.3 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 18.6 | 16.7 | 21.2 | 6.1× | 18.5 | 122.3 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.8 | 2.0 | — | 1.7 | 122.3 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.4 | 2.2 | 2.5 | 1.2× | 2.2 | 122.3 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.9 | 18.6 | 19.1 | 9.6× | 18.7 | 122.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 28.8 | 24.9 | 29.5 | 14.7× | 28.0 | 122.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 2.0 | 1.9 | 2.1 | — | 1.8 | 122.3 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 18.3 | 17.5 | 18.6 | 9.0× | 18.1 | 122.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 26.8 | 25.2 | 27.1 | 13.2× | 27.1 | 122.3 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.6 | 4.5 | 4.7 | — | 4.3 | 122.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 21.5 | 20.6 | 21.8 | 4.6× | 20.2 | 122.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 25.2 | 24.2 | 25.7 | 5.5× | 24.1 | 122.3 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 1.8 | 1.7 | 2.0 | — | 1.7 | 122.3 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.6 | 1.5 | 1.6 | 0.8× | 1.4 | 122.3 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 14.9 | 14.8 | 15.0 | 8.1× | 14.8 | 122.3 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 122.3 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 3.1 | 3.0 | 3.2 | 1.6× | 2.8 | 122.3 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 15.1 | 14.8 | 15.9 | 7.8× | 15.1 | 122.3 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 13.2 | 12.6 | 16.4 | — | 10.3 | 122.7 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 13.5 | 12.0 | 13.7 | 1.0× | 9.7 | 122.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 33.5 | 32.7 | 34.0 | 2.5× | 29.3 | 122.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 50.8 | 49.8 | 51.8 | 3.9× | 36.9 | 122.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 13.7 | 13.6 | 13.7 | 1.0× | 10.4 | 122.7 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 15.8 | 15.4 | 16.5 | 1.2× | 13.9 | 122.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.7 | 3.7 | 3.8 | — | 3.5 | 122.7 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.7 | 3.6 | 3.8 | 1.0× | 3.5 | 122.7 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.2 | 2.2 | 2.3 | 0.6× | 2.0 | 122.7 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.4 | 4.3 | 4.4 | — | 5.9 | 122.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.7 | 2.7 | 2.7 | 0.6× | 2.5 | 122.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.2 | 3.2 | 3.2 | — | 3.2 | 122.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.2 | 3.2 | 3.3 | 1.0× | 3.2 | 122.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.6 | 1.7 | 0.5× | 1.4 | 122.7 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 15.8 | 14.8 | 15.9 | — | 14.6 | 122.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.9 | 10.7 | 11.0 | — | 10.6 | 122.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.0 | 12.5 | 13.3 | — | 15.2 | 122.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 12.3 | 12.1 | 12.5 | — | 13.3 | 122.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 14.8 | 14.8 | 14.9 | — | 14.5 | 122.7 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 11.0 | 10.7 | 11.2 | — | 10.8 | 122.7 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.6 | 12.4 | 12.9 | — | 14.9 | 122.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 12.2 | 11.9 | 12.3 | — | 13.2 | 122.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.2 | 17.8 | 19.0 | — | 39.7 | 128.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.1 | 12.8 | 14.1 | — | 35.2 | 128.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.3 | 15.9 | 17.9 | 1.3× | 47.4 | 128.6 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 32.3 | 31.7 | 32.4 | 2.5× | 57.2 | 128.6 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 54.1 | 53.8 | 54.4 | — | 52.9 | 128.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 51.6 | 51.5 | 51.7 | 3.9× | 50.4 | 128.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 4.0 | 3.9 | 4.0 | — | 3.8 | 132.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.9 | 3.9 | 4.0 | — | 3.7 | 132.0 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.4 | 2.3 | 2.4 | — | 2.2 | 132.0 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.3 | 3.3 | — | 2.2 | 132.0 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.5 | 2.5 | 2.6 | — | 2.3 | 132.0 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 4.1 | 3.9 | 4.3 | — | 3.9 | 132.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 4.1 | 3.9 | 4.4 | 1.0× | 3.9 | 132.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 3.9 | 3.8 | 4.1 | 1.0× | 4.0 | 132.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.7 | 1.6 | 1.8 | 0.4× | 1.6 | 132.0 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 17.0 | 16.4 | 17.8 | 4.1× | 17.0 | 132.0 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 132.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.4 | 2.3 | 2.4 | 1.2× | 2.2 | 132.0 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.1 | 17.2 | 18.4 | 9.4× | 17.9 | 132.0 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 26.1 | 25.0 | 27.1 | 13.5× | 26.5 | 132.0 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.8 | 4.4 | 4.8 | — | 4.5 | 132.0 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 20.1 | 19.5 | 20.5 | 4.2× | 19.9 | 132.0 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 30.0 | 26.8 | 30.7 | 6.3× | 30.2 | 132.0 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.5 | 10.3 | 10.5 | — | 10.5 | 132.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.3 | 32.8 | 33.7 | 3.2× | 32.2 | 132.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 37.0 | 35.3 | 37.4 | 3.5× | 36.3 | 132.0 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 1.9 | 1.7 | 1.9 | — | 1.6 | 132.0 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.5 | 1.4 | 1.6 | 0.8× | 1.4 | 132.0 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 14.9 | 14.4 | 15.4 | 8.0× | 14.7 | 132.0 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 8.6 | 8.1 | 9.1 | — | 8.4 | 132.0 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 17.8 | 17.2 | 18.4 | 2.1× | 17.3 | 132.0 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 22.4 | 21.5 | 22.5 | 2.6× | 22.0 | 132.0 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 128 | 124 | 129 | — | 112 | 132.7 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 127 | 123 | 134 | 1.0× | 115 | 132.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 248 | 244 | 250 | 1.9× | 163 | 132.7 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 575 | 489 | 826 | 4.5× | 229 | 132.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 186 | 184 | 187 | 1.5× | 105 | 132.7 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 175 | 172 | 177 | 1.4× | 132 | 132.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 15.6 | 14.7 | 15.7 | — | 20.7 | 132.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 15.3 | 14.6 | 15.6 | 1.0× | 20.4 | 132.8 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.6 | 13.3 | 14.1 | 0.9× | 18.5 | 132.8 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 20.4 | 19.8 | 21.0 | — | 32.6 | 132.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.4 | 16.6 | 17.6 | 0.9× | 22.1 | 132.8 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.1 | 4.1 | 4.2 | — | 4.8 | 132.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 4.0 | 4.1 | 1.0× | 4.8 | 132.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.5 | 2.4 | 2.5 | 0.6× | 2.5 | 132.8 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 20.6 | 20.4 | 21.6 | — | 20.0 | 132.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.8 | 13.6 | 13.9 | — | 13.5 | 132.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.5 | 15.1 | 16.0 | — | 18.0 | 132.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 15.2 | 14.7 | 15.5 | — | 16.6 | 132.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 20.7 | 20.4 | 21.7 | — | 20.3 | 132.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 14.0 | 13.5 | 14.1 | — | 13.7 | 132.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 16.2 | 15.7 | 16.4 | — | 18.5 | 132.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 15.6 | 15.0 | 15.8 | — | 16.9 | 132.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 42193?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.6 | 3.5 | 3.8 | — | 3.4 | 132.8 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 8.7 | 8.4 | 15.2 | — | 8.5 | 132.8 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 19.2 | 19.0 | 19.4 | — | 8.9 | 132.8 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 28.5 | 23.7 | 30.0 | 1.5× | 12.0 | 132.8 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | — | 200 OK | 2.2 | 2.1 | 2.3 | — | 2.1 | 132.8 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 47.5 | 46.1 | 48.1 | — | 48.4 | 132.8 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 33.9 | 33.0 | 34.8 | — | 38.8 | 132.8 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 4.3 | 132.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,025 | 1,024 | 1,025 | — | 25.8 | 132.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 767 | 765 | 767 | — | 65.7 | 132.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 856 | 854 | 856 | — | 54.3 | 132.8 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 756 | 756 | 757 | — | 55.2 | 132.8 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 661 | 583 | 704 | — | 904 | 224.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,493 | 1,454 | 1,505 | — | 2,416 | 216.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 418 | 400 | 424 | — | 730 | 222.7 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 768 | 749 | 796 | — | 1,126 | 212.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
