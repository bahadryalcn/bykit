# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + bench changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 5 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 4.0 | 3.5 |
| rg --version | 3.0 | 2.1 |
| git --version | 2.5 | 2.3 |
| python -c pass | 11.3 | 9.8 |
| node -e 0 | 24.6 | 19.3 |
| bash -c : | 2.6 | 2.4 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 83.9 | 77.1 | 85.0 | — | 25.0 | 7.3 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 79.6 | 78.1 | 80.9 | 0.9× | 24.9 | 7.4 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 83.9 | 80.1 | 89.0 | 1.0× | 65.5 | 8.3 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 203 | 196 | 215 | 2.4× | 208 | 44.5 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 10.6 | 9.3 | 10.9 | — | 3.5 | 7.7 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 24.1 | 22.6 | 26.0 | 2.3× | 21.3 | 11.4 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 16.4 | 15.0 | 16.6 | 1.6× | 13.8 | 9.9 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 10.1 | 9.6 | 10.6 | — | 3.0 | 7.5 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.6 | 18.3 | 21.1 | 2.0× | 17.7 | 11.2 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 31.6 | 30.6 | 33.6 | 3.1× | 30.2 | 13.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 14.9 | 14.4 | 15.0 | 1.5× | 12.0 | 9.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 7.6 | 6.6 | 7.8 | 1.1× | 8.9 | 7.9 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 6.8 | 6.6 | 7.4 | — | 9.0 | 8.0 |
| rg -n | 5 | 1,858 | 1,863 | +19% | 100% | 6.3 | 6.2 | 7.8 | 0.9× | 12.5 | 4.8 |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 17.2 | 16.9 | 17.5 | 2.5× | 30.7 | 5.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 5.3 | 4.5 | 5.3 | 0.8× | 2.1 | 1.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 4.5 | 4.1 | 5.0 | 0.7× | 2.4 | 2.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 8.4 | 7.8 | 8.8 | — | 6.0 | 10.0 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 9.0 | 8.2 | 9.9 | 1.1× | 6.5 | 10.2 |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 3.0 | 2.2 | 3.4 | 0.4× | 1.0 | 1.6 |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 2.9 | 2.6 | 3.4 | 0.3× | 1.3 | 2.2 |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 3.6 | 3.1 | 4.1 | 0.4× | 0.9 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 8.6 | 8.2 | 8.8 | — | 6.3 | 10.0 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 6.0 | 4.7 | 7.0 | 0.7× | 2.3 | 1.9 |
| python script | 60 | 527 | 587 | +25% | 100% | 15.4 | 14.3 | 16.9 | 1.8× | 13.0 | 9.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 3.6 | 3.2 | 3.6 | — | 1.1 | 7.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.9 | 1.8 | 2.2 | 0.5× | 0.7 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 3.3 | 3.2 | 3.4 | 0.9× | 0.9 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 100% | 15.9 | 15.1 | 16.4 | 4.4× | 13.3 | 10.0 |
| node -e | 19 | 59 | 78 | +20% | 100% | 24.5 | 21.3 | 24.8 | 6.8× | 23.9 | 44.6 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 4.1 | 3.8 | 4.4 | — | 1.1 | 6.7 |
| python script | 60 | 14 | 74 | +185% | 100% | 16.2 | 15.5 | 17.7 | 3.9× | 13.1 | 10.1 |
| node -e | 40 | 14 | 54 | +108% | 100% | 23.9 | 23.2 | 27.4 | 5.8× | 25.7 | 46.3 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 18.9 | 17.8 | 23.1 | — | 8.9 | 7.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 18.0 | 16.7 | 18.3 | 1.0× | 14.9 | 10.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 22.9 | 19.7 | 23.4 | 1.2× | 22.5 | 42.7 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 4.4 | 3.7 | 4.7 | — | 1.2 | 8.2 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 4.0 | 3.2 | 4.2 | 0.9× | 1.4 | 4.2 |
| python script | 55 | 124 | 179 | +41% | 100% | 14.5 | 13.9 | 14.8 | 3.3× | 11.5 | 11.0 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 4.2 | 3.3 | 4.6 | — | 1.7 | 8.2 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 8.0 | 7.8 | 8.4 | 1.9× | 2.7 | 4.3 |
| python script | 71 | 8 | 79 | +259% | 100% | 14.7 | 13.8 | 14.7 | 3.5× | 11.5 | 11.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 81.7 | 63.9 | 82.7 | — | 40.8 | 8.0 |
| python script | 66 | 0 | 66 | -88% | all files identical | 25.1 | 23.3 | 26.5 | 0.3× | 22.5 | 10.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 11.7 | 10.1 | 12.7 | 0.1× | 10.2 | 3.2 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -96% | all files identical | 13.8 | 12.9 | 15.7 | 0.2× | 20.8 | 4.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 9.0 | 8.8 | 9.1 | — | 9.3 | 7.0 |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 4.4 | 4.1 | 4.5 | 0.5× | 1.9 | 4.8 |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 4.5 | 4.1 | 4.7 | 0.5× | 1.8 | 4.8 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 677 | 685 | base | 100% | 22.1 | 21.0 | 23.1 | — | 17.3 | 11.2 |
| raw output | 4 | 6,035 | 6,039 | +782% | 100% | 10.3 | 9.4 | 10.6 | 0.5× | 7.6 | 8.1 |
| | tail -40 ¹ | 12 | 792 | 804 | +17% | 14% | 12.3 | 11.6 | 12.3 | 0.6× | 10.5 | 8.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -85% | 86% | 11.6 | 11.3 | 12.0 | 0.5× | 9.3 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 441 | 449 | base | 100% | 21.2 | 21.0 | 21.4 | — | 16.5 | 11.5 |
| raw output | 4 | 6,033 | 6,037 | +1245% | 100% | 10.4 | 10.1 | 11.3 | 0.5× | 7.3 | 8.1 |
| | tail -40 ¹ | 12 | 792 | 804 | +79% | 14% | 12.2 | 11.0 | 12.3 | 0.6× | 9.3 | 7.9 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -78% | 86% | 12.2 | 11.7 | 12.3 | 0.6× | 10.0 | 8.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 13.1 | 12.7 | 13.4 | 1.0× | 57.3 | 8.3 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 13.1 | 11.8 | 13.5 | — | 57.7 | 8.5 |
| rg -n | 5 | 38,270 | 38,275 | +21% | 100% | 26.8 | 25.1 | 27.9 | 2.0× | 88.4 | 5.3 |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 222 | 217 | 223 | 16.9× | 456 | 36.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 57.2 | 56.0 | 58.6 | 4.4× | 55.3 | 2.2 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 52.6 | 50.9 | 53.5 | 4.0× | 50.5 | 2.2 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 10.6 | 10.2 | 10.7 | 1.0× | 8.6 | 10.2 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 10.4 | 10.2 | 10.5 | — | 7.0 | 10.0 |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 3.0 | 2.6 | 3.6 | 0.3× | 1.7 | 1.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 4.2 | 4.0 | 4.3 | 0.4× | 1.5 | 2.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 4.4 | 3.3 | 4.6 | 0.4× | 1.4 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 9.9 | 9.8 | 10.3 | — | 7.5 | 10.0 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 6.1 | 4.8 | 6.7 | 0.6× | 2.3 | 2.0 |
| python script | 60 | 561 | 621 | +18% | 100% | 15.7 | 15.0 | 16.2 | 1.6× | 14.4 | 10.1 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 3.8 | 3.1 | 3.9 | — | 1.4 | 7.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.2 | 1.8 | 2.9 | 0.6× | 0.8 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 4.2 | 3.1 | 4.7 | 1.1× | 1.7 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 100% | 16.3 | 15.4 | 16.7 | 4.3× | 13.5 | 10.0 |
| node -e | 19 | 59 | 78 | +20% | 100% | 23.9 | 21.6 | 25.0 | 6.3× | 24.1 | 44.5 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 5.9 | 5.5 | 6.0 | — | 2.5 | 8.1 |
| python script | 60 | 174 | 234 | +26% | 100% | 16.9 | 16.9 | 18.1 | 2.9× | 16.0 | 11.2 |
| node -e | 40 | 174 | 214 | +15% | 100% | 28.5 | 27.6 | 28.6 | 4.8× | 28.7 | 47.5 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 29.5 | 27.2 | 29.8 | — | 21.9 | 12.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 27.3 | 25.7 | 27.7 | 0.9× | 25.0 | 11.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 38.6 | 35.5 | 39.7 | 1.3× | 38.6 | 46.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 4.6 | 4.4 | 4.6 | — | 1.4 | 8.2 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 4.3 | 3.3 | 4.3 | 0.9× | 1.4 | 4.2 |
| python script | 55 | 140 | 195 | +36% | 100% | 14.0 | 13.5 | 14.0 | 3.0× | 11.5 | 11.0 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 10.3 | 9.4 | 10.7 | — | 7.1 | 9.7 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 17.1 | 16.3 | 18.6 | 1.7× | 11.0 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 100% | 20.9 | 20.0 | 22.3 | 2.0× | 18.4 | 12.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 421 | 399 | 603 | — | 558 | 11.4 |
| python script | 66 | 0 | 66 | -96% | all files identical | 130 | 123 | 132 | 0.3× | 127 | 10.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 120 | 117 | 120 | 0.3× | 123 | 3.2 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -99% | all files identical | 113 | 101 | 152 | 0.3× | 210 | 5.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 29.5 | 24.7 | 30.2 | — | 43.5 | 6.9 |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 19.9 | 18.4 | 20.6 | 0.7× | 17.2 | 5.5 |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 23.5 | 21.6 | 23.5 | 0.8× | 19.6 | 5.6 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 744 | 752 | base | 100% | 32.2 | 30.8 | 32.3 | — | 26.5 | 11.5 |
| raw output | 4 | 108,039 | 108,043 | +14267% | 100% | 15.8 | 14.2 | 16.1 | 0.5× | 11.8 | 8.1 |
| | tail -40 ¹ | 12 | 872 | 884 | +18% | 14% | 15.8 | 15.5 | 17.3 | 0.5× | 14.6 | 8.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 16.5 | 14.7 | 16.5 | 0.5× | 14.6 | 8.2 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 486 | 494 | base | 100% | 28.9 | 22.7 | 29.9 | — | 21.6 | 11.5 |
| raw output | 4 | 108,041 | 108,045 | +21771% | 100% | 12.7 | 11.3 | 14.7 | 0.4× | 10.5 | 8.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +79% | 14% | 14.8 | 13.7 | 15.0 | 0.5× | 13.7 | 8.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 15.8 | 14.4 | 17.0 | 0.5× | 15.2 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 38141?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 68 | 74 | base | PID found | 9.2 | 8.9 | 9.6 | — | 7.0 | 6.7 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | -7% | PID found | 8.0 | 7.3 | 8.3 | 0.9× | 7.0 | 3.4 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 85 | 93 | base | freed 6/6 | 128 | 127 | 128 | — | 22.6 | 6.9 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -81% | freed 6/6 | 42.7 | 39.6 | 45.7 | 0.3× | 9.5 | 3.2 |

#### Serve a fixture directory: start → first HTTP 200

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |
| python -m http.server | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |
| node inline server | — | — | — | — | failed: no answer within 10 s | — | — | — | — | — | — |

#### Wait until a server answers

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 809 | 808 | 811 | — | 5.4 | 6.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,035 | 1,028 | 1,036 | 1.3× | 26.6 | 12.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 776 | 771 | 777 | 1.0× | 59.0 | 12.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 855 | 850 | 856 | 1.1× | 51.8 | 22.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 758 | 748 | 760 | 0.9× | 52.6 | 22.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | base | 4/4 PNGs | 606 | 592 | 632 | — | 742 | 216.9 |
| Python Playwright script ¹ | 139 | 4 | 143 | -19% | 4/4 PNGs | 1,497 | 1,459 | 1,501 | 2.5× | 2,158 | 217.2 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 389 | 371 | 406 | — | 553 | 210.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 815 | 771 | 849 | 2.1× | 1,189 | 211.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
