# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 8.5 | 5.4 |
| rg --version | 8.8 | 5.5 |
| git --version | 13.9 | 10.0 |
| python -c pass | 32.2 | 28.3 |
| node -e 0 | 55.1 | 46.0 |
| bash -c : | 7.6 | 4.8 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 87.2 | 78.5 | 111 | — | 53.3 | 4.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 91.5 | 68.0 | 114 | 1.0× | 48.7 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 244 | 216 | 276 | — | 204 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 495 | 421 | 512 | — | 442 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 12.8 | 9.8 | 14.4 | — | 6.5 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 61.9 | 53.0 | 62.9 | — | 52.7 | 15.8 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 42.0 | 33.3 | 48.5 | 3.3× | 33.9 | 14.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 11.4 | 10.1 | 13.4 | — | 6.3 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 41.1 | 38.1 | 56.7 | — | 41.2 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 67.2 | 55.2 | 74.0 | 5.9× | 60.1 | 18.0 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 36.2 | 31.9 | 38.8 | 3.2× | 31.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 12.0 | 8.0 | 18.0 | — | 13.4 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 14.5 | 8.1 | 15.7 | — | 10.0 | 5.6 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.9 | 14.5 | 19.3 | 1.2× | 11.8 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 15.2 | 10.6 | 31.9 | 1.0× | 18.5 | 8.1 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 18.6 | 11.1 | 22.4 | — | 14.1 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 17.3 | 10.9 | 26.0 | 1.2× | 13.9 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 11.6 | 8.4 | 13.4 | — | 6.8 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.0 | 7.5 | 12.6 | — | 7.6 | 5.5 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 7.3 | 5.1 | 8.7 | — | 3.9 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 9.9 | 5.5 | 12.9 | — | 5.9 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 11.2 | 6.5 | 14.5 | — | 8.2 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.2 | 6.6 | 14.2 | — | 7.6 | 5.5 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 10.5 | 6.7 | 11.8 | 1.0× | 6.4 | 5.5 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 10.2 | 8.7 | 12.2 | 1.0× | 7.3 | 5.5 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 6.9 | 6.5 | 11.0 | 0.7× | 5.5 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 41.5 | 33.1 | 42.0 | 4.1× | 35.3 | 14.1 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 11.7 | 6.3 | 12.3 | — | 6.8 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 10.4 | 6.7 | 11.5 | 0.9× | 5.4 | 2.5 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 43.7 | 34.2 | 47.3 | 3.7× | 37.6 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 74.8 | 50.5 | 92.8 | 6.4× | 62.2 | 43.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.3 | 6.9 | 9.9 | — | 6.0 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 43.5 | 38.0 | 47.0 | 5.2× | 39.3 | 14.3 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 72.0 | 54.2 | 75.6 | 8.7× | 63.7 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.1 | 13.3 | 19.2 | — | 14.0 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 42.0 | 36.8 | 45.1 | 2.5× | 38.1 | 14.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 53.8 | 51.1 | 62.0 | 3.1× | 53.7 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 8.1 | 6.9 | 12.3 | — | 6.4 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 21.9 | 16.7 | 25.7 | 2.7× | 18.1 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 40.9 | 32.1 | 46.4 | 5.1× | 36.4 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 10.8 | 6.8 | 12.5 | — | 6.8 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 43.8 | 33.0 | 52.7 | 4.1× | 35.4 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 40.0 | 32.6 | 43.0 | 3.7× | 35.9 | 14.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 34.2 | 30.2 | 37.1 | — | 27.5 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 35.9 | 29.3 | 38.9 | 1.0× | 29.7 | 6.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 53.3 | 44.0 | 55.7 | 1.6× | 50.6 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 76.5 | 55.0 | 83.0 | 2.2× | 62.3 | 16.0 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 36.5 | 26.5 | 47.4 | 1.1× | 36.2 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 42.4 | 34.1 | 43.5 | 1.2× | 36.7 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.4 | 14.5 | 19.0 | — | 14.6 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 19.8 | 15.6 | 21.8 | 1.1× | 16.4 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.6 | 10.6 | 13.4 | 0.7× | 9.9 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 20.7 | 17.9 | 22.7 | — | 27.5 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.3 | 12.1 | 16.6 | 0.6× | 11.9 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.1 | 14.0 | 19.4 | — | 14.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 15.8 | 14.1 | 19.6 | 1.0× | 14.4 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.6 | 10.4 | 12.3 | 0.7× | 9.6 | 7.9 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 37.5 | 29.1 | 48.3 | — | 33.6 | 12.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 31.4 | 24.9 | 32.8 | — | 25.9 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 32.8 | 27.6 | 41.5 | — | 32.2 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 32.8 | 30.3 | 38.7 | — | 33.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 47.7 | 39.6 | 54.6 | — | 38.9 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 29.6 | 27.1 | 32.3 | — | 26.7 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 34.5 | 30.0 | 43.6 | — | 37.9 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 32.1 | 29.9 | 50.6 | — | 39.9 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 6.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 58.3 | 50.3 | 83.0 | — | 118 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 64.2 | 41.2 | 67.8 | — | 103 | 6.7 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 60.4 | 44.9 | 62.1 | 0.9× | 103 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 64.1 | 40.6 | 80.6 | 1.0× | 116 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 763 | 595 | 847 | — | 721 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 764 | 628 | 841 | 11.9× | 752 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 12.1 | 9.9 | 15.0 | — | 8.4 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.3 | 8.9 | 15.8 | — | 8.2 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.6 | 5.0 | 8.9 | — | 3.6 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 16.6 | 11.1 | 18.5 | — | 10.9 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 9.4 | 7.1 | 9.9 | — | 6.3 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.5 | 8.8 | 15.9 | — | 9.0 | 5.9 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 13.0 | 9.0 | 14.6 | 1.0× | 8.5 | 5.9 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 13.2 | 10.6 | 14.5 | 1.0× | 7.9 | 5.9 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 12.0 | 9.2 | 14.0 | 0.9× | 7.1 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 38.7 | 30.2 | 41.1 | 2.9× | 31.9 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 6.8 | 5.8 | 11.0 | — | 5.1 | 3.9 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.5 | 6.5 | 13.0 | 1.4× | 6.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 38.1 | 30.1 | 40.7 | 5.6× | 32.8 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 65.9 | 51.4 | 74.1 | 9.6× | 56.0 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 11.4 | 9.5 | 14.9 | — | 8.0 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 45.6 | 33.3 | 47.9 | 4.0× | 38.4 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 75.8 | 61.1 | 91.8 | 6.7× | 62.0 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 27.7 | 22.9 | 28.3 | — | 20.0 | 7.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 58.8 | 43.5 | 64.0 | 2.1× | 50.9 | 16.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 84.1 | 62.5 | 114 | 3.0× | 67.4 | 45.6 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 10.7 | 9.8 | 14.4 | — | 7.6 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 22.0 | 14.1 | 27.3 | 2.1× | 18.2 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 44.0 | 37.0 | 53.4 | 4.1× | 40.5 | 14.4 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 17.2 | 12.2 | 21.6 | — | 14.5 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 50.9 | 39.5 | 53.1 | 3.0× | 43.5 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 43.9 | 34.2 | 46.2 | 2.5× | 37.7 | 16.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 287 | 224 | 329 | — | 365 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 261 | 203 | 278 | 0.9× | 351 | 8.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 247 | 187 | 255 | 0.9× | 236 | 15.1 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 465 | 314 | 594 | 1.6× | 379 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 298 | 265 | 382 | 1.0× | 310 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 264 | 213 | 298 | 0.9× | 313 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.7 | 20.4 | 26.0 | — | 29.9 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 22.5 | 20.1 | 23.8 | 0.9× | 27.1 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.0 | 16.5 | 21.9 | 0.8× | 25.1 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 25.8 | 24.5 | 26.9 | — | 45.3 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 19.6 | 18.2 | 22.7 | 0.8× | 24.4 | 8.8 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.3 | 13.2 | 15.1 | — | 13.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.6 | 13.2 | 14.3 | 1.0× | 12.9 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.2 | 9.3 | 11.2 | 0.7× | 8.5 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 42.3 | 36.7 | 42.5 | — | 33.3 | 12.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 27.9 | 24.9 | 31.9 | — | 25.2 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 35.5 | 30.5 | 38.0 | — | 40.2 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 34.0 | 29.6 | 35.2 | — | 38.2 | 12.6 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 36.2 | 30.8 | 44.8 | — | 32.3 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 24.4 | 23.0 | 25.9 | — | 21.4 | 12.7 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 30.2 | 28.5 | 37.7 | — | 37.5 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 30.2 | 27.0 | 34.9 | — | 34.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49201?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 7.5 | 5.9 | 9.7 | — | 5.2 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 63 | 80 | — | PID found | 17.3 | 16.3 | 18.9 | — | 14.8 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 25.3 | 14.0 | 96.0 | — | 10.6 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 40.3 | 37.2 | 44.0 | 1.6× | 40.2 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 54 | 63 | — | 200 OK | 11.1 | 7.4 | 15.1 | — | 9.0 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,008 | 20,001 | 20,011 | — | 85.8 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 94.2 | 87.0 | 121 | — | 88.5 | 45.7 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 947 | 879 | 1,787 | — | 7.2 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,268 | 1,114 | 1,290 | — | 51.3 | 7.8 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 940 | 876 | 1,033 | — | 99.0 | 7.8 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 1,017 | 881 | 1,181 | — | 94.6 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 951 | 778 | 994 | — | 88.7 | 25.0 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 158 | 200 | — | 4/4 PNGs | 2,188 | 1,916 | 2,255 | — | 2,125 | 190.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,565 | 3,147 | 3,676 | — | 3,781 | 186.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,139 | 950 | 1,170 | — | 1,594 | 188.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,664 | 1,527 | 1,666 | — | 1,946 | 182.1 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
