# bykit vs the usual tools: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; sqlite3: 3.53.4 2026-07-24 19:02:57 bf7c7f30031888f4e796e429ab3978879485813aaca6f641c7b33e4e09459bcc (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 159.0.8154.59; Playwright's browser: Google Chrome Google Chrome 159.0.8154.59
- not installed, so not measured: fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

#### Floor: process startup alone

**macos arm64, GitHub-hosted runner**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 4.0 | 3.8 |
| rg --version | 3.6 | 3.3 |
| git --version | 6.2 | 6.1 |
| python -c pass | 17.5 | 16.3 |
| node -e 0 | 35.3 | 34.5 |
| bash -c : | 3.6 | 3.5 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macos arm64, GitHub-hosted runner**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 48.7 | 48.3 | 51.3 | — | 31.4 | 4.5 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 48.9 | 44.1 | 62.0 | 1.0× | 31.6 | 4.5 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 143 | 140 | 149 | — | 128 | 13.0 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 319 | 303 | 368 | — | 308 | 42.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 6.5 | 6.1 | 8.1 | — | 4.3 | 5.0 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 36.6 | 31.6 | 37.8 | — | 33.1 | 15.5 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 23.5 | 21.0 | 25.2 | 3.6× | 21.1 | 14.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macos arm64, GitHub-hosted runner**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 5.9 | 5.8 | 5.9 | — | 3.8 | 4.9 |
| python tomllib + tomli_w script | 51 | 0 | 51 | — | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 25.8 | 25.4 | 26.7 | — | 24.1 | 15.5 |
| python tomlkit script | 69 | 0 | 69 | +109% | 100% (no damage) | 35.3 | 35.0 | 35.5 | 6.0× | 33.5 | 17.6 |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 20.2 | 19.9 | 20.4 | 3.4× | 18.2 | 14.0 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 6.8 | 6.6 | 7.4 | — | 5.7 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 6.7 | 6.4 | 6.9 | — | 5.6 | 5.9 |
| rg -n | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 10.1 | 9.9 | 10.1 | 1.5× | 5.8 | 4.7 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 8.1 | 7.9 | 8.3 | 1.2× | 9.0 | 8.1 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | — | 0/9 runs | 8.7 | 8.5 | 8.8 | — | 7.4 | 1.6 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +33% | 9/9 runs | 8.0 | 7.8 | 8.1 | 1.2× | 6.9 | 1.6 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 5.1 | 4.9 | 5.3 | — | 3.9 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.1 | 4.7 | 5.5 | — | 3.9 | 5.6 |
| cat | 5 | 12,154 | 12,159 | — | 100% | 2.8 | 2.7 | 3.1 | — | 1.8 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | — | 100% | 3.7 | 3.5 | 4.4 | — | 2.8 | 1.5 |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 4.8 | 4.4 | 5.1 | — | 3.5 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 402 | 414 | base | 9/9 runs | 5.8 | 5.2 | 6.2 | — | 4.2 | 5.5 |
| bykit read --symbol --no-line-numbers | 17 | 398 | 415 | +0% | 8/8 runs | 4.9 | 4.7 | 5.4 | 0.9× | 3.9 | 5.6 |
| bykit read -cs | 12 | 402 | 414 | +0% | 9/9 runs | 4.8 | 4.7 | 5.2 | 0.8× | 3.9 | 5.6 |
| sed -n method | 19 | 398 | 417 | +1% | 9/9 runs | 3.7 | 3.3 | 4.5 | 0.6× | 2.7 | 1.5 |
| python script | 60 | 398 | 458 | +11% | 9/9 runs | 20.4 | 19.2 | 22.5 | 3.5× | 18.9 | 13.8 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 4.5 | 4.4 | 4.6 | — | 3.1 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 4.2 | 4.1 | 4.3 | 0.9× | 3.2 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 20.9 | 20.2 | 21.1 | 4.6× | 19.2 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 35.8 | 34.9 | 39.2 | 7.9× | 35.7 | 43.2 |

#### Keys missing in de.json (200 keys, 3 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 4.6 | 4.5 | 4.6 | — | 3.4 | 4.0 |
| python script | 60 | 14 | 74 | +185% | 9/9 runs | 21.0 | 20.3 | 28.2 | 4.5× | 20.3 | 14.4 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 35.9 | 35.2 | 36.5 | 7.8× | 37.1 | 43.4 |

#### Add one key to 8 locale files (200 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 9.6 | 8.7 | 10.8 | — | 7.5 | 5.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 29.8 | 26.0 | 31.0 | 3.1× | 26.3 | 14.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.9 | 37.8 | 44.5 | 4.6× | 41.0 | 41.1 |

#### SQLite: latest 8 sessions (400 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 90 | 113 | base | 9/9 runs | 7.9 | 5.0 | 8.0 | — | 4.0 | 4.8 |
| sqlite3 -readonly | 24 | 99 | 123 | +9% | 9/9 runs | 15.1 | 10.6 | 15.5 | 1.9× | 10.0 | 8.4 |
| python script | 55 | 124 | 179 | +58% | 9/9 runs | 28.6 | 20.0 | 28.9 | 3.6× | 22.0 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 7.8 | 4.7 | 8.1 | — | 3.8 | 4.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 9/9 runs | 29.5 | 21.1 | 31.3 | 3.8× | 20.1 | 8.4 |
| python script | 71 | 8 | 79 | +259% | 9/9 runs | 27.5 | 20.6 | 28.1 | 3.5× | 20.9 | 14.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 19.5 | 18.1 | 21.3 | — | 16.6 | 6.4 |
| bykit replace --apply --quiet | 12 | 10 | 22 | +10% | all files identical | 19.2 | 18.3 | 19.8 | 1.0× | 16.7 | 6.4 |
| python script | 66 | 0 | 66 | +230% | all files identical | 32.0 | 30.9 | 32.9 | 1.6× | 29.7 | 15.0 |
| python script (temp + fsync) | 93 | 0 | 93 | +365% | all files identical | 42.0 | 41.0 | 44.7 | 2.2× | 38.6 | 16.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 20.3 | 19.3 | 20.7 | 1.0× | 19.9 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 22.7 | 21.5 | 22.9 | 1.2× | 20.2 | 4.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 11.9 | 11.4 | 12.3 | — | 10.2 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 12.1 | 11.8 | 12.4 | 1.0× | 10.3 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 8.3 | 8.0 | 8.6 | 0.7× | 6.8 | 8.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 14.3 | 13.3 | 15.2 | — | 19.8 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 9.8 | 8.9 | 10.4 | 0.7× | 8.0 | 8.1 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 10.7 | 10.3 | 10.9 | — | 9.0 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 10.6 | 10.1 | 10.8 | 1.0× | 9.0 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 7.5 | 7.2 | 7.8 | 0.7× | 6.0 | 8.0 |

#### Run a failing test suite (300 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 27.1 | 24.1 | 30.9 | — | 20.7 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 16.7 | 16.4 | 17.5 | — | 14.8 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 20.0 | 19.0 | 21.8 | — | 19.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | — | 86% | 19.5 | 19.1 | 22.4 | — | 19.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 151 | 159 | — | 100% | 35.2 | 23.3 | 37.7 | — | 26.2 | 12.8 |
| raw output | 4 | 6,033 | 6,037 | — | 100% | 18.9 | 16.8 | 21.9 | — | 17.0 | 12.8 |
| | tail -40 ¹ | 12 | 792 | 804 | — | 14% | 24.5 | 20.2 | 27.2 | — | 23.0 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | — | 86% | 24.9 | 19.6 | 32.2 | — | 24.6 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 44.5 | 36.2 | 50.4 | — | 79.0 | 7.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 38.4 | 34.3 | 51.0 | — | 81.0 | 6.8 |
| rg -n | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 36.5 | 32.3 | 46.5 | 0.9× | 81.3 | 5.0 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 41.5 | 35.8 | 61.6 | 1.1× | 89.5 | 39.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | — | 0/9 runs | 628 | 547 | 688 | — | 616 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 9/9 runs | 585 | 540 | 629 | 15.2× | 583 | 1.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 6.8 | 6.5 | 9.7 | — | 5.6 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.5 | 6.9 | 10.1 | — | 5.8 | 6.1 |
| cat | 5 | 72,294 | 72,299 | — | 100% | 5.4 | 3.6 | 6.5 | — | 2.4 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | — | 100% | 8.1 | 7.3 | 10.8 | — | 6.5 | 1.5 |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 5.5 | 4.7 | 6.3 | — | 4.0 | 4.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 430 | 442 | base | 9/9 runs | 9.9 | 7.2 | 10.6 | — | 6.2 | 6.0 |
| bykit read --symbol --no-line-numbers | 17 | 424 | 441 | -0% | 8/8 runs | 9.8 | 7.2 | 9.9 | 1.0× | 5.9 | 6.0 |
| bykit read -cs | 12 | 430 | 442 | +0% | 9/9 runs | 9.9 | 7.2 | 10.3 | 1.0× | 6.0 | 6.0 |
| sed -n method | 19 | 424 | 443 | +0% | 9/9 runs | 9.0 | 6.8 | 9.4 | 0.9× | 5.3 | 1.5 |
| python script | 60 | 424 | 484 | +10% | 9/9 runs | 26.4 | 23.0 | 29.7 | 2.7× | 22.9 | 15.0 |

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 7.4 | 4.7 | 7.9 | — | 3.7 | 4.0 |
| jq | 5 | 59 | 64 | -2% | 9/9 runs | 5.4 | 4.4 | 8.0 | 0.7× | 3.8 | 2.6 |
| python -c | 25 | 59 | 84 | +29% | 9/9 runs | 25.2 | 21.5 | 29.2 | 3.4× | 22.0 | 14.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 43.6 | 37.0 | 54.7 | 5.9× | 39.9 | 43.2 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 7.0 | 6.7 | 7.4 | — | 5.5 | 5.9 |
| python script | 60 | 174 | 234 | +26% | 9/9 runs | 24.6 | 24.1 | 25.1 | 3.5× | 22.4 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 42.1 | 40.1 | 42.8 | 6.0× | 41.1 | 44.5 |

#### Add one key to 8 locale files (3,000 keys each)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 15.4 | 13.9 | 16.1 | — | 12.9 | 8.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 36.9 | 35.0 | 37.8 | 2.4× | 33.9 | 15.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 49.3 | 48.1 | 58.9 | 3.2× | 48.3 | 45.7 |

#### SQLite: latest 8 sessions (200,000 rows)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 106 | 129 | base | 9/9 runs | 5.2 | 4.9 | 5.9 | — | 3.7 | 4.8 |
| sqlite3 -readonly | 24 | 115 | 139 | +8% | 9/9 runs | 12.2 | 10.9 | 14.4 | 2.4× | 9.8 | 8.4 |
| python script | 55 | 140 | 195 | +51% | 9/9 runs | 22.6 | 20.8 | 23.8 | 4.4× | 20.5 | 14.7 |

#### SQLite: tables with row counts

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 9.7 | 9.5 | 9.8 | — | 8.0 | 7.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 9/9 runs | 32.5 | 31.9 | 34.1 | 3.3× | 28.6 | 8.4 |
| python script | 71 | 9 | 80 | +248% | 9/9 runs | 28.4 | 26.2 | 29.0 | 2.9× | 25.3 | 16.7 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 195 | 177 | 204 | — | 256 | 8.8 |
| bykit replace --apply --quiet | 12 | 11 | 23 | +10% | all files identical | 188 | 178 | 194 | 1.0× | 258 | 8.8 |
| python script | 66 | 0 | 66 | +214% | all files identical | 184 | 169 | 212 | 0.9× | 176 | 15.3 |
| python script (temp + fsync) | 93 | 0 | 93 | +343% | all files identical | 301 | 279 | 343 | 1.5× | 267 | 16.4 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 241 | 224 | 252 | 1.2× | 232 | 1.9 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 193 | 184 | 226 | 1.0× | 233 | 5.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 16.8 | 14.9 | 21.6 | — | 19.1 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 16.2 | 15.7 | 17.4 | 1.0× | 19.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.1 | 11.8 | 13.2 | 0.8× | 16.0 | 8.5 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 23.8 | 21.9 | 27.7 | — | 40.4 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.3 | 16.5 | 19.1 | 0.7× | 20.2 | 8.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 11.5 | 11.3 | 12.1 | — | 10.7 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 11.6 | 11.1 | 12.1 | 1.0× | 10.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.4 | 7.8 | 8.7 | 0.7× | 6.8 | 8.6 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 161 | 169 | — | 100% | 31.8 | 29.2 | 37.3 | — | 25.9 | 12.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 19.6 | 18.9 | 20.2 | — | 17.5 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 25.7 | 24.2 | 30.0 | — | 28.2 | 12.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | — | 86% | 23.6 | 22.8 | 24.0 | — | 26.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 38.6 | 27.8 | 45.7 | — | 27.7 | 12.9 |
| raw output | 4 | 108,041 | 108,045 | — | 100% | 21.4 | 20.2 | 28.8 | — | 19.0 | 12.8 |
| | tail -40 ¹ | 12 | 872 | 884 | — | 14% | 32.1 | 25.9 | 44.0 | — | 31.9 | 12.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | — | 86% | 26.8 | 24.0 | 29.1 | — | 28.8 | 12.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 49198?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 69 | 75 | — | PID found | 6.0 | 5.7 | 6.5 | — | 4.5 | 3.6 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 62 | 79 | — | PID found | 18.8 | 15.4 | 19.6 | — | 15.1 | 1.8 |

#### Free a port: kill the listener until the port accepts no connection

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 8/8 | 9.6 | 7.3 | 13.8 | — | 7.5 | 3.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 8/8 | 24.4 | 22.5 | 26.6 | 2.5× | 24.5 | 1.9 |

#### Serve a fixture directory: start → first HTTP 200

**macos arm64, GitHub-hosted runner**

7 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 53 | 62 | — | 200 OK | 25.0 | 6.6 | 34.1 | — | 8.0 | 3.7 |
| python -m http.server | 11 | 0 | 11 | — | FAILED in 8 of 8 runs | 20,013 | 20,007 | 20,016 | — | 68.5 | 22.5 |
| node inline server | 227 | 13 | 240 | — | 200 OK | 246 | 76.3 | 300 | — | 85.5 | 45.5 |

#### Wait until a server answers

**macos arm64, GitHub-hosted runner**

7 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | — | 200 OK | 893 | 765 | 987 | — | 6.5 | 3.8 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | — | 200 OK | 1,255 | 1,121 | 1,291 | — | 40.9 | 7.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | — | 200 OK | 960 | 851 | 978 | — | 84.0 | 7.9 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | — | 200 OK | 912 | 882 | 960 | — | 81.8 | 25.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | — | 200 OK | 994 | 874 | 1,019 | — | 82.1 | 25.5 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 157 | 199 | — | 4/4 PNGs | 1,845 | 1,624 | 2,197 | — | 1,666 | 191.0 |
| Python Playwright script ¹ | 139 | 4 | 143 | — | 4/4 PNGs | 3,080 | 2,638 | 3,219 | — | 3,022 | 189.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 1,152 | 1,061 | 1,229 | — | 1,750 | 188.7 |
| Python Playwright script ¹ | 143 | 43 | 186 | — | 100% | 1,837 | 1,630 | 1,879 | — | 2,095 | 182.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
