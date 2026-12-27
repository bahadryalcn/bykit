# bykit vs the usual tools: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.12; bykit's browser: google-chrome Google Chrome 159.0.8154.58; Playwright's browser: google-chrome Google Chrome 159.0.8154.58
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**linux x86_64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.1 | 1.0 |
| rg --version | 0.7 | 0.7 |
| git --version | 0.9 | 0.9 |
| python -c pass | 8.1 | 7.8 |
| node -e 0 | 17.6 | 17.2 |
| bash -c : | 1.1 | 1.0 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**linux x86_64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 13.4 | 12.8 | 14.2 | — | 10.5 | 122.3 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 12.9 | 12.5 | 13.0 | 1.0× | 10.1 | 122.3 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 66.3 | 64.9 | 66.7 | — | 63.8 | 122.3 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 168 | 163 | 170 | — | 170 | 122.3 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 1.9 | 1.9 | 2.0 | — | 1.6 | 122.5 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 24.6 | 24.4 | 24.7 | — | 24.4 | 122.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 13.0 | 12.8 | 13.4 | 6.8× | 12.9 | 122.5 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**linux x86_64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 2.2 | 2.1 | 2.2 | — | 1.8 | 122.5 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.0 | 20.0 | 20.1 | — | 19.8 | 122.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 32.2 | 31.8 | 32.5 | 14.9× | 32.0 | 122.5 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 12.9 | 12.8 | 13.0 | 6.0× | 12.7 | 122.5 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.0s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.1 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.0 | 3.0 | 3.1 | 1.4× | 3.2 | 122.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 1.8 | 1.8 | 1.9 | 0.9× | 2.7 | 122.9 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 2.8 | 2.8 | 2.8 | — | 1.6 | 122.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 2.7 | 2.6 | 2.7 | 1.2× | 1.5 | 122.9 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 2.1 | 2.0 | 2.1 | — | 1.9 | 122.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.1 | 2.0 | 2.2 | — | 1.9 | 122.9 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 1.5 | 1.5 | 1.6 | — | 1.4 | 122.9 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 2.1 | 2.1 | 2.2 | — | 0.9 | 122.9 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 1.9 | 1.9 | 1.9 | — | 1.8 | 122.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 2.0 | 122.9 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 2.1 | 2.1 | 2.2 | 1.0× | 2.0 | 122.9 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 2.1 | 2.1 | 2.1 | 1.0× | 1.9 | 122.9 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 0.9 | 0.9 | 0.9 | 0.4× | 0.8 | 122.9 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 12.7 | 12.6 | 12.8 | 5.9× | 12.6 | 122.9 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 122.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.6 | 1.6 | 1.7 | 1.2× | 1.5 | 122.9 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 13.9 | 13.6 | 14.2 | 10.7× | 13.8 | 122.9 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 20.4 | 19.5 | 20.9 | 15.7× | 20.8 | 122.9 |

#### Keys missing in de.json (200 keys, 3 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 1.4 | 1.3 | 1.4 | — | 1.2 | 122.9 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 14.1 | 13.9 | 14.2 | 10.0× | 13.9 | 122.9 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 21.0 | 20.7 | 22.5 | 15.0× | 22.1 | 122.9 |

#### Add one key to 8 locale files (200 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 2.8 | 2.7 | 2.8 | — | 3.1 | 122.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 15.6 | 15.3 | 16.0 | 5.6× | 15.4 | 122.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 18.7 | 17.8 | 19.6 | 6.7× | 19.2 | 122.9 |

#### SQLite: latest 8 sessions (400 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 1.3 | 1.3 | 1.4 | — | 1.2 | 122.9 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 1.1 | 1.1 | 1.1 | 0.8× | 1.0 | 122.9 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 11.5 | 11.5 | 11.6 | 8.6× | 11.5 | 122.9 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.2 | 122.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 2.1 | 2.1 | 2.3 | 1.6× | 1.9 | 122.9 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 11.5 | 11.4 | 11.9 | 8.8× | 11.5 | 122.9 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 7.2 | 6.0 | 7.3 | — | 5.9 | 122.9 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 7.0 | 6.7 | 7.1 | 1.0× | 5.8 | 122.9 |
| python script | 66 | 0 | 66 | +230% | all files identical | 21.1 | 20.8 | 21.2 | 2.9× | 20.8 | 122.9 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 31.6 | 30.4 | 33.2 | 4.4× | 26.1 | 122.9 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 5.0 | 4.8 | 5.1 | 0.7× | 5.6 | 122.9 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 7.2 | 7.1 | 7.5 | 1.0× | 8.4 | 122.9 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 2.5 | 2.5 | 2.5 | — | 2.4 | 122.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 2.6 | 2.5 | 2.6 | 1.0× | 2.4 | 122.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 1.5 | 1.4 | 1.5 | 0.6× | 1.3 | 122.9 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 3.0 | 2.9 | 3.0 | — | 3.9 | 122.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 1.6 | 1.6 | 1.7 | 0.6× | 1.4 | 122.9 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.4 | 2.3 | 2.4 | — | 2.3 | 122.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.3 | 2.3 | 2.4 | 1.0× | 2.3 | 122.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.1 | 1.1 | 1.1 | 0.5× | 0.9 | 122.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 12.1 | 12.0 | 12.2 | — | 11.3 | 122.9 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.2 | 8.1 | 8.4 | — | 8.1 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.3 | 9.2 | 9.4 | — | 10.9 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 9.2 | 9.2 | 9.3 | — | 9.9 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 130 | 138 | — | 100% | 12.0 | 12.0 | 12.0 | — | 11.2 | 122.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 8.1 | 8.0 | 8.1 | — | 7.9 | 122.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 9.3 | 9.2 | 9.4 | — | 10.8 | 122.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 9.2 | 9.1 | 9.3 | — | 9.8 | 122.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 1.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 12.6 | 11.3 | 12.7 | — | 21.8 | 129.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 9.8 | 9.5 | 10.1 | — | 18.8 | 129.0 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 11.1 | 10.4 | 11.9 | 1.1× | 26.6 | 129.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 24.0 | 23.6 | 24.4 | 2.5× | 39.0 | 129.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 36.2 | 36.0 | 36.5 | — | 35.0 | 129.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 34.0 | 33.7 | 34.7 | 3.5× | 33.5 | 129.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 3.2 | 3.2 | 3.2 | — | 3.1 | 132.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.2 | 3.1 | 3.2 | — | 3.0 | 132.5 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 1.6 | 1.5 | 1.6 | — | 1.4 | 132.5 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 3.1 | 3.0 | 3.1 | — | 1.9 | 132.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 2.0 | 2.0 | 2.0 | — | 1.9 | 132.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 3.1 | 3.1 | 3.2 | — | 3.0 | 132.5 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 3.1 | 3.1 | 3.2 | 1.0× | 3.0 | 132.5 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 3.1 | 3.1 | 3.1 | 1.0× | 3.0 | 132.5 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 1.2 | 1.2 | 1.2 | 0.4× | 1.0 | 132.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 13.2 | 13.0 | 13.4 | 4.2× | 13.1 | 132.5 |

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 1.2 | 1.2 | 1.2 | — | 1.0 | 132.5 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 1.6 | 1.6 | 1.6 | 1.3× | 1.5 | 132.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 13.7 | 13.6 | 14.4 | 11.2× | 13.7 | 132.5 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 19.9 | 19.1 | 20.6 | 16.3× | 20.4 | 132.5 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 3.3 | 3.2 | 3.4 | — | 3.1 | 132.5 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 15.5 | 15.2 | 15.6 | 4.7× | 15.3 | 132.5 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 22.1 | 21.1 | 23.8 | 6.7× | 23.1 | 132.5 |

#### Add one key to 8 locale files (3,000 keys each)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 7.4 | 7.1 | 7.6 | — | 8.2 | 132.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 26.4 | 25.9 | 26.8 | 3.6× | 26.2 | 132.5 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 30.8 | 29.3 | 32.1 | 4.2× | 31.4 | 132.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 1.3 | 1.3 | 1.4 | — | 1.2 | 132.5 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 1.1 | 1.1 | 1.1 | 0.9× | 1.0 | 132.5 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 11.5 | 11.4 | 11.6 | 8.7× | 11.4 | 132.5 |

#### SQLite: tables with row counts

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 4.7 | 4.6 | 4.7 | — | 4.5 | 132.5 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 11.1 | 10.9 | 11.2 | 2.4× | 10.8 | 132.5 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 14.8 | 14.8 | 15.1 | 3.2× | 14.8 | 132.5 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 64.3 | 34.6 | 66.7 | — | 72.0 | 133.4 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 64.0 | 32.8 | 67.1 | 1.0× | 71.8 | 133.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 85.1 | 82.5 | 85.7 | 1.3× | 84.6 | 133.4 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 235 | 225 | 243 | 3.7× | 129 | 133.4 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 43.2 | 41.6 | 44.5 | 0.7× | 43.9 | 133.4 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 43.3 | 42.3 | 43.5 | 0.7× | 63.6 | 133.4 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.9 | 7.8 | 7.9 | — | 10.0 | 133.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.9 | 7.8 | 8.0 | 1.0× | 10.1 | 133.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 6.9 | 6.6 | 7.0 | 0.9× | 8.9 | 133.4 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 9.8 | 9.6 | 9.9 | — | 15.7 | 133.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.1 | 7.8 | 8.4 | 0.8× | 10.2 | 133.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.0 | 2.9 | 3.1 | — | 3.5 | 133.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 2.9 | 3.0 | 1.0× | 3.5 | 133.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.7 | 1.8 | 0.6× | 1.8 | 133.4 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 16.9 | 16.9 | 17.0 | — | 16.2 | 133.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.4 | 10.3 | 10.5 | — | 10.2 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.6 | 11.5 | 11.9 | — | 13.6 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 11.5 | 11.4 | 11.5 | — | 12.7 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 16.9 | 16.8 | 17.0 | — | 16.2 | 133.5 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 10.4 | 10.3 | 10.5 | — | 10.2 | 133.5 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 11.6 | 11.5 | 11.7 | — | 13.5 | 133.5 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 11.5 | 11.3 | 11.5 | — | 12.7 | 133.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57963?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 73 | 79 | — | PID found | 2.3 | 2.2 | 2.3 | — | 2.1 | 133.5 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | — | PID found | 4.2 | 4.1 | 4.2 | — | 4.0 | 133.5 |

#### Free a port: kill the listener until the port accepts no connection

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 15.0 | 14.8 | 15.1 | — | 4.7 | 133.5 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 13.1 | 11.3 | 15.3 | 0.9× | 6.6 | 133.5 |

#### Serve a fixture directory: start → first HTTP 200

**linux x86_64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | — | 200 OK | 1.6 | 1.5 | 1.6 | — | 1.5 | 133.5 |
| python -m http.server | 11 | 35 | 46 | — | 200 OK | 38.2 | 37.5 | 38.6 | — | 39.1 | 133.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 27.2 | 25.3 | 27.8 | — | 29.5 | 133.5 |

#### Wait until a server answers

**linux x86_64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 755 | 755 | 755 | — | 3.4 | 133.5 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,019 | 1,018 | 1,021 | — | 18.7 | 133.5 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 744 | 742 | 746 | — | 43.1 | 133.5 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 847 | 846 | 848 | — | 46.1 | 133.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 748 | 747 | 749 | — | 46.7 | 133.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | — | 4/4 PNGs | 449 | 427 | 531 | — | 624 | 221.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 1,182 | 1,160 | 1,184 | — | 1,831 | 214.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 300 | 296 | 308 | — | 500 | 219.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 629 | 617 | 630 | — | 924 | 210.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
