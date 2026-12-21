# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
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
| git --version | 1.1 | 1.1 |
| python -c pass | 10.5 | 10.2 |
| node -e 0 | 24.0 | 23.0 |
| bash -c : | 1.4 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 19.4 | 18.0 | 21.1 | — | 13.4 | 121.7 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 18.3 | 17.7 | 18.5 | 0.9× | 12.5 | 121.7 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 86.4 | 81.8 | 87.3 | — | 82.0 | 121.7 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 237 | 225 | 241 | — | 235 | 121.7 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 3.0 | 2.6 | 3.4 | — | 2.1 | 121.8 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 31.7 | 31.3 | 32.7 | — | 31.5 | 121.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 17.4 | 16.3 | 18.3 | 5.7× | 17.1 | 121.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 3.3 | 3.0 | 3.6 | — | 2.5 | 121.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 26.2 | 25.6 | 27.8 | — | 26.1 | 121.8 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 40.9 | 40.0 | 42.0 | 12.3× | 40.5 | 121.8 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 16.7 | 16.2 | 17.2 | 5.0× | 16.5 | 121.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.9 | 2.8 | 2.9 | — | 3.3 | 122.4 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.8 | 2.6 | 2.8 | — | 2.5 | 122.4 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.0 | 4.9 | 5.2 | 1.8× | 5.0 | 122.4 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.6 | 2.3 | 2.8 | 0.9× | 3.5 | 122.4 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 3.2 | 3.2 | 3.3 | — | 2.0 | 122.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.1 | 3.0 | 3.1 | 1.1× | 1.9 | 122.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.5 | 2.4 | 2.6 | — | 2.3 | 122.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.5 | 2.4 | 2.5 | — | 2.3 | 122.4 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 1.9 | 1.9 | 2.0 | — | 1.8 | 122.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.3 | 1.3 | 2.3 | — | 1.1 | 122.4 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.4 | 2.3 | 2.4 | — | 2.2 | 122.4 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 2.7 | 2.6 | 2.7 | — | 2.5 | 122.4 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.7 | 2.6 | 2.8 | 1.0× | 2.5 | 122.4 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.6 | 2.4 | 2.6 | 1.0× | 2.4 | 122.4 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 1.2 | 1.2 | 1.2 | 0.4× | 1.0 | 122.4 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 16.4 | 15.8 | 16.7 | 6.2× | 16.3 | 122.4 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 2.0 | — | 1.6 | 122.4 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.1 | 2.4 | 1.2× | 2.1 | 122.4 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.4 | 17.5 | 18.5 | 10.1× | 18.0 | 122.4 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 28.7 | 27.3 | 31.1 | 15.8× | 30.2 | 122.4 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.8 | 1.7 | 1.9 | — | 1.6 | 122.4 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 18.8 | 17.7 | 19.1 | 10.2× | 18.3 | 122.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 30.3 | 27.9 | 30.9 | 16.4× | 30.7 | 122.4 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.9 | 4.4 | 5.0 | — | 4.2 | 122.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 22.2 | 21.0 | 22.6 | 4.5× | 20.4 | 122.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 27.2 | 26.1 | 28.8 | 5.5× | 26.7 | 122.4 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 1.6 | 1.5 | 1.8 | — | 1.5 | 122.4 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.3 | 1.2 | 1.4 | 0.8× | 1.2 | 122.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 14.4 | 13.5 | 15.1 | 8.8× | 14.2 | 122.4 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.6 | 1.5 | 1.7 | — | 1.4 | 122.4 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.6 | 2.4 | 2.7 | 1.6× | 2.3 | 122.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 14.4 | 13.9 | 14.9 | 8.8× | 14.3 | 122.4 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 12.4 | 12.1 | 13.9 | — | 8.3 | 123.0 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 12.4 | 11.8 | 13.2 | 1.0× | 8.5 | 123.0 |
| python script | 66 | 0 | 66 | +230% | all files identical | 33.3 | 32.6 | 34.3 | 2.7× | 27.5 | 123.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 55.4 | 53.1 | 166 | 4.5× | 36.3 | 123.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 12.8 | 12.6 | 13.1 | 1.0× | 8.1 | 123.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 16.0 | 15.5 | 17.6 | 1.3× | 12.3 | 123.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.0 | 2.9 | 3.0 | — | 2.8 | 123.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.0 | 2.9 | 3.1 | 1.0× | 2.8 | 123.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.8 | 1.7 | 1.8 | 0.6× | 1.5 | 123.0 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 3.7 | 3.6 | 3.7 | — | 5.0 | 123.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.1 | 2.0 | 2.1 | 0.6× | 1.8 | 123.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.9 | 2.8 | 3.0 | — | 2.8 | 123.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.8 | 2.7 | 3.0 | 1.0× | 2.8 | 123.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.4 | 1.3 | 1.4 | 0.5× | 1.1 | 123.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 16.5 | 15.4 | 16.7 | — | 15.5 | 123.0 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.8 | 10.6 | 11.1 | — | 10.6 | 123.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 13.0 | 12.8 | 13.2 | — | 15.2 | 123.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 12.6 | 12.3 | 13.0 | — | 13.5 | 123.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 15.3 | 15.1 | 16.5 | — | 15.0 | 123.0 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 10.6 | 10.1 | 10.7 | — | 10.4 | 123.0 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.3 | 11.7 | 13.0 | — | 14.6 | 123.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 11.7 | 11.6 | 12.9 | — | 12.9 | 123.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 17.5 | 17.1 | 18.2 | — | 34.9 | 129.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 11.7 | 11.3 | 12.4 | — | 27.9 | 129.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.0 | 14.6 | 16.9 | 1.4× | 40.0 | 129.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 40.1 | 39.0 | 40.8 | 3.4× | 60.2 | 129.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 50.6 | 49.1 | 51.3 | — | 49.2 | 129.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 48.6 | 47.9 | 49.2 | 4.2× | 47.3 | 129.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 3.9 | 3.6 | 3.9 | — | 3.6 | 132.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.6 | 3.5 | 3.9 | — | 3.5 | 132.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.0 | 1.9 | 2.1 | — | 1.8 | 132.1 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.2 | 3.0 | 3.2 | — | 1.9 | 132.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.5 | 2.5 | 2.5 | — | 2.3 | 132.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 3.8 | 3.5 | 4.0 | — | 3.6 | 132.1 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 3.8 | 3.6 | 3.9 | 1.0× | 3.6 | 132.1 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 3.8 | 3.5 | 3.8 | 1.0× | 3.5 | 132.1 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.4× | 1.3 | 132.1 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 17.0 | 16.1 | 18.1 | 4.5× | 17.0 | 132.1 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.7 | 1.7 | 1.9 | — | 1.5 | 132.1 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.2 | 2.0 | 2.3 | 1.3× | 2.0 | 132.1 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 18.1 | 17.8 | 18.8 | 10.4× | 18.1 | 132.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 28.5 | 26.3 | 29.5 | 16.4× | 29.0 | 132.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.6 | 4.3 | 5.0 | — | 4.4 | 132.1 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 20.9 | 19.3 | 21.2 | 4.5× | 20.5 | 132.1 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 32.5 | 29.6 | 34.4 | 7.0× | 33.6 | 132.1 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.9 | 10.0 | 11.0 | — | 11.0 | 132.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.1 | 34.4 | 35.7 | 3.2× | 33.7 | 132.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 44.4 | 43.1 | 45.9 | 4.1× | 44.1 | 132.1 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 1.7 | 1.6 | 1.7 | — | 1.5 | 132.1 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.4 | 1.3 | 1.4 | 0.8× | 1.2 | 132.1 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 14.4 | 14.1 | 14.7 | 8.6× | 14.4 | 132.1 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 7.5 | 6.5 | 7.6 | — | 7.2 | 132.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 15.7 | 14.7 | 16.1 | 2.1× | 15.2 | 132.1 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 21.3 | 20.4 | 21.3 | 2.9× | 20.9 | 132.1 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 92.0 | 87.4 | 166 | — | 87.5 | 133.3 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 92.1 | 88.6 | 100 | 1.0× | 87.5 | 133.3 |
| python script | 66 | 0 | 66 | +214% | all files identical | 221 | 215 | 228 | 2.4× | 112 | 133.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 603 | 560 | 642 | 6.6× | 178 | 133.3 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 170 | 163 | 176 | 1.9× | 60.6 | 133.3 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 171 | 167 | 176 | 1.9× | 91.3 | 133.3 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 10.7 | 10.0 | 10.8 | — | 13.3 | 133.3 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 10.6 | 10.2 | 10.7 | 1.0× | 13.5 | 133.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 9.0 | 8.3 | 9.5 | 0.8× | 11.7 | 133.3 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 14.2 | 13.3 | 14.4 | — | 22.4 | 133.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 11.6 | 11.3 | 12.0 | 0.8× | 14.5 | 133.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.7 | 3.5 | 3.8 | — | 4.4 | 133.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.7 | 3.6 | 3.9 | 1.0× | 4.4 | 133.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.0 | 2.3 | 0.6× | 2.2 | 133.3 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 22.8 | 22.6 | 22.8 | — | 21.8 | 133.3 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 14.4 | 14.0 | 14.4 | — | 14.0 | 133.3 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 16.2 | 15.5 | 16.4 | — | 18.5 | 133.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 15.8 | 14.6 | 15.9 | — | 16.9 | 133.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 21.7 | 21.5 | 22.2 | — | 21.2 | 133.3 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 14.2 | 13.9 | 14.4 | — | 13.9 | 133.3 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 16.0 | 15.6 | 16.5 | — | 18.3 | 133.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 15.8 | 15.4 | 16.0 | — | 17.1 | 133.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 40487?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.1 | 2.8 | 3.2 | — | 2.8 | 133.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 5.9 | 5.6 | 6.3 | — | 5.8 | 133.3 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.1 | 17.8 | 18.3 | — | 7.6 | 133.3 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 14.9 | 12.3 | 15.3 | 0.8× | 9.7 | 133.3 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 2.2 | 2.1 | 2.3 | — | 2.1 | 133.3 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 49.6 | 47.0 | 50.1 | — | 50.0 | 133.3 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 35.7 | 33.8 | 36.4 | — | 40.0 | 133.3 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 756 | 756 | — | 4.6 | 133.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,028 | 1,027 | 1,028 | — | 26.5 | 133.3 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 773 | 773 | 774 | — | 72.7 | 133.3 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 865 | 864 | 865 | — | 63.4 | 133.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 766 | 765 | 766 | — | 64.2 | 133.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 730 | 623 | 741 | — | 1,064 | 220.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,741 | 1,726 | 1,745 | — | 2,953 | 214.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 466 | 438 | 466 | — | 858 | 219.1 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 891 | 862 | 892 | — | 1,346 | 211.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
