# bykit vs the usual tools: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.2; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; sqlite3: 3.54.0 2026-04-09 12:25:13 8fa8248e303219400c646a885e36dfc52eae33d83f4412e3f369b2be5373aapl (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**macOS, Apple M5 Pro**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.5 | 4.6 |
| rg --version | 4.4 | 4.1 |
| git --version | 7.0 | 6.5 |
| python -c pass | 22.5 | 21.8 |
| node -e 0 | 41.5 | 38.9 |
| bash -c : | 4.7 | 4.2 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macOS, Apple M5 Pro**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 78.8 | 74.3 | 85.5 | — | 31.8 | 4.3 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 76.6 | 71.3 | 84.8 | 1.0× | 31.1 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 192 | 185 | 198 | 2.4× | 167 | 14.4 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 354 | 348 | 358 | 4.5× | 333 | 39.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 10.2 | 8.9 | 11.2 | — | 4.2 | 5.0 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.2 | 30.7 | 35.5 | 3.2× | 29.5 | 15.4 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 23.8 | 22.7 | 25.8 | 2.3× | 20.9 | 14.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 10.4 | 9.3 | 11.1 | — | 4.2 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 24.6 | 23.5 | 27.0 | 2.4× | 22.0 | 14.5 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 40.0 | 36.8 | 41.7 | 3.9× | 36.4 | 18.4 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 23.1 | 22.4 | 25.9 | 2.2× | 20.3 | 14.3 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 10.1 | 9.0 | 12.1 | — | 23.7 | 7.2 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 10.1 | 9.0 | 11.6 | 1.0× | 23.7 | 7.2 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 10.5 | 9.1 | 11.7 | 1.0× | 18.9 | 6.5 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 10.6 | 10.0 | 11.8 | 1.1× | 27.9 | 9.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 11.0 | 10.0 | 11.6 | 1.1× | 8.7 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 10.2 | 9.2 | 10.8 | 1.0× | 7.9 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 9.9 | 9.3 | 10.7 | — | 7.8 | 8.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 9.9 | 9.4 | 10.5 | 1.0× | 7.9 | 8.7 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 3.4 | 3.0 | 4.2 | 0.3× | 1.6 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 4.3 | 3.8 | 4.9 | 0.4× | 2.5 | 1.6 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 5.5 | 5.0 | 6.1 | 0.6× | 3.6 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 10.5 | 9.4 | 11.1 | — | 8.0 | 8.6 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 7.9 | 6.9 | 8.7 | 0.8× | 3.9 | 1.5 |
| python script | 60 | 527 | 587 | +25% | 100% | 23.2 | 22.2 | 25.0 | 2.2× | 20.7 | 14.3 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 6.0 | 5.6 | 6.7 | — | 3.4 | 4.1 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 3.8 | 3.1 | 4.2 | 0.6× | 1.7 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.0 | 4.6 | 5.8 | 0.8× | 3.2 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 24.9 | 23.5 | 27.0 | 4.1× | 22.1 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 44.2 | 41.7 | 46.9 | 7.4× | 42.3 | 39.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 6.1 | 5.4 | 6.8 | — | 3.5 | 4.3 |
| python script | 60 | 14 | 74 | +185% | 100% | 24.9 | 23.4 | 26.3 | 4.1× | 21.9 | 14.6 |
| node -e | 40 | 14 | 54 | +108% | 100% | 45.1 | 40.9 | 46.9 | 7.4× | 43.1 | 40.0 |

#### Add one key to 8 locale files (200 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 13.4 | 12.6 | 13.9 | — | 10.1 | 5.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 28.2 | 25.0 | 29.5 | 2.1× | 24.2 | 14.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 42.9 | 40.4 | 44.5 | 3.2× | 40.3 | 37.9 |

#### SQLite: latest 8 sessions (400 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 5.9 | 5.0 | 6.9 | — | 3.4 | 4.9 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 6.6 | 5.3 | 7.2 | 1.1× | 3.0 | 2.9 |
| python script | 55 | 124 | 179 | +41% | 100% | 26.4 | 24.6 | 27.7 | 4.5× | 23.2 | 15.5 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 5.7 | 5.0 | 6.2 | — | 3.4 | 4.9 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 12.7 | 10.9 | 13.6 | 2.2× | 5.8 | 3.0 |
| python script | 71 | 8 | 79 | +259% | 100% | 25.3 | 24.3 | 27.5 | 4.4× | 22.7 | 15.6 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 157 | 167 | base | all files identical | 26.5 | 24.5 | 27.5 | — | 50.4 | 7.2 |
| python script | 66 | 0 | 66 | -60% | all files identical | 35.1 | 33.0 | 36.8 | 1.3× | 31.7 | 15.1 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -87% | all files identical | 23.0 | 21.6 | 24.9 | 0.9× | 22.1 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -87% | all files identical | 25.3 | 22.4 | 27.0 | 1.0× | 36.7 | 6.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 15.8 | 14.0 | 17.6 | — | 19.1 | 8.5 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 9.8 | 9.1 | 11.5 | 0.6× | 7.9 | 8.3 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 10.5 | 9.5 | 11.8 | 0.7× | 8.3 | 8.4 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 159 | 167 | base | 100% | 29.3 | 28.4 | 31.9 | — | 25.3 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +3516% | 100% | 23.0 | 22.3 | 26.1 | 0.8× | 20.6 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +381% | 14% | 27.3 | 25.0 | 29.4 | 0.9× | 25.3 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -40% | 86% | 27.0 | 25.4 | 29.2 | 0.9× | 25.4 | 14.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | base | 100% | 30.3 | 28.4 | 32.4 | — | 25.7 | 14.4 |
| raw output | 4 | 6,033 | 6,037 | +3581% | 100% | 24.5 | 22.1 | 25.8 | 0.8× | 20.8 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +390% | 14% | 26.4 | 25.5 | 29.1 | 0.9× | 25.0 | 14.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -41% | 86% | 26.4 | 25.3 | 28.9 | 0.9× | 25.2 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.4s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 44.7 | 43.0 | 45.3 | 1.0× | 426 | 9.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 43.0 | 41.5 | 43.9 | — | 426 | 9.3 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 42.1 | 40.5 | 42.8 | 1.0× | 374 | 6.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 44.7 | 42.2 | 46.5 | 1.0× | 457 | 40.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 426 | 415 | 449 | 9.9× | 428 | 1.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 431 | 415 | 442 | 10.0× | 427 | 1.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 12.5 | 11.6 | 13.1 | — | 10.0 | 9.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 12.3 | 11.7 | 13.2 | 1.0× | 10.0 | 9.1 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 3.9 | 3.4 | 4.7 | 0.3× | 1.7 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 7.7 | 6.9 | 8.4 | 0.6× | 5.6 | 1.6 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 6.0 | 5.4 | 6.5 | 0.5× | 3.8 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 12.5 | 11.7 | 13.4 | — | 9.9 | 9.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 9.2 | 8.5 | 10.3 | 0.7× | 4.8 | 1.5 |
| python script | 60 | 561 | 621 | +18% | 100% | 23.7 | 22.2 | 25.6 | 1.9× | 21.0 | 15.2 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 6.4 | 5.5 | 6.9 | — | 3.4 | 4.1 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 4.0 | 3.4 | 4.6 | 0.6× | 1.7 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.4 | 4.9 | 6.1 | 0.8× | 3.2 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 25.5 | 23.7 | 26.7 | 4.0× | 22.1 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 44.2 | 41.3 | 45.8 | 6.9× | 42.1 | 39.9 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 8.5 | 7.5 | 9.1 | — | 5.3 | 6.5 |
| python script | 60 | 174 | 234 | +26% | 100% | 26.5 | 25.2 | 28.5 | 3.1× | 23.4 | 15.8 |
| node -e | 40 | 174 | 214 | +15% | 100% | 45.5 | 43.7 | 47.0 | 5.4× | 43.5 | 41.2 |

#### Add one key to 8 locale files (3,000 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.3 | 16.8 | 19.4 | — | 14.8 | 9.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 34.3 | 31.5 | 35.8 | 1.9× | 30.3 | 16.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.1 | 49.3 | 53.1 | 2.8× | 48.8 | 42.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 6.3 | 5.1 | 7.0 | — | 3.5 | 4.9 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 6.5 | 5.8 | 7.3 | 1.0× | 3.0 | 3.0 |
| python script | 55 | 140 | 195 | +36% | 100% | 26.8 | 24.9 | 28.6 | 4.2× | 23.3 | 15.5 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 10.5 | 9.9 | 11.7 | — | 7.8 | 7.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 24.8 | 23.0 | 25.8 | 2.4× | 17.3 | 11.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 31.0 | 29.1 | 32.8 | 3.0× | 27.8 | 17.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 168 | 178 | base | all files identical | 286 | 280 | 322 | — | 1,040 | 14.5 |
| python script | 66 | 0 | 66 | -63% | all files identical | 188 | 183 | 196 | 0.7× | 184 | 15.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -88% | all files identical | 293 | 280 | 296 | 1.0× | 287 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -88% | all files identical | 229 | 226 | 238 | 0.8× | 628 | 6.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 40.8 | 39.0 | 42.6 | — | 81.5 | 9.8 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 31.5 | 30.1 | 33.8 | 0.8× | 47.3 | 9.7 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 32.9 | 30.1 | 34.2 | 0.8× | 48.3 | 9.6 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 170 | 178 | base | 100% | 34.3 | 32.3 | 36.4 | — | 29.4 | 14.4 |
| raw output | 4 | 108,039 | 108,043 | +60598% | 100% | 26.8 | 24.0 | 28.5 | 0.8× | 22.6 | 14.5 |
| | tail -40 ¹ | 12 | 872 | 884 | +397% | 14% | 32.1 | 30.8 | 35.1 | 0.9× | 31.9 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -39% | 86% | 31.5 | 29.8 | 34.3 | 0.9× | 31.6 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 169 | 177 | base | 100% | 33.9 | 32.0 | 36.5 | — | 29.2 | 14.4 |
| raw output | 4 | 108,041 | 108,045 | +60942% | 100% | 27.5 | 24.6 | 28.7 | 0.8× | 22.9 | 14.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +399% | 14% | 33.2 | 30.8 | 34.6 | 1.0× | 32.4 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -38% | 86% | 32.0 | 30.1 | 34.1 | 0.9× | 31.7 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 64764?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 76 | 82 | base | PID found | 8.5 | 7.4 | 9.5 | — | 5.6 | 3.9 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 67 | 84 | +2% | PID found | 37.8 | 36.1 | 38.7 | 4.4× | 33.5 | 2.1 |

#### Free a port: kill the listener until the port accepts no connection

**macOS, Apple M5 Pro**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 9/9 | 11.5 | 10.8 | 13.9 | — | 9.1 | 4.0 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 9/9 | 43.2 | 42.4 | 44.3 | 3.8× | 40.6 | 2.4 |

#### Serve a fixture directory: start → first HTTP 200

**macOS, Apple M5 Pro**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 54 | 63 | base | 200 OK | 7.0 | 6.6 | 7.5 | — | 3.8 | 4.0 |
| python -m http.server | 11 | 35 | 46 | -27% | 200 OK | 80.1 | 76.0 | 82.2 | 11.5× | 55.1 | 24.1 |
| node inline server | 227 | 13 | 240 | +281% | 200 OK | 73.7 | 54.5 | 75.8 | 10.6× | 52.2 | 43.7 |

#### Wait until a server answers

**macOS, Apple M5 Pro**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 758 | 746 | 768 | — | 7.7 | 4.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,073 | 1,065 | 1,077 | 1.4× | 45.0 | 4.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 774 | 760 | 781 | 1.0× | 105 | 4.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 903 | 890 | 908 | 1.2× | 67.3 | 26.4 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 816 | 791 | 821 | 1.1× | 68.6 | 26.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 158 | 200 | base | 4/4 PNGs | 697 | 589 | 711 | — | 1,380 | 202.7 |
| Python Playwright script ¹ | 139 | 4 | 143 | -29% | 4/4 PNGs | 1,651 | 1,632 | 1,652 | 2.4× | 2,673 | 194.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 440 | 435 | 451 | — | 1,200 | 200.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 1,026 | 1,014 | 1,034 | 2.3× | 1,507 | 190.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
