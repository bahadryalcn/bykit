# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.36; commit: 91f2693; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.2 | 4.8 |
| rg --version | 4.9 | 4.3 |
| git --version | 10.0 | 7.7 |
| python -c pass | 26.6 | 20.3 |
| node -e 0 | 48.9 | 44.0 |
| bash -c : | 4.3 | 3.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 79.3 | 71.5 | 86.1 | — | 48.6 | 4.4 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 76.2 | 63.8 | 84.0 | 1.0× | 48.1 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 228 | 205 | 249 | — | 197 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 426 | 376 | 484 | — | 412 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 8.7 | 8.4 | 9.1 | — | 5.3 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 42.1 | 41.3 | 42.4 | — | 41.1 | 15.2 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 27.7 | 27.4 | 28.2 | 3.2× | 26.1 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 8.7 | 8.5 | 9.0 | — | 5.3 | 4.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 35.1 | 34.0 | 38.4 | — | 32.9 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 47.1 | 45.5 | 48.9 | 5.4× | 44.1 | 17.7 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 27.4 | 26.6 | 27.9 | 3.2× | 24.4 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 10.2 | 9.3 | 11.8 | — | 8.2 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.6 | 9.2 | 9.9 | — | 8.0 | 5.7 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 12.1 | 10.8 | 15.9 | 1.3× | 8.5 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 15.5 | 13.3 | 21.7 | 1.6× | 19.3 | 8.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 11.6 | 11.4 | 13.7 | — | 10.4 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 11.0 | 10.5 | 18.2 | 1.2× | 10.9 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 7.8 | 6.9 | 12.7 | — | 6.9 | 5.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.5 | 7.2 | 8.9 | — | 5.9 | 5.7 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 6.4 | 4.3 | 7.6 | — | 3.8 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 7.9 | 5.6 | 10.1 | — | 5.3 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 8.0 | 6.3 | 9.8 | — | 6.0 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 10.0 | 7.7 | 11.2 | — | 6.8 | 5.5 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 7.6 | 6.8 | 8.0 | 0.8× | 5.4 | 5.5 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 8.4 | 6.9 | 12.8 | 0.8× | 6.5 | 5.6 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 6.6 | 4.8 | 8.6 | 0.7× | 4.0 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 29.7 | 25.7 | 33.9 | 3.0× | 27.9 | 14.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.3 | 6.0 | 11.0 | — | 6.0 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 7.3 | 6.2 | 10.3 | 0.7× | 5.6 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 36.8 | 29.6 | 41.2 | 3.6× | 32.6 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 53.4 | 46.7 | 62.1 | 5.2× | 53.7 | 43.3 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 9.5 | 7.2 | 10.6 | — | 6.3 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 33.9 | 29.4 | 41.7 | 3.5× | 32.2 | 14.1 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 51.9 | 45.3 | 52.9 | 5.4× | 48.3 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.1 | 11.6 | 18.1 | — | 12.0 | 5.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 35.6 | 32.3 | 41.4 | 2.5× | 32.8 | 14.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 47.6 | 43.1 | 49.1 | 3.4× | 44.6 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 9.9 | 7.6 | 10.3 | — | 6.2 | 4.7 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 18.5 | 14.8 | 20.8 | 1.9× | 14.0 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 33.9 | 28.6 | 36.9 | 3.4× | 31.3 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 8.2 | 6.1 | 10.9 | — | 5.6 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 36.2 | 27.4 | 40.7 | 4.4× | 29.1 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 36.9 | 25.0 | 39.1 | 4.5× | 31.8 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 32.5 | 28.2 | 37.9 | — | 32.1 | 6.3 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 33.8 | 24.1 | 37.3 | 1.0× | 29.3 | 6.3 |
| python script | 66 | 0 | 66 | +230% | all files identical | 54.9 | 41.4 | 59.9 | 1.7× | 49.9 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 85.3 | 75.3 | 91.1 | 2.6× | 74.0 | 16.3 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 32.4 | 27.1 | 38.8 | 1.0× | 33.1 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 40.8 | 29.3 | 45.6 | 1.3× | 37.8 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 19.7 | 15.3 | 21.6 | — | 15.9 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 23.9 | 16.1 | 25.3 | 1.2× | 19.0 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.3 | 11.5 | 16.0 | 0.6× | 10.9 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 20.6 | 16.6 | 24.2 | — | 27.5 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.5 | 11.6 | 16.0 | 0.6× | 11.1 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.8 | 14.2 | 20.2 | — | 15.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 20.4 | 14.6 | 24.4 | 1.1× | 17.0 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.8 | 9.4 | 15.1 | 0.6× | 9.4 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 38.3 | 33.8 | 42.5 | — | 32.2 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 30.6 | 27.8 | 38.0 | — | 27.3 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 35.2 | 27.4 | 37.8 | — | 32.8 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 34.1 | 26.0 | 36.6 | — | 32.0 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 50.9 | 34.4 | 54.9 | — | 34.8 | 12.9 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 29.8 | 24.9 | 34.0 | — | 24.9 | 12.9 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 36.4 | 27.4 | 38.7 | — | 31.5 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 41.7 | 27.9 | 48.4 | — | 35.5 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 5.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 61.9 | 53.7 | 65.0 | — | 106 | 7.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 53.5 | 49.3 | 54.4 | — | 100.0 | 6.6 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 59.8 | 46.3 | 62.0 | 1.1× | 115 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 69.3 | 52.5 | 88.1 | 1.3× | 124 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 733 | 688 | 755 | — | 720 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 746 | 656 | 787 | 13.9× | 731 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 10.4 | 8.7 | 15.1 | — | 7.8 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.3 | 8.6 | 13.0 | — | 8.0 | 6.2 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 6.1 | 5.4 | 8.4 | — | 3.6 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 10.3 | 9.6 | 12.6 | — | 7.8 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 8.2 | 6.9 | 10.1 | — | 5.7 | 4.9 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 13.3 | 11.0 | 15.9 | — | 8.8 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 14.8 | 10.7 | 16.6 | 1.1× | 9.6 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 11.3 | 9.9 | 13.6 | 0.9× | 7.9 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 11.6 | 8.6 | 13.8 | 0.9× | 6.7 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 39.3 | 36.1 | 43.3 | 3.0× | 32.7 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 8.9 | 6.2 | 11.8 | — | 6.2 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 9.6 | 7.3 | 11.6 | 1.1× | 6.0 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 37.2 | 32.8 | 41.7 | 4.2× | 32.6 | 14.3 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 59.1 | 50.2 | 72.7 | 6.6× | 57.6 | 43.3 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 12.8 | 10.4 | 13.6 | — | 8.2 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 40.8 | 35.0 | 42.3 | 3.2× | 33.6 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 75.6 | 65.1 | 76.6 | 5.9× | 62.0 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 19.1 | 17.6 | 20.9 | — | 17.4 | 8.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 41.8 | 39.9 | 49.3 | 2.2× | 41.0 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 58.8 | 55.1 | 71.2 | 3.1× | 59.0 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 8.0 | 6.3 | 8.2 | — | 4.9 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 17.3 | 14.7 | 22.4 | 2.2× | 12.9 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 32.7 | 29.9 | 33.8 | 4.1× | 29.3 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 13.1 | 11.7 | 17.9 | — | 11.7 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 50.1 | 42.7 | 55.4 | 3.8× | 40.6 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 41.7 | 33.4 | 45.0 | 3.2× | 35.9 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 313 | 293 | 320 | — | 431 | 8.6 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 305 | 290 | 339 | 1.0× | 433 | 8.7 |
| python script | 66 | 0 | 66 | +214% | all files identical | 273 | 221 | 311 | 0.9× | 276 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 768 | 445 | 848 | 2.5× | 515 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 360 | 334 | 433 | 1.2× | 355 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 299 | 263 | 406 | 1.0× | 370 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 32.4 | 31.5 | 35.9 | — | 43.5 | 8.7 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 35.5 | 31.5 | 37.0 | 1.1× | 41.4 | 8.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 30.3 | 27.1 | 36.5 | 0.9× | 40.2 | 8.7 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 50.4 | 44.8 | 56.7 | — | 80.7 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 31.6 | 30.8 | 32.5 | 0.6× | 41.4 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.7 | 16.0 | 20.0 | — | 16.3 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.6 | 16.0 | 17.7 | 0.9× | 15.0 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.2 | 11.0 | 13.0 | 0.6× | 9.4 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 51.4 | 40.7 | 59.9 | — | 43.6 | 12.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 30.3 | 25.8 | 45.5 | — | 28.2 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 43.8 | 35.4 | 46.2 | — | 46.5 | 12.6 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 36.0 | 33.0 | 49.4 | — | 45.3 | 12.9 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 39.4 | 34.9 | 40.6 | — | 32.8 | 12.8 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 27.7 | 25.3 | 36.3 | — | 26.0 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 34.7 | 32.8 | 36.8 | — | 42.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 35.3 | 31.1 | 36.1 | — | 40.1 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49202?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 11.1 | 6.9 | 11.6 | — | 6.0 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 64 | 81 | — | PID found | 48.6 | 20.2 | 52.9 | — | 19.6 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 13.0 | 10.4 | 15.4 | — | 7.8 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 38.5 | 28.1 | 66.1 | 3.0× | 34.8 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 53 | 62 | — | 200 OK | 20.5 | 9.0 | 35.7 | — | 9.6 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,009 | 20,007 | 20,023 | — | 97.4 | 22.6 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 126 | 93.5 | 214 | — | 101 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 976 | 775 | 1,013 | — | 8.9 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,271 | 1,091 | 1,284 | — | 59.5 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 951 | 920 | 1,018 | — | 101 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 996 | 876 | 1,128 | — | 102 | 25.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 932 | 840 | 994 | — | 99.0 | 25.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 157 | 199 | — | 4/4 PNGs | 2,244 | 2,010 | 2,301 | — | 2,224 | 190.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,561 | 3,484 | 3,699 | — | 4,130 | 187.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,230 | 1,096 | 1,262 | — | 1,817 | 188.1 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,842 | 1,731 | 2,167 | — | 2,257 | 182.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
