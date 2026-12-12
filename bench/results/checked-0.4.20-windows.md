# bykit vs the usual tools: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.20; commit: 0e04326 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; sqlite3: 3.44.4 2025-02-19 00:18:53 f1e31fd9961ac82535a5d0702b127d84de8ca21d4df1c51c73e078ea0ad4afa8 (32-bit); grep: GNU grep/sed from Git for Windows; bykit's browser: chrome.exe 158.0.8127.108; Playwright's browser: the installed Edge (channel=msedge)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 7 runs after 2 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 714 | 1,289 | base | 8/8 | 133 | 82.8 | 155 | — | 71.4 | 1.2 |
| bykit edit (JSON plan) | 848 | 714 | 1,562 | +21% | 8/8 | 108 | 87.8 | 144 | 0.8× | 78.1 | 1.2 |
| python heredoc | 1,007 | 1 | 1,008 | — | 7/8 (1 EOL damage) | 253 | 242 | 284 | — | 214 | 5.8 |
| node script ¹ | 1,330 | 238 | 1,568 | — | failed: nonzero exit | 389 | 352 | 394 | — | 319 | 19.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | — | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 19 | 31 | base | 100% (no damage) | 11.4 | 10.8 | 12.7 | — | 8.9 | 1.1 |
| python PyYAML script | 57 | 0 | 57 | — | values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | 52.4 | 45.7 | 60.2 | — | 44.6 | 7.6 |
| python regex script | 89 | 0 | 89 | +187% | 100% (no damage) | 34.7 | 31.8 | 36.9 | 3.0× | 31.2 | 6.1 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 20 | 33 | base | 100% (no damage) | 13.2 | 11.6 | 53.7 | — | 8.9 | 1.1 |
| python tomllib + tomli_w script | — | — | — | — | skipped: Python package tomli-w not installed | — | — | — | — | — | — |
| python tomlkit script | — | — | — | — | skipped: Python package tomlkit not installed | — | — | — | — | — | — |
| python regex script | 91 | 0 | 91 | +176% | 100% (no damage) | 44.9 | 38.2 | 60.1 | 3.4× | 37.9 | 6.1 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.3s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 24.7 | 19.4 | 33.1 | — | 24.6 | 3.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 32.6 | 20.0 | 53.5 | — | 67.0 | 3.7 |
| rg -n | 5 | 2,026 | 2,031 | +44% | 9/9 runs | 22.8 | 19.8 | 32.9 | 0.7× | 44.6 | 2.9 |
| git grep -n | 6 | 1,778 | 1,784 | +27% | 9/9 runs | 42.2 | 35.5 | 69.5 | 1.3× | 112 | 4.7 |
| grep -rn (excl. .git) | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |
| grep -rn (excl. .git, node_modules) | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |

#### Understand a 976-line file (declarations: 37)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | — | 100% | 23.1 | 16.5 | 24.6 | — | 20.1 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 22.1 | 17.2 | 23.8 | — | 22.3 | 4.8 |
| cat | — | — | — | — | skipped: cat not installed | — | — | — | — | — | — |
| grep -nE declarations | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |
| rg -n declarations | 22 | 672 | 694 | — | 100% | 13.4 | 12.2 | 15.0 | — | 13.4 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 30 lines) of that file

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 9/9 runs | 22.3 | 16.5 | 27.8 | — | 17.9 | 4.8 |
| sed -n method | — | — | — | — | skipped: sed not installed | — | — | — | — | — | — |
| python script | 60 | 399 | 459 | -2% | 9/9 runs | 41.2 | 37.8 | 49.1 | 1.8× | 33.5 | 6.2 |

#### Read `scripts` from package.json

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.6 | 9.3 | 14.0 | — | 4.5 | 1.1 |
| jq | — | — | — | — | skipped: jq not installed | — | — | — | — | — | — |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 49.0 | 43.2 | 51.4 | 4.6× | 37.9 | 6.1 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 58.8 | 42.2 | 71.6 | 5.6× | 64.7 | 19.0 |

#### Keys missing in de.json (200 keys, 3 missing)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 9/9 runs | 8.9 | 7.9 | 10.2 | — | 0.0 | 1.1 |
| python script | 60 | 15 | 75 | +188% | 9/9 runs | 40.8 | 35.8 | 42.4 | 4.6× | 31.2 | 7.2 |
| node -e | 40 | 14 | 54 | +108% | 9/9 runs | 49.8 | 45.7 | 55.4 | 5.6× | 49.1 | 19.6 |

#### Add one key to 8 locale files (200 keys each)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 27.9 | 22.0 | 32.3 | — | 35.7 | 2.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 43.4 | 41.7 | 47.7 | 1.6× | 40.2 | 7.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 46.6 | 44.4 | 49.3 | 1.7× | 64.7 | 18.2 |

#### SQLite: latest 8 sessions (400 rows)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 9/9 runs | 10.3 | 9.4 | 11.7 | — | 8.9 | 1.1 |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 9/9 runs | 12.4 | 11.4 | 15.3 | 1.2× | 6.7 | 1.4 |
| python script | 55 | 125 | 180 | +42% | 9/9 runs | 42.9 | 36.1 | 49.3 | 4.1× | 33.5 | 6.2 |

#### SQLite: tables with row counts

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 9/9 runs | 9.9 | 7.8 | 11.1 | — | 6.7 | 1.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 9/9 runs | 24.4 | 19.1 | 27.7 | 2.5× | 6.7 | 1.4 |
| python script | 71 | 9 | 80 | +264% | 9/9 runs | 35.2 | 28.7 | 36.1 | 3.6× | 29.0 | 6.2 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 218 | 228 | base | all files identical | 56.0 | 53.0 | 63.2 | — | 100 | 3.0 |
| python script | 66 | 0 | 66 | -71% | all files identical | 63.6 | 58.1 | 71.8 | 1.1× | 62.5 | 7.4 |
| grep -rl | xargs sed -i | — | — | — | — | skipped: grep, sed, xargs not installed | — | — | — | — | — | — |
| rg -l | xargs sed -i | — | — | — | — | skipped: sed, xargs not installed | — | — | — | — | — | — |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: sed, xargs not installed | — | — | — | — | — | — |

#### Changed paths (8 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| git diff --name-only | 5 | 79 | 84 | — | 9/9 runs | 43.3 | 33.0 | 49.5 | — | 42.4 | 2.1 |

#### Change counts (8 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 70.7 | 57.9 | 78.9 | — | 87.1 | 3.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 48.5 | 39.3 | 63.9 | 0.7× | 46.9 | 2.1 |

#### Unified patch (one changed file)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 44.0 | 40.3 | 46.6 | — | 84.8 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 32.5 | 27.8 | 36.5 | 0.7× | 26.8 | 3.1 |

#### Run a failing test suite (300 output lines, 3 different failures)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 49.4 | 41.8 | 57.1 | — | 55.8 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 32.9 | 28.7 | 35.4 | — | 33.5 | 5.8 |
| | tail -40 | — | — | — | — | skipped: tail not installed | — | — | — | — | — | — |
| | grep -E 'FAIL|Error' | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 45.4 | 42.9 | 49.5 | — | 40.2 | 5.8 |
| raw output | 4 | 6,034 | 6,038 | — | 100% | 31.9 | 26.7 | 35.3 | — | 26.8 | 5.8 |
| | tail -40 | — | — | — | — | skipped: tail not installed | — | — | — | — | — | — |
| | grep -E 'FAIL|Error' | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 17.8s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 53.4 | 43.8 | 56.4 | — | 346 | 5.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 52.1 | 41.9 | 57.8 | — | 379 | 5.8 |
| rg -n | 5 | 41,732 | 41,737 | +47% | 9/9 runs | 51.9 | 41.7 | 57.0 | 1.0× | 391 | 4.3 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 9/9 runs | 93.1 | 81.4 | 99.3 | 1.8× | 533 | 36.1 |
| grep -rn (excl. .git) | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |
| grep -rn (excl. .git, node_modules) | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |

#### Understand a 5,498-line file (declarations: 205)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | — | 100% | 22.1 | 20.4 | 23.0 | — | 11.2 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 20.0 | 16.8 | 22.2 | — | 15.6 | 5.1 |
| cat | — | — | — | — | skipped: cat not installed | — | — | — | — | — | — |
| grep -nE declarations | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |
| rg -n declarations | 22 | 3,940 | 3,962 | — | 100% | 12.0 | 10.0 | 13.0 | — | 6.7 | 1.2 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 30 lines) of that file

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 9/9 runs | 18.9 | 17.4 | 19.2 | — | 15.6 | 5.1 |
| sed -n method | — | — | — | — | skipped: sed not installed | — | — | — | — | — | — |
| python script | 60 | 425 | 485 | -8% | 9/9 runs | 39.1 | 36.4 | 41.7 | 2.1× | 40.2 | 7.6 |

#### Read `scripts` from package.json

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 9/9 runs | 10.5 | 9.4 | 10.8 | — | 4.5 | 1.1 |
| jq | — | — | — | — | skipped: jq not installed | — | — | — | — | — | — |
| python -c | 25 | 60 | 85 | +31% | 9/9 runs | 44.7 | 42.1 | 47.9 | 4.3× | 33.5 | 6.2 |
| node -e | 19 | 59 | 78 | +20% | 9/9 runs | 51.9 | 45.1 | 54.9 | 4.9× | 40.2 | 19.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 9/9 runs | 13.8 | 11.8 | 17.4 | — | 11.2 | 3.1 |
| python script | 60 | 175 | 235 | +26% | 9/9 runs | 44.1 | 43.7 | 45.2 | 3.2× | 49.1 | 7.8 |
| node -e | 40 | 174 | 214 | +15% | 9/9 runs | 51.2 | 47.9 | 54.9 | 3.7× | 53.6 | 20.7 |

#### Add one key to 8 locale files (3,000 keys each)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 43.2 | 39.0 | 47.4 | — | 44.6 | 6.5 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 51.7 | 48.5 | 53.3 | 1.2× | 49.1 | 7.9 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 57.9 | 57.0 | 63.4 | 1.3× | 51.3 | 26.5 |

#### SQLite: latest 8 sessions (200,000 rows)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 9/9 runs | 10.0 | 9.0 | 13.9 | — | 6.7 | 1.1 |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 9/9 runs | 13.1 | 11.2 | 13.8 | 1.3× | 6.7 | 1.5 |
| python script | 55 | 141 | 196 | +37% | 9/9 runs | 39.4 | 35.7 | 39.8 | 3.9× | 29.0 | 6.1 |

#### SQLite: tables with row counts

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 9/9 runs | 25.7 | 23.7 | 27.2 | — | 20.1 | 3.3 |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 9/9 runs | 46.7 | 45.6 | 52.9 | 1.8× | 37.9 | 3.7 |
| python script | 71 | 10 | 81 | +252% | 9/9 runs | 51.2 | 48.8 | 62.4 | 2.0× | 49.1 | 8.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 229 | 239 | base | all files identical | 1,825 | 1,509 | 2,387 | — | 1,998 | 10.3 |
| python script | 66 | 0 | 66 | -72% | all files identical | 586 | 515 | 603 | 0.3× | 598 | 7.6 |
| grep -rl | xargs sed -i | — | — | — | — | skipped: grep, sed, xargs not installed | — | — | — | — | — | — |
| rg -l | xargs sed -i | — | — | — | — | skipped: sed, xargs not installed | — | — | — | — | — | — |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: sed, xargs not installed | — | — | — | — | — | — |

#### Changed paths (60 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| git diff --name-only | 5 | 639 | 644 | — | 9/9 runs | 45.2 | 43.3 | 58.9 | — | 116 | 12.4 |

#### Change counts (60 files)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 70.5 | 66.7 | 76.1 | — | 150 | 13.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 60.3 | 51.5 | 63.1 | 0.9× | 91.5 | 12.4 |

#### Unified patch (one changed file)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 38.8 | 38.0 | 41.2 | — | 51.3 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.7 | 26.4 | 31.5 | 0.7× | 26.8 | 5.7 |

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 46.3 | 41.5 | 46.7 | — | 35.7 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 31.1 | 29.1 | 31.3 | — | 22.3 | 5.8 |
| | tail -40 | — | — | — | — | skipped: tail not installed | — | — | — | — | — | — |
| | grep -E 'FAIL|Error' | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 42.8 | 40.7 | 44.8 | — | 33.5 | 5.8 |
| raw output | 4 | 108,042 | 108,046 | — | 100% | 31.2 | 27.6 | 32.9 | — | 22.3 | 5.8 |
| | tail -40 | — | — | — | — | skipped: tail not installed | — | — | — | — | — | — |
| | grep -E 'FAIL|Error' | — | — | — | — | skipped: grep not installed | — | — | — | — | — | — |
