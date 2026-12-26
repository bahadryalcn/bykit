# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 91f2693; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.1 | 1.1 |
| rg --version | 0.7 | 0.7 |
| git --version | 0.9 | 0.8 |
| python -c pass | 8.0 | 7.9 |
| node -e 0 | 17.0 | 16.1 |
| bash -c : | 1.0 | 1.0 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 13.7 | 13.3 | 13.8 | — | 10.6 | 122.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 13.2 | 12.8 | 13.5 | 1.0× | 10.2 | 122.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 65.0 | 64.2 | 68.6 | — | 63.7 | 122.2 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 169 | 168 | 170 | — | 172 | 122.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 2.0 | 1.9 | 2.1 | — | 1.6 | 122.3 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 24.7 | 24.4 | 24.9 | — | 24.5 | 122.3 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 12.9 | 12.7 | 13.0 | 6.6× | 12.7 | 122.3 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.2 | 2.1 | 2.3 | — | 1.8 | 122.3 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.1 | 20.0 | 20.1 | — | 19.9 | 122.3 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 32.2 | 31.9 | 32.3 | 14.5× | 31.8 | 122.3 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 12.9 | 12.7 | 12.9 | 5.8× | 12.6 | 122.3 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.1 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.1 | 3.0 | 4.0 | 1.5× | 3.2 | 122.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 1.8 | 1.8 | 1.9 | 0.9× | 2.6 | 122.9 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 2.8 | 2.7 | 2.8 | — | 1.6 | 122.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 2.7 | 2.6 | 2.7 | 1.3× | 1.5 | 122.9 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.1 | 2.0 | 2.1 | — | 1.9 | 122.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.1 | 2.0 | 2.1 | — | 1.9 | 122.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 1.6 | 1.5 | 1.6 | — | 1.4 | 122.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.1 | 2.1 | 2.1 | — | 1.0 | 122.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 1.9 | 1.9 | 1.9 | — | 1.8 | 122.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 2.1 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.1 | 2.0 | 2.1 | 1.0× | 1.9 | 122.9 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.1 | 2.1 | 2.1 | 1.0× | 2.0 | 122.9 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 0.9 | 0.9 | 0.9 | 0.4× | 0.8 | 122.9 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 12.6 | 12.5 | 12.7 | 6.0× | 12.5 | 122.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.3 | 1.3 | — | 1.1 | 122.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.6 | 1.6 | 1.7 | 1.3× | 1.5 | 122.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.0 | 13.6 | 14.2 | 10.9× | 13.9 | 122.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 20.1 | 19.1 | 20.3 | 15.7× | 20.4 | 122.9 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.3 | 1.3 | 1.4 | — | 1.2 | 122.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 14.0 | 13.9 | 14.2 | 10.4× | 13.9 | 122.9 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 21.5 | 19.0 | 22.6 | 16.0× | 22.0 | 122.9 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 2.8 | 2.8 | 2.9 | — | 3.1 | 122.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 15.6 | 15.3 | 15.8 | 5.6× | 15.3 | 122.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 18.5 | 18.0 | 20.6 | 6.6× | 19.4 | 122.9 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 1.3 | 1.3 | 1.3 | — | 1.2 | 122.9 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.1 | 1.1 | 1.1 | 0.8× | 1.0 | 122.9 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 11.5 | 11.5 | 11.6 | 8.7× | 11.4 | 122.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 122.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.1 | 2.1 | 2.2 | 1.6× | 1.9 | 122.9 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 11.5 | 11.5 | 11.6 | 8.9× | 11.4 | 122.9 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 7.1 | 6.1 | 7.2 | — | 6.2 | 122.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 7.1 | 5.7 | 7.2 | 1.0× | 5.9 | 122.9 |
| python script | 66 | 0 | 66 | +230% | all files identical | 21.3 | 20.3 | 21.8 | 3.0× | 20.7 | 122.9 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 32.0 | 30.7 | 32.1 | 4.5× | 26.1 | 122.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 5.0 | 4.9 | 5.1 | 0.7× | 5.7 | 122.9 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 7.4 | 7.1 | 7.7 | 1.0× | 8.2 | 122.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 2.5 | 2.5 | 2.6 | — | 2.4 | 122.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 2.5 | 2.5 | 2.6 | 1.0× | 2.4 | 122.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.4 | 1.4 | 1.5 | 0.6× | 1.2 | 122.9 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 2.9 | 2.9 | 2.9 | — | 3.9 | 122.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 1.6 | 1.6 | 1.7 | 0.6× | 1.5 | 122.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.3 | 2.3 | 2.3 | — | 2.3 | 122.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.4 | 2.3 | 2.4 | 1.0× | 2.3 | 122.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.1 | 1.1 | 1.1 | 0.5× | 0.9 | 122.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 12.2 | 12.1 | 14.4 | — | 12.0 | 122.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.2 | 8.0 | 9.0 | — | 8.5 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.4 | 9.2 | 10.3 | — | 11.6 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 9.3 | 9.1 | 10.5 | — | 10.3 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 129 | 137 | — | 100% | 12.1 | 12.0 | 12.2 | — | 11.3 | 122.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 8.3 | 8.1 | 8.5 | — | 8.1 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.4 | 9.3 | 9.4 | — | 10.9 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 9.2 | 9.1 | 9.3 | — | 9.9 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 12.4 | 11.1 | 12.7 | — | 22.4 | 129.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 9.8 | 8.8 | 10.0 | — | 19.5 | 129.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 11.5 | 10.7 | 12.3 | 1.2× | 27.0 | 129.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 24.5 | 24.2 | 24.7 | 2.5× | 39.8 | 129.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 36.9 | 36.5 | 37.0 | — | 35.6 | 129.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 34.7 | 33.9 | 34.8 | 3.5× | 34.3 | 129.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 3.2 | 3.2 | 3.3 | — | 3.1 | 132.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.2 | 3.2 | 3.2 | — | 3.0 | 132.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 1.6 | 1.6 | 1.6 | — | 1.5 | 132.5 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.1 | 3.0 | 3.1 | — | 1.9 | 132.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.0 | 2.0 | 2.1 | — | 1.9 | 132.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 3.2 | 3.2 | 3.2 | — | 3.1 | 132.5 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 3.2 | 3.1 | 3.2 | 1.0× | 3.0 | 132.5 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 3.1 | 3.1 | 3.2 | 1.0× | 3.0 | 132.5 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.2 | 1.2 | 1.2 | 0.4× | 1.1 | 132.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 13.2 | 13.1 | 13.3 | 4.1× | 13.4 | 132.5 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 132.5 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.6 | 1.6 | 1.7 | 1.3× | 1.5 | 132.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 14.0 | 13.9 | 14.2 | 10.9× | 13.9 | 132.5 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 20.2 | 19.4 | 20.7 | 15.7× | 20.6 | 132.5 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 3.3 | 3.2 | 3.3 | — | 3.1 | 132.5 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 15.7 | 15.5 | 15.7 | 4.8× | 15.5 | 132.5 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 22.9 | 21.4 | 23.4 | 7.0× | 23.7 | 132.5 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 7.5 | 7.5 | 8.2 | — | 8.4 | 132.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 26.8 | 26.1 | 27.0 | 3.6× | 26.5 | 132.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 31.2 | 29.4 | 32.3 | 4.1× | 31.8 | 132.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 1.3 | 1.3 | 1.3 | — | 1.2 | 132.5 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.1 | 1.1 | 1.2 | 0.8× | 1.0 | 132.5 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 11.5 | 11.4 | 11.6 | 8.7× | 11.4 | 132.5 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 4.7 | 4.7 | 4.8 | — | 4.6 | 132.5 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 11.2 | 11.1 | 11.4 | 2.4× | 10.9 | 132.5 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 15.0 | 15.0 | 15.1 | 3.2× | 14.9 | 132.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 36.0 | 34.5 | 64.1 | — | 68.1 | 133.1 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 36.6 | 35.0 | 64.3 | 1.0× | 67.7 | 133.1 |
| python script | 66 | 0 | 66 | +214% | all files identical | 85.1 | 83.8 | 87.7 | 2.4× | 85.5 | 133.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 227 | 221 | 233 | 6.3× | 130 | 133.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 44.5 | 43.2 | 45.6 | 1.2× | 45.8 | 133.1 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 44.6 | 42.7 | 45.1 | 1.2× | 66.4 | 133.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.9 | 7.7 | 8.0 | — | 10.2 | 133.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.8 | 7.5 | 7.9 | 1.0× | 10.1 | 133.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 6.6 | 6.5 | 7.0 | 0.8× | 9.0 | 133.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 10.5 | 9.9 | 10.6 | — | 16.4 | 133.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.2 | 7.9 | 8.4 | 0.8× | 10.3 | 133.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.0 | 3.0 | 3.0 | — | 3.5 | 133.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 3.0 | 3.0 | 1.0× | 3.5 | 133.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.7 | 1.8 | 0.6× | 1.8 | 133.5 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 17.2 | 17.0 | 17.4 | — | 16.6 | 133.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.5 | 10.4 | 10.6 | — | 10.3 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.6 | 11.6 | 11.7 | — | 13.7 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 11.5 | 11.4 | 11.5 | — | 12.7 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 17.0 | 17.0 | 17.0 | — | 16.3 | 133.5 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 10.6 | 10.5 | 10.6 | — | 10.4 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.7 | 11.5 | 11.9 | — | 13.7 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 11.6 | 11.5 | 11.7 | — | 12.8 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 45749?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 2.3 | 2.2 | 2.3 | — | 2.1 | 133.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 4.2 | 4.1 | 4.3 | — | 4.0 | 133.5 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 15.0 | 14.8 | 15.3 | — | 4.7 | 133.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 11.5 | 6.1 | 14.3 | 0.8× | 6.7 | 133.5 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | — | 200 OK | 1.7 | 1.5 | 1.7 | — | 1.6 | 133.5 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 38.5 | 37.3 | 38.7 | — | 39.2 | 133.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 27.6 | 26.1 | 27.9 | — | 29.5 | 133.5 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 756 | 755 | 756 | — | 4.2 | 133.5 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,021 | 1,021 | 1,021 | — | 20.4 | 133.5 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 757 | 757 | 758 | — | 55.9 | 133.5 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 850 | 850 | 850 | — | 48.3 | 133.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 751 | 751 | 751 | — | 49.5 | 133.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | — | 4/4 PNGs | 489 | 455 | 501 | — | 710 | 220.3 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,285 | 1,232 | 1,286 | — | 2,016 | 214.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 333 | 311 | 335 | — | 586 | 220.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 668 | 639 | 670 | — | 1,014 | 210.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
