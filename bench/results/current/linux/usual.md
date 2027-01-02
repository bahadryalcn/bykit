# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.112; Playwright's browser: google-chrome Google Chrome 159.0.8154.112
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.5 | 1.4 |
| rg --version | 1.1 | 1.0 |
| git --version | 1.2 | 1.2 |
| python -c pass | 9.9 | 9.9 |
| node -e 0 | 19.8 | 19.1 |
| bash -c : | 1.4 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 19.9 | 19.7 | 33.6 | — | 15.2 | 122.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 20.0 | 19.0 | 23.8 | 1.0× | 14.6 | 122.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 81.7 | 81.4 | 82.6 | — | 79.1 | 122.2 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 197 | 189 | 199 | — | 197 | 122.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.7 | 2.6 | 2.8 | — | 2.1 | 122.3 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 31.7 | 31.3 | 31.8 | — | 31.4 | 122.3 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 16.3 | 15.6 | 16.4 | 5.9× | 15.8 | 122.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.9 | 2.8 | 3.0 | — | 2.3 | 122.3 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 24.8 | 23.8 | 25.0 | — | 24.4 | 122.3 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 37.9 | 37.1 | 38.5 | 13.1× | 37.5 | 122.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 16.2 | 16.0 | 16.6 | 5.6× | 15.9 | 122.3 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.1s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.6 | 3.6 | 3.6 | — | 3.4 | 122.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.5 | 3.5 | 3.6 | — | 3.3 | 122.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 4.8 | 4.6 | 5.0 | 1.4× | 5.4 | 122.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 2.5 | 2.5 | 2.6 | 0.7× | 3.8 | 122.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 4.0 | 4.0 | 4.1 | — | 2.8 | 122.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 3.9 | 3.8 | 3.9 | 1.1× | 2.7 | 122.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.7 | 2.6 | 2.7 | — | 2.5 | 122.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.7 | 2.6 | 2.7 | — | 2.5 | 122.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.2 | 2.2 | 2.2 | — | 2.0 | 122.7 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.4 | 2.4 | 2.5 | — | 1.3 | 122.7 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 2.4 | 2.4 | 2.4 | — | 2.2 | 122.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 2.8 | 2.7 | 2.8 | — | 2.6 | 122.7 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.7 | 2.6 | 2.8 | 1.0× | 2.5 | 122.7 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.7 | 2.6 | 2.7 | 1.0× | 2.5 | 122.7 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 1.3 | 1.3 | 1.3 | 0.5× | 1.1 | 122.7 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 15.9 | 15.8 | 16.1 | 5.7× | 15.8 | 122.7 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.8 | — | 1.6 | 122.7 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.1 | 2.1 | 2.3 | 1.2× | 2.0 | 122.7 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 17.6 | 17.0 | 17.7 | 9.8× | 17.2 | 122.7 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 23.8 | 23.0 | 24.7 | 13.2× | 24.2 | 122.7 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 122.7 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 17.9 | 17.4 | 18.1 | 9.3× | 17.6 | 122.7 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 24.7 | 23.2 | 25.9 | 12.8× | 25.1 | 122.7 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 4.4 | 4.3 | 4.4 | — | 4.2 | 122.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 20.8 | 19.7 | 21.0 | 4.7× | 19.4 | 122.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 23.1 | 22.8 | 24.3 | 5.2× | 22.8 | 122.7 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 1.9 | 1.7 | 1.9 | — | 1.7 | 122.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.4 | 1.4 | 1.5 | 0.8× | 1.2 | 122.7 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 14.4 | 14.1 | 14.6 | 7.8× | 14.2 | 122.7 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.9 | 1.8 | 1.9 | — | 1.7 | 122.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.8 | 2.8 | 2.9 | 1.5× | 2.5 | 122.7 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 14.6 | 14.3 | 14.7 | 7.8× | 14.4 | 122.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 13.6 | 12.2 | 28.1 | — | 9.9 | 122.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 12.5 | 11.9 | 13.5 | 0.9× | 9.7 | 122.9 |
| python script | 66 | 0 | 66 | +230% | all files identical | 32.7 | 32.3 | 33.3 | 2.4× | 28.3 | 122.9 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 63.9 | 47.0 | 128 | 4.7× | 36.1 | 122.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 13.4 | 13.1 | 20.4 | 1.0× | 10.1 | 122.9 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 15.2 | 14.8 | 16.7 | 1.1× | 13.4 | 122.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.7 | 3.7 | 3.7 | — | 3.6 | 122.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.7 | 3.7 | 3.8 | 1.0× | 3.6 | 122.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.2 | 2.2 | 2.3 | 0.6× | 2.0 | 122.9 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.4 | 4.3 | 4.5 | — | 5.8 | 122.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.7 | 2.6 | 2.7 | 0.6× | 2.4 | 122.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.2 | 3.2 | 3.2 | — | 3.2 | 122.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.2 | 3.2 | 3.2 | 1.0× | 3.2 | 122.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.6 | 1.6 | 0.5× | 1.4 | 122.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 15.1 | 14.1 | 15.2 | — | 14.2 | 122.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.3 | 10.1 | 10.3 | — | 10.1 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 11.9 | 11.9 | 12.1 | — | 14.2 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 11.7 | 11.4 | 11.7 | — | 12.6 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 124 | 132 | — | 100% | 15.1 | 15.0 | 15.2 | — | 14.3 | 122.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 10.4 | 10.1 | 10.5 | — | 10.1 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 12.0 | 11.9 | 12.1 | — | 14.1 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 11.7 | 11.5 | 11.8 | — | 12.6 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 15.9 | 15.7 | 16.9 | — | 37.8 | 128.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.7 | 12.8 | 14.0 | — | 34.3 | 128.9 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.4 | 16.3 | 18.8 | 1.3× | 47.4 | 128.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 31.2 | 30.4 | 31.5 | 2.3× | 55.6 | 128.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 53.6 | 52.8 | 54.0 | — | 52.4 | 128.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 51.3 | 50.9 | 51.4 | 3.7× | 50.0 | 128.9 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 4.1 | 4.0 | 4.1 | — | 3.9 | 132.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.0 | 3.9 | 4.0 | — | 3.8 | 132.3 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 2.3 | 2.2 | 2.3 | — | 2.1 | 132.3 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.3 | 3.3 | 3.3 | — | 2.1 | 132.3 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.5 | 2.4 | 2.5 | — | 2.3 | 132.3 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 4.0 | 3.8 | 4.0 | — | 3.8 | 132.3 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 3.9 | 3.9 | 4.2 | 1.0× | 3.8 | 132.3 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 3.9 | 3.9 | 4.0 | 1.0× | 3.7 | 132.3 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.6 | 1.5 | 1.6 | 0.4× | 1.4 | 132.3 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 16.6 | 16.5 | 16.7 | 4.2× | 16.4 | 132.3 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.9 | — | 1.6 | 132.3 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 2.3 | 2.1 | 3.3 | 1.2× | 2.0 | 132.3 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 17.4 | 17.3 | 17.8 | 9.4× | 17.3 | 132.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 23.9 | 23.4 | 24.8 | 12.9× | 24.4 | 132.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 4.5 | 4.3 | 4.5 | — | 4.2 | 132.3 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 19.4 | 18.7 | 19.7 | 4.3× | 19.1 | 132.3 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 26.5 | 25.8 | 28.4 | 5.9× | 27.5 | 132.3 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 10.1 | 9.8 | 10.2 | — | 9.8 | 132.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.6 | 32.6 | 34.1 | 3.3× | 32.0 | 132.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 36.6 | 35.9 | 36.9 | 3.6× | 35.6 | 132.3 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 1.9 | 1.8 | 1.9 | — | 1.7 | 132.3 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.8× | 1.3 | 132.3 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 14.7 | 14.6 | 14.8 | 7.8× | 14.5 | 132.3 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 8.7 | 8.4 | 8.7 | — | 8.4 | 132.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 17.5 | 17.3 | 17.7 | 2.0× | 17.1 | 132.3 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 21.7 | 21.3 | 21.9 | 2.5× | 21.5 | 132.3 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 126 | 122 | 316 | — | 111 | 133.2 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 124 | 118 | 256 | 1.0× | 113 | 133.2 |
| python script | 66 | 0 | 66 | +214% | all files identical | 252 | 247 | 305 | 2.0× | 164 | 133.2 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 744 | 577 | 2,529 | 5.9× | 232 | 133.2 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 192 | 183 | 198 | 1.5× | 104 | 133.2 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 186 | 178 | 213 | 1.5× | 132 | 133.2 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 14.3 | 13.7 | 14.4 | — | 18.7 | 133.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 13.9 | 13.8 | 14.6 | 1.0× | 18.9 | 133.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.0 | 12.3 | 13.1 | 0.9× | 17.2 | 133.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 19.1 | 17.8 | 19.2 | — | 29.2 | 133.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 15.9 | 14.9 | 16.4 | 0.8× | 20.2 | 133.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 4.0 | 4.0 | — | 4.7 | 133.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.0 | 3.9 | 4.0 | 1.0× | 4.7 | 133.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.3 | 2.3 | 2.4 | 0.6× | 2.4 | 133.2 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 21.0 | 19.9 | 21.0 | — | 20.0 | 133.2 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.2 | 12.7 | 13.2 | — | 12.9 | 133.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 14.9 | 14.8 | 15.2 | — | 17.2 | 133.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 14.7 | 14.5 | 14.8 | — | 16.0 | 133.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 138 | 146 | — | 100% | 21.0 | 19.9 | 21.1 | — | 20.0 | 133.2 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 13.3 | 12.8 | 13.4 | — | 13.0 | 133.2 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 15.1 | 14.8 | 15.2 | — | 17.5 | 133.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 14.6 | 14.3 | 14.7 | — | 15.9 | 133.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 37007?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 3.6 | 3.5 | 3.6 | — | 3.4 | 133.2 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 8.4 | 8.4 | 14.6 | — | 8.2 | 133.2 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 18.5 | 18.1 | 18.5 | — | 8.0 | 133.2 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 14.0 | 12.9 | 16.5 | 0.8× | 11.4 | 133.2 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 33 | 42 | — | 200 OK | 2.0 | 2.0 | 2.1 | — | 2.1 | 133.2 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 45.0 | 44.4 | 45.6 | — | 45.9 | 133.2 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 29.9 | 28.2 | 30.9 | — | 33.1 | 133.2 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 4.2 | 133.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,025 | 1,024 | 1,025 | — | 23.9 | 133.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 765 | 764 | 765 | — | 64.6 | 133.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 854 | 853 | 855 | — | 53.2 | 133.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 756 | 755 | 756 | — | 54.4 | 133.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 137 | 179 | — | 4/4 PNGs | 622 | 567 | 680 | — | 862 | 221.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,478 | 1,405 | 1,481 | — | 2,330 | 215.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 373 | 371 | 418 | — | 683 | 219.6 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 753 | 736 | 761 | — | 1,110 | 211.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
