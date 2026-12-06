# bykit vs the usual tools: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.3; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; sqlite3: 3.54.0 2026-04-09 12:25:13 8fa8248e303219400c646a885e36dfc52eae33d83f4412e3f369b2be5373aapl (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**macOS, Apple M5 Pro**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.8 | 5.0 |
| rg --version | 5.0 | 4.7 |
| git --version | 7.9 | 7.0 |
| python -c pass | 25.1 | 23.4 |
| node -e 0 | 43.0 | 38.9 |
| bash -c : | 5.1 | 4.7 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macOS, Apple M5 Pro**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 80.1 | 74.0 | 84.2 | — | 32.3 | 4.4 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 80.3 | 73.6 | 82.5 | 1.0× | 32.1 | 4.4 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 199 | 191 | 206 | 2.5× | 172 | 14.4 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 363 | 357 | 370 | 4.5× | 342 | 39.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 10.4 | 9.2 | 11.2 | — | 4.1 | 4.9 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 33.8 | 31.5 | 35.5 | 3.3× | 30.3 | 15.5 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 24.0 | 22.7 | 26.7 | 2.3× | 21.2 | 14.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 10.6 | 9.8 | 11.6 | — | 4.4 | 4.8 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 26.0 | 24.5 | 28.4 | 2.4× | 22.9 | 14.5 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 39.6 | 37.6 | 43.7 | 3.7× | 37.0 | 18.4 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 24.8 | 23.1 | 26.5 | 2.3× | 21.5 | 14.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 9.6 | 9.1 | 11.2 | — | 23.1 | 7.2 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 9.9 | 9.2 | 11.0 | 1.0× | 23.9 | 7.2 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 10.6 | 9.2 | 11.6 | 1.1× | 19.6 | 6.5 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 11.0 | 9.9 | 12.1 | 1.1× | 27.6 | 9.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 10.8 | 10.3 | 11.9 | 1.1× | 8.6 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 10.3 | 9.4 | 11.3 | 1.1× | 8.1 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 10.4 | 9.8 | 11.2 | — | 8.1 | 8.6 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 10.6 | 9.8 | 11.8 | 1.0× | 8.2 | 8.6 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 3.9 | 3.4 | 4.5 | 0.4× | 1.7 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 4.8 | 4.0 | 5.2 | 0.5× | 2.7 | 1.6 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 5.8 | 5.4 | 6.4 | 0.6× | 3.8 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 10.6 | 9.6 | 11.7 | — | 8.1 | 8.4 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 8.0 | 7.5 | 9.2 | 0.8× | 4.0 | 1.5 |
| python script | 60 | 527 | 587 | +25% | 100% | 23.6 | 22.5 | 26.2 | 2.2× | 20.9 | 14.4 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 5.9 | 5.3 | 6.7 | — | 3.3 | 4.2 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 3.8 | 3.2 | 4.4 | 0.6× | 1.8 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.0 | 4.8 | 5.5 | 0.9× | 3.2 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 24.6 | 23.6 | 27.3 | 4.2× | 22.1 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 44.1 | 42.3 | 45.8 | 7.5× | 42.0 | 39.9 |

#### Keys missing in de.json (200 keys, 3 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 6.4 | 5.8 | 6.8 | — | 3.6 | 4.2 |
| python script | 60 | 14 | 74 | +185% | 100% | 25.9 | 24.5 | 28.4 | 4.1× | 22.8 | 14.6 |
| node -e | 40 | 14 | 54 | +108% | 100% | 45.1 | 41.8 | 47.2 | 7.1× | 42.8 | 40.0 |

#### Add one key to 8 locale files (200 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 12.6 | 11.4 | 13.5 | — | 8.5 | 5.2 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 26.1 | 25.0 | 27.7 | 2.1× | 23.2 | 14.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 43.4 | 40.4 | 45.1 | 3.4× | 40.8 | 37.9 |

#### SQLite: latest 8 sessions (400 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 6.2 | 5.5 | 6.8 | — | 3.5 | 4.9 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 7.0 | 5.8 | 8.4 | 1.1× | 3.2 | 2.9 |
| python script | 55 | 124 | 179 | +41% | 100% | 27.0 | 24.7 | 29.0 | 4.4× | 23.7 | 15.5 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 6.5 | 5.2 | 7.0 | — | 3.7 | 5.0 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 13.5 | 11.0 | 15.5 | 2.1× | 6.4 | 3.0 |
| python script | 71 | 8 | 79 | +259% | 100% | 27.3 | 25.4 | 29.5 | 4.2× | 24.1 | 15.6 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 24.2 | 21.8 | 25.2 | — | 30.0 | 7.1 |
| python script | 66 | 0 | 66 | +230% | all files identical | 35.5 | 33.4 | 37.7 | 1.5× | 32.3 | 15.0 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +5% | all files identical | 23.5 | 21.3 | 25.4 | 1.0× | 22.2 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +5% | all files identical | 25.3 | 23.2 | 27.4 | 1.0× | 38.2 | 6.5 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 14.9 | 14.4 | 15.5 | — | 18.5 | 8.5 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 9.8 | 9.2 | 11.9 | 0.7× | 7.7 | 8.3 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 10.2 | 9.4 | 11.8 | 0.7× | 8.0 | 8.4 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 159 | 167 | base | 100% | 29.8 | 28.9 | 33.2 | — | 26.2 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +3516% | 100% | 24.4 | 22.4 | 25.6 | 0.8× | 21.1 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +381% | 14% | 28.2 | 26.3 | 30.0 | 0.9× | 26.2 | 14.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -40% | 86% | 27.9 | 26.1 | 29.9 | 0.9× | 26.2 | 14.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 158 | 166 | base | 100% | 31.1 | 27.6 | 34.3 | — | 26.3 | 14.3 |
| raw output | 4 | 6,033 | 6,037 | +3537% | 100% | 24.0 | 22.4 | 26.5 | 0.8× | 20.9 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +384% | 14% | 27.9 | 26.1 | 29.3 | 0.9× | 25.9 | 14.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -42% | 86% | 27.6 | 26.2 | 29.5 | 0.9× | 26.0 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 45.3 | 43.9 | 46.8 | 1.0× | 434 | 9.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 43.5 | 42.2 | 44.9 | — | 424 | 9.2 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 42.8 | 40.7 | 43.9 | 1.0× | 375 | 6.8 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 46.5 | 44.2 | 47.8 | 1.1× | 455 | 40.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 424 | 411 | 469 | 9.7× | 431 | 1.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 414 | 401 | 424 | 9.5× | 412 | 1.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 12.6 | 11.6 | 13.9 | — | 10.1 | 9.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 13.0 | 11.5 | 13.7 | 1.0× | 10.1 | 9.0 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 4.5 | 3.6 | 5.1 | 0.4× | 1.8 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 7.9 | 7.3 | 8.7 | 0.6× | 5.7 | 1.6 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 6.5 | 5.5 | 7.2 | 0.5× | 4.0 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 13.0 | 11.9 | 13.7 | — | 10.1 | 8.9 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 9.6 | 8.5 | 10.8 | 0.7× | 5.0 | 1.5 |
| python script | 60 | 561 | 621 | +18% | 100% | 24.2 | 22.8 | 26.5 | 1.9× | 21.5 | 15.2 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 6.3 | 5.6 | 6.9 | — | 3.4 | 4.1 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 4.0 | 3.5 | 4.8 | 0.6× | 1.7 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.3 | 5.0 | 6.2 | 0.9× | 3.2 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 25.3 | 24.2 | 27.4 | 4.0× | 22.2 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 45.2 | 42.4 | 46.5 | 7.2× | 42.4 | 39.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 8.3 | 7.7 | 9.1 | — | 5.4 | 6.5 |
| python script | 60 | 174 | 234 | +26% | 100% | 26.9 | 25.5 | 29.3 | 3.3× | 23.9 | 15.7 |
| node -e | 40 | 174 | 214 | +15% | 100% | 46.4 | 44.7 | 48.8 | 5.6× | 44.2 | 41.1 |

#### Add one key to 8 locale files (3,000 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.5 | 16.4 | 20.3 | — | 13.3 | 9.3 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.4 | 31.5 | 35.7 | 1.8× | 30.0 | 16.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 50.6 | 48.1 | 52.6 | 2.7× | 48.4 | 42.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 6.3 | 5.5 | 6.9 | — | 3.5 | 5.0 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 6.8 | 5.7 | 7.7 | 1.1× | 3.1 | 3.0 |
| python script | 55 | 140 | 195 | +36% | 100% | 25.9 | 24.9 | 28.5 | 4.1× | 23.1 | 15.6 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 11.2 | 10.2 | 11.4 | — | 8.0 | 7.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 25.9 | 24.0 | 27.0 | 2.3× | 18.0 | 11.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 32.4 | 30.8 | 33.1 | 2.9× | 28.5 | 18.0 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 235 | 232 | 241 | — | 535 | 13.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 189 | 182 | 194 | 0.8× | 188 | 15.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | +0% | all files identical | 290 | 283 | 294 | 1.2× | 290 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | +0% | all files identical | 232 | 226 | 242 | 1.0× | 679 | 6.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 40.8 | 38.3 | 42.4 | — | 80.3 | 9.8 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 32.1 | 30.4 | 34.0 | 0.8× | 47.1 | 9.6 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 31.9 | 31.0 | 33.9 | 0.8× | 46.8 | 9.7 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 169 | 177 | base | 100% | 34.9 | 33.1 | 37.4 | — | 30.0 | 14.4 |
| raw output | 4 | 108,039 | 108,043 | +60941% | 100% | 26.6 | 24.8 | 28.0 | 0.8× | 22.6 | 14.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +399% | 14% | 32.8 | 30.9 | 35.7 | 0.9× | 32.6 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -39% | 86% | 32.0 | 30.3 | 33.9 | 0.9× | 31.4 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 171 | 179 | base | 100% | 34.9 | 33.1 | 37.3 | — | 29.8 | 14.4 |
| raw output | 4 | 108,041 | 108,045 | +60260% | 100% | 27.1 | 25.4 | 29.0 | 0.8× | 23.0 | 14.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +394% | 14% | 33.3 | 31.4 | 34.8 | 1.0× | 32.5 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -39% | 86% | 32.4 | 30.8 | 34.3 | 0.9× | 32.1 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 63617?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 76 | 82 | base | PID found | 11.3 | 9.8 | 12.6 | — | 8.0 | 4.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 68 | 85 | +4% | PID found | 52.1 | 50.5 | 54.3 | 4.6× | 47.7 | 2.2 |

#### Free a port: kill the listener until the port accepts no connection

**macOS, Apple M5 Pro**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 9/9 | 25.1 | 16.5 | 32.9 | — | 15.7 | 4.1 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 9/9 | 57.2 | 54.6 | 60.2 | 2.3× | 54.6 | 2.4 |

#### Serve a fixture directory: start → first HTTP 200

**macOS, Apple M5 Pro**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 56 | 65 | base | 200 OK | 7.4 | 6.7 | 27.3 | — | 3.9 | 4.1 |
| python -m http.server | 11 | 35 | 46 | -29% | 200 OK | 79.2 | 76.3 | 82.0 | 10.7× | 55.2 | 24.2 |
| node inline server | 227 | 13 | 240 | +269% | 200 OK | 66.1 | 52.1 | 76.4 | 8.9× | 53.8 | 43.7 |

#### Wait until a server answers

**macOS, Apple M5 Pro**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 774 | 763 | 778 | — | 10.1 | 4.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,075 | 1,063 | 1,082 | 1.4× | 47.7 | 4.6 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 767 | 759 | 774 | 1.0× | 110 | 4.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 890 | 878 | 895 | 1.2× | 67.7 | 26.3 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 800 | 797 | 812 | 1.0× | 70.9 | 26.3 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 160 | 202 | base | 4/4 PNGs | 735 | 693 | 735 | — | 1,385 | 202.6 |
| Python Playwright script ¹ | 139 | 4 | 143 | -29% | 4/4 PNGs | 1,908 | 1,884 | 1,994 | 2.6× | 2,630 | 196.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 477 | 452 | 491 | — | 1,219 | 200.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 1,079 | 1,055 | 1,080 | 2.3× | 1,556 | 189.7 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
