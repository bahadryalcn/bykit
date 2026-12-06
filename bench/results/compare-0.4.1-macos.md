# bykit vs the usual tools: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.1; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; sqlite3: 3.54.0 2026-04-09 12:25:13 8fa8248e303219400c646a885e36dfc52eae33d83f4412e3f369b2be5373aapl (64-bit); grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD; bykit's browser: Google Chrome Google Chrome 158.0.8127.108; Playwright's browser: Google Chrome Google Chrome 158.0.8127.108
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**macOS, Apple M5 Pro**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 5.3 | 4.8 |
| rg --version | 4.6 | 4.1 |
| git --version | 8.0 | 6.7 |
| python -c pass | 23.9 | 22.7 |
| node -e 0 | 42.2 | 40.4 |
| bash -c : | 4.5 | 4.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**macOS, Apple M5 Pro**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 80.7 | 77.3 | 86.4 | — | 33.0 | 5.0 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 79.4 | 71.9 | 86.9 | 1.0× | 31.6 | 5.1 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 191 | 182 | 197 | 2.4× | 166 | 14.4 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 352 | 345 | 362 | 4.4× | 334 | 39.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 10.4 | 9.5 | 11.0 | — | 4.2 | 5.5 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 32.2 | 30.5 | 35.0 | 3.1× | 29.7 | 15.5 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 23.2 | 22.2 | 25.4 | 2.2× | 20.6 | 14.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**macOS, Apple M5 Pro**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 10.3 | 9.6 | 11.1 | — | 4.3 | 5.4 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 26.3 | 23.7 | 28.1 | 2.6× | 22.9 | 14.5 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 38.7 | 37.4 | 42.2 | 3.8× | 36.3 | 18.4 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 23.3 | 22.4 | 25.8 | 2.3× | 20.6 | 14.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 9.2 | 8.6 | 10.8 | 1.0× | 23.7 | 7.5 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 9.6 | 8.5 | 10.6 | — | 23.4 | 7.5 |
| rg -n | 5 | 1,858 | 1,863 | +19% | 100% | 10.2 | 8.8 | 11.0 | 1.1× | 19.5 | 6.5 |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 10.5 | 9.8 | 11.7 | 1.1× | 27.6 | 9.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 10.4 | 9.9 | 11.1 | 1.1× | 8.5 | 1.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 9.7 | 9.2 | 10.5 | 1.0× | 7.8 | 1.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 9.7 | 9.4 | 10.6 | — | 7.9 | 8.9 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 10.0 | 9.4 | 10.5 | 1.0× | 7.9 | 8.9 |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 3.5 | 3.0 | 4.0 | 0.4× | 1.6 | 1.4 |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 4.2 | 3.9 | 4.9 | 0.4× | 2.5 | 1.6 |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 5.7 | 5.0 | 6.0 | 0.6× | 3.7 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 10.3 | 9.5 | 11.0 | — | 8.1 | 8.9 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 8.2 | 6.9 | 8.8 | 0.8× | 4.1 | 1.5 |
| python script | 60 | 527 | 587 | +25% | 100% | 24.1 | 22.4 | 25.2 | 2.3× | 21.0 | 14.3 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 5.8 | 5.3 | 6.3 | — | 3.5 | 4.8 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 3.8 | 3.1 | 4.3 | 0.7× | 1.7 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.1 | 4.5 | 5.5 | 0.9× | 3.2 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 25.3 | 23.6 | 27.1 | 4.4× | 22.4 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 44.4 | 42.1 | 46.8 | 7.7× | 42.5 | 39.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 5.9 | 5.1 | 6.6 | — | 3.6 | 4.9 |
| python script | 60 | 14 | 74 | +185% | 100% | 25.1 | 23.4 | 27.2 | 4.2× | 22.3 | 14.6 |
| node -e | 40 | 14 | 54 | +108% | 100% | 43.8 | 42.1 | 46.1 | 7.4× | 42.3 | 40.0 |

#### Add one key to 8 locale files (200 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 29.4 | 21.9 | 32.6 | — | 14.5 | 5.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 26.7 | 25.4 | 29.0 | 0.9× | 23.7 | 14.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 42.2 | 40.7 | 43.8 | 1.4× | 40.1 | 37.9 |

#### SQLite: latest 8 sessions (400 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 5.8 | 5.0 | 6.5 | — | 3.5 | 5.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 6.4 | 5.4 | 7.3 | 1.1× | 3.0 | 2.9 |
| python script | 55 | 124 | 179 | +41% | 100% | 25.8 | 24.3 | 27.7 | 4.5× | 23.1 | 15.5 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 5.8 | 5.3 | 6.4 | — | 3.6 | 5.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 11.9 | 10.8 | 13.2 | 2.0× | 5.7 | 3.0 |
| python script | 71 | 8 | 79 | +259% | 100% | 25.0 | 24.1 | 27.7 | 4.3× | 22.7 | 15.5 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 115 | 83.5 | 128 | — | 90.7 | 7.8 |
| python script | 66 | 0 | 66 | -88% | all files identical | 35.6 | 33.1 | 38.3 | 0.3× | 32.5 | 15.0 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -96% | all files identical | 23.6 | 22.2 | 25.7 | 0.2× | 22.3 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -96% | all files identical | 24.7 | 22.7 | 25.7 | 0.2× | 37.3 | 6.5 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 18.2 | 17.0 | 19.4 | — | 20.8 | 9.0 |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 9.7 | 8.8 | 11.2 | 0.5× | 7.6 | 8.2 |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 9.9 | 8.9 | 11.2 | 0.5× | 7.7 | 8.3 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 702 | 710 | base | 100% | 37.4 | 34.8 | 41.6 | — | 31.2 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +751% | 100% | 25.4 | 22.6 | 26.3 | 0.7× | 21.5 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +13% | 14% | 26.9 | 25.3 | 29.7 | 0.7× | 25.3 | 14.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -86% | 86% | 27.3 | 25.2 | 30.0 | 0.7× | 25.8 | 14.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 466 | 474 | base | 100% | 37.2 | 35.3 | 38.5 | — | 30.8 | 14.3 |
| raw output | 4 | 6,033 | 6,037 | +1174% | 100% | 23.9 | 22.6 | 25.7 | 0.6× | 20.9 | 14.3 |
| | tail -40 ¹ | 12 | 792 | 804 | +70% | 14% | 26.5 | 25.2 | 29.2 | 0.7× | 25.3 | 14.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -80% | 86% | 27.6 | 25.4 | 28.9 | 0.7× | 25.6 | 14.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 3.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 42.4 | 41.0 | 43.5 | 1.0× | 424 | 8.8 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 41.6 | 40.8 | 42.5 | — | 425 | 8.6 |
| rg -n | 5 | 38,270 | 38,275 | +21% | 100% | 41.9 | 40.5 | 43.3 | 1.0× | 373 | 6.7 |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 44.4 | 43.3 | 46.5 | 1.1× | 458 | 40.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 427 | 409 | 447 | 10.3× | 428 | 1.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 429 | 407 | 447 | 10.3× | 427 | 1.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 12.0 | 11.5 | 12.7 | 1.0× | 9.9 | 9.2 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 12.0 | 11.4 | 13.0 | — | 9.9 | 9.2 |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 3.8 | 3.4 | 4.3 | 0.3× | 1.7 | 1.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 7.6 | 6.9 | 8.3 | 0.6× | 5.7 | 1.6 |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 6.0 | 5.4 | 6.4 | 0.5× | 3.8 | 5.5 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 12.1 | 11.2 | 13.1 | — | 9.9 | 9.2 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 9.4 | 8.3 | 10.1 | 0.8× | 5.0 | 1.5 |
| python script | 60 | 561 | 621 | +18% | 100% | 24.0 | 22.7 | 25.6 | 2.0× | 21.3 | 15.3 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 6.0 | 5.2 | 6.6 | — | 3.4 | 4.8 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 3.8 | 3.2 | 4.3 | 0.6× | 1.7 | 1.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 5.1 | 4.6 | 5.8 | 0.8× | 3.1 | 3.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 24.5 | 23.3 | 27.0 | 4.1× | 21.8 | 14.5 |
| node -e | 19 | 59 | 78 | +20% | 100% | 43.8 | 41.3 | 45.4 | 7.3× | 41.8 | 39.8 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 8.0 | 7.3 | 8.9 | — | 5.4 | 7.1 |
| python script | 60 | 174 | 234 | +26% | 100% | 26.8 | 25.2 | 28.8 | 3.4× | 23.8 | 15.8 |
| node -e | 40 | 174 | 214 | +15% | 100% | 46.4 | 43.1 | 48.0 | 5.8× | 43.9 | 41.1 |

#### Add one key to 8 locale files (3,000 keys each)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 32.3 | 23.8 | 34.9 | — | 19.4 | 10.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 33.2 | 31.9 | 35.2 | 1.0× | 30.1 | 16.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 51.0 | 48.9 | 53.6 | 1.6× | 48.8 | 42.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 6.2 | 5.0 | 6.5 | — | 3.6 | 5.7 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 6.6 | 5.5 | 7.3 | 1.1× | 3.1 | 3.0 |
| python script | 55 | 140 | 195 | +36% | 100% | 25.8 | 24.3 | 28.7 | 4.2× | 23.0 | 15.6 |

#### SQLite: tables with row counts

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 10.4 | 9.8 | 11.3 | — | 7.9 | 8.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 24.0 | 22.7 | 25.6 | 2.3× | 17.4 | 11.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 31.7 | 29.5 | 32.9 | 3.0× | 28.0 | 17.9 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 116 | 126 | base | MISMATCH (no-op) | 441 | 416 | 453 | — | 680 | 14.6 |
| python script | 66 | 0 | 66 | -48% | all files identical | 188 | 180 | 192 | 0.4× | 184 | 15.2 |
| grep -rl | xargs sed -i ¹ | 21 | 0 | 21 | -83% | all files identical | 289 | 288 | 302 | 0.7× | 288 | 2.4 |
| rg -l | xargs sed -i | 21 | 0 | 21 | -83% | all files identical | 232 | 228 | 235 | 0.5× | 629 | 6.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 41.6 | 36.1 | 43.8 | — | 200 | 10.0 |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 16.1 | 14.7 | 17.1 | 0.4× | 31.9 | 9.6 |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 16.1 | 15.1 | 17.3 | 0.4× | 32.7 | 9.6 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 767 | 775 | base | 100% | 42.5 | 39.0 | 46.5 | — | 35.8 | 14.4 |
| raw output | 4 | 108,039 | 108,043 | +13841% | 100% | 25.8 | 24.8 | 28.6 | 0.6× | 22.5 | 14.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +14% | 14% | 33.4 | 31.2 | 34.8 | 0.8× | 33.3 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 31.0 | 30.1 | 33.8 | 0.7× | 31.2 | 14.5 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 509 | 517 | base | 100% | 41.4 | 38.6 | 47.2 | — | 35.5 | 14.4 |
| raw output | 4 | 108,041 | 108,045 | +20798% | 100% | 26.6 | 24.6 | 28.5 | 0.6× | 22.8 | 14.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +71% | 14% | 32.8 | 32.0 | 34.2 | 0.8× | 32.6 | 14.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -79% | 86% | 31.1 | 30.0 | 34.4 | 0.8× | 31.5 | 14.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 57675?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 77 | 83 | base | PID found | 44.0 | 43.2 | 47.9 | — | 34.7 | 4.7 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 66 | 83 | +0% | PID found | 33.7 | 32.2 | 34.4 | 0.8× | 29.2 | 2.1 |

#### Free a port: kill the listener until the port accepts no connection

**macOS, Apple M5 Pro**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 94 | 102 | base | freed 9/9 | 103 | 99.6 | 106 | — | 86.8 | 4.8 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -82% | freed 9/9 | 39.0 | 37.7 | 39.8 | 0.4× | 36.2 | 2.4 |

#### Serve a fixture directory: start → first HTTP 200

**macOS, Apple M5 Pro**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 56 | 65 | base | 200 OK | 6.9 | 6.6 | 7.1 | — | 4.0 | 4.7 |
| python -m http.server | 11 | 35 | 46 | -29% | 200 OK | 79.3 | 77.0 | 80.5 | 11.5× | 55.2 | 24.3 |
| node inline server | 227 | 13 | 240 | +269% | 200 OK | 64.9 | 51.2 | 75.2 | 9.4× | 52.5 | 43.6 |

#### Wait until a server answers

**macOS, Apple M5 Pro**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 836 | 831 | 840 | — | 6.6 | 4.6 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,071 | 1,066 | 1,076 | 1.3× | 46.9 | 4.5 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 764 | 752 | 768 | 0.9× | 107 | 4.6 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 887 | 876 | 893 | 1.1× | 66.4 | 26.5 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 798 | 793 | 803 | 1.0× | 68.7 | 26.4 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 160 | 202 | base | 4/4 PNGs | 715 | 688 | 720 | — | 662 | 202.8 |
| Python Playwright script ¹ | 139 | 4 | 143 | -29% | 4/4 PNGs | 1,664 | 1,654 | 1,673 | 2.3× | 2,612 | 194.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 466 | 459 | 475 | — | 596 | 200.5 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 1,050 | 1,044 | 1,061 | 2.3× | 1,493 | 190.0 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
