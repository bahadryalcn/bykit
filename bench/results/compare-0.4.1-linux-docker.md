# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + bench changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.3 | 1.8 |
| rg --version | 1.2 | 1.0 |
| git --version | 1.3 | 1.1 |
| python -c pass | 9.7 | 8.3 |
| node -e 0 | 21.5 | 17.5 |
| bash -c : | 1.6 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 75.8 | 66.0 | 86.2 | — | 25.0 | 111.0 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 74.1 | 64.4 | 84.1 | 1.0× | 24.7 | 111.0 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 84.0 | 69.3 | 94.2 | 1.1× | 79.7 | 111.0 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 211 | 184 | 226 | 2.8× | 211 | 111.0 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 9.6 | 8.6 | 10.6 | — | 3.4 | 111.0 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 27.4 | 23.9 | 34.5 | 2.9× | 28.3 | 111.0 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 16.7 | 13.0 | 19.2 | 1.7× | 15.9 | 111.0 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 9.9 | 8.9 | 11.5 | — | 3.3 | 111.3 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 21.9 | 17.7 | 26.1 | 2.2× | 22.0 | 111.3 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 34.7 | 28.1 | 39.5 | 3.5× | 34.7 | 111.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 15.1 | 13.4 | 20.8 | 1.5× | 16.1 | 111.3 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 6.3 | 5.6 | 7.7 | 1.0× | 9.0 | 111.8 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 6.2 | 5.5 | 6.9 | — | 8.9 | 111.8 |
| rg -n | 5 | 1,858 | 1,863 | +19% | 100% | 6.4 | 5.3 | 6.9 | 1.0× | 13.2 | 111.8 |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 16.5 | 15.3 | 18.3 | 2.7× | 32.9 | 111.8 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 4.5 | 4.2 | 4.8 | 0.7× | 3.3 | 111.8 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 4.1 | 3.7 | 4.2 | 0.7× | 2.9 | 111.8 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 7.3 | 6.7 | 8.1 | — | 7.1 | 111.8 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 7.4 | 6.5 | 8.3 | 1.0× | 7.3 | 111.8 |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 2.0 | 1.1 | 2.2 | 0.3× | 0.8 | 111.8 |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 2.4 | 2.2 | 2.6 | 0.3× | 1.3 | 111.8 |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 2.2 | 1.9 | 2.7 | 0.3× | 2.0 | 111.8 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 7.7 | 6.5 | 8.8 | — | 7.7 | 111.8 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 3.6 | 3.3 | 4.0 | 0.5× | 2.1 | 111.8 |
| python script | 60 | 527 | 587 | +25% | 100% | 14.2 | 11.6 | 16.4 | 1.8× | 14.0 | 111.8 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 2.5 | 2.0 | 3.1 | — | 2.3 | 111.8 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.0 | 1.0 | 2.3 | 0.8× | 0.8 | 111.8 |
| jq | 5 | 59 | 64 | -2% | 100% | 2.4 | 2.0 | 3.1 | 0.9× | 1.8 | 111.8 |
| python -c | 25 | 59 | 84 | +29% | 100% | 16.1 | 12.8 | 19.6 | 6.5× | 16.1 | 111.8 |
| node -e | 19 | 59 | 78 | +20% | 100% | 24.8 | 21.7 | 32.9 | 10.0× | 26.5 | 111.8 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 2.6 | 2.0 | 3.2 | — | 2.4 | 111.8 |
| python script | 60 | 14 | 74 | +185% | 100% | 17.3 | 13.0 | 21.1 | 6.6× | 16.8 | 111.8 |
| node -e | 40 | 14 | 54 | +108% | 100% | 25.9 | 21.5 | 29.1 | 9.9× | 26.5 | 111.8 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.8 | 16.0 | 20.9 | — | 10.6 | 111.8 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 18.3 | 13.9 | 24.5 | 1.0× | 18.8 | 111.8 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 23.5 | 18.8 | 30.6 | 1.3× | 25.0 | 111.8 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 2.6 | 1.9 | 3.1 | — | 2.5 | 111.8 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 2.1 | 1.7 | 2.6 | 0.8× | 1.9 | 111.8 |
| python script | 55 | 124 | 179 | +41% | 100% | 14.7 | 10.2 | 16.0 | 5.6× | 13.8 | 111.8 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 2.6 | 2.0 | 3.2 | — | 2.4 | 111.8 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 3.9 | 2.8 | 4.9 | 1.5× | 3.6 | 111.8 |
| python script | 71 | 8 | 79 | +259% | 100% | 14.3 | 11.6 | 17.6 | 5.6× | 14.2 | 111.8 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 75.7 | 56.3 | 85.3 | — | 40.3 | 111.8 |
| python script | 66 | 0 | 66 | -88% | all files identical | 25.3 | 19.9 | 31.8 | 0.3× | 26.2 | 111.8 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 10.6 | 9.0 | 14.6 | 0.1× | 9.6 | 111.8 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -96% | all files identical | 15.2 | 12.6 | 17.5 | 0.2× | 22.5 | 111.8 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 8.9 | 7.9 | 10.9 | — | 11.1 | 111.8 |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 3.9 | 2.8 | 4.9 | 0.4× | 3.6 | 111.8 |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 4.0 | 3.1 | 5.5 | 0.4× | 3.8 | 111.8 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 679 | 687 | base | 100% | 26.5 | 20.5 | 29.8 | — | 22.6 | 111.8 |
| raw output | 4 | 6,035 | 6,039 | +779% | 100% | 10.6 | 8.3 | 13.8 | 0.4× | 10.4 | 111.8 |
| | tail -40 ¹ | 12 | 792 | 804 | +17% | 14% | 12.7 | 9.4 | 15.5 | 0.5× | 11.1 | 111.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -85% | 86% | 12.5 | 9.3 | 15.7 | 0.5× | 12.0 | 111.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 441 | 449 | base | 100% | 21.5 | 19.5 | 24.9 | — | 20.5 | 111.8 |
| raw output | 4 | 6,033 | 6,037 | +1245% | 100% | 9.1 | 7.7 | 10.8 | 0.4× | 9.3 | 111.8 |
| | tail -40 ¹ | 12 | 792 | 804 | +79% | 14% | 10.8 | 9.3 | 13.3 | 0.5× | 10.2 | 111.8 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -78% | 86% | 10.2 | 9.0 | 12.7 | 0.5× | 9.6 | 111.8 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 13.7 | 12.2 | 18.5 | 1.1× | 63.9 | 117.7 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 12.2 | 10.5 | 14.5 | — | 61.8 | 117.7 |
| rg -n | 5 | 38,270 | 38,275 | +21% | 100% | 24.9 | 17.8 | 27.0 | 2.1× | 94.3 | 117.7 |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 231 | 200 | 247 | 19.0× | 478 | 117.7 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 60.5 | 51.0 | 66.6 | 5.0× | 59.2 | 117.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 56.3 | 49.4 | 64.7 | 4.6× | 55.6 | 117.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 9.3 | 8.3 | 12.0 | 1.0× | 9.4 | 121.4 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 9.7 | 7.9 | 11.9 | — | 9.8 | 121.4 |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 2.5 | 2.1 | 2.8 | 0.3× | 1.1 | 121.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 3.2 | 2.8 | 3.7 | 0.3× | 2.1 | 121.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 2.4 | 2.1 | 2.8 | 0.3× | 2.3 | 121.4 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 9.4 | 8.2 | 11.0 | — | 9.4 | 121.4 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 4.1 | 3.1 | 4.5 | 0.4× | 2.4 | 121.4 |
| python script | 60 | 561 | 621 | +18% | 100% | 14.4 | 12.7 | 16.7 | 1.5× | 14.8 | 121.4 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 2.4 | 1.9 | 2.7 | — | 2.1 | 121.4 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.0 | 1.8 | 2.4 | 0.9× | 0.8 | 121.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 2.2 | 1.9 | 2.5 | 0.9× | 1.7 | 121.4 |
| python -c | 25 | 59 | 84 | +29% | 100% | 14.3 | 12.6 | 19.0 | 6.0× | 15.0 | 121.4 |
| node -e | 19 | 59 | 78 | +20% | 100% | 23.6 | 21.6 | 26.5 | 10.0× | 24.2 | 121.4 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 4.7 | 4.0 | 5.8 | — | 4.6 | 121.4 |
| python script | 60 | 174 | 234 | +26% | 100% | 17.4 | 14.3 | 20.5 | 3.7× | 17.1 | 121.4 |
| node -e | 40 | 174 | 214 | +15% | 100% | 25.5 | 22.9 | 29.2 | 5.5× | 26.7 | 121.4 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 28.0 | 23.3 | 34.2 | — | 24.0 | 121.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 26.9 | 22.4 | 30.5 | 1.0× | 26.8 | 121.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 40.9 | 35.1 | 49.8 | 1.5× | 43.2 | 121.4 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 2.4 | 1.8 | 3.5 | — | 2.3 | 121.4 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 1.8 | 1.5 | 2.3 | 0.8× | 1.6 | 121.4 |
| python script | 55 | 140 | 195 | +36% | 100% | 12.9 | 11.1 | 16.4 | 5.3× | 12.8 | 121.4 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 8.2 | 7.1 | 10.6 | — | 8.3 | 121.4 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 14.9 | 12.1 | 16.4 | 1.8× | 15.0 | 121.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 20.4 | 17.5 | 23.3 | 2.5× | 20.3 | 121.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 858 | 781 | 883 | — | 653 | 121.4 |
| python script | 66 | 0 | 66 | -96% | all files identical | 140 | 120 | 174 | 0.2× | 144 | 121.4 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 122 | 110 | 129 | 0.1× | 127 | 121.4 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -99% | all files identical | 115 | 102 | 123 | 0.1× | 205 | 121.4 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 13.6 | 12.6 | 19.0 | — | 24.0 | 122.4 |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 9.0 | 8.0 | 10.5 | 0.7× | 9.9 | 122.4 |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 11.5 | 10.4 | 12.8 | 0.8× | 12.6 | 122.4 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 742 | 750 | base | 100% | 24.6 | 21.2 | 29.3 | — | 22.9 | 122.4 |
| raw output | 4 | 108,039 | 108,043 | +14306% | 100% | 11.5 | 9.5 | 12.6 | 0.5× | 10.9 | 122.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +18% | 14% | 13.0 | 11.2 | 13.7 | 0.5× | 12.0 | 122.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 12.3 | 11.1 | 14.2 | 0.5× | 11.7 | 122.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 486 | 494 | base | 100% | 27.7 | 21.8 | 31.4 | — | 25.0 | 122.4 |
| raw output | 4 | 108,041 | 108,045 | +21771% | 100% | 11.6 | 9.7 | 15.1 | 0.4× | 11.8 | 122.4 |
| | tail -40 ¹ | 12 | 872 | 884 | +79% | 14% | 13.4 | 11.0 | 16.8 | 0.5× | 12.8 | 122.4 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 13.8 | 11.2 | 16.7 | 0.5× | 13.9 | 122.4 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 36571?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 68 | 74 | base | PID found | 8.5 | 7.5 | 9.2 | — | 8.1 | 122.4 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 53 | 70 | -5% | PID found | 6.9 | 5.9 | 7.4 | 0.8× | 6.6 | 122.4 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 85 | 93 | base | freed 9/9 | 126 | 125 | 127 | — | 22.7 | 122.4 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -81% | freed 9/9 | 37.2 | 25.7 | 42.3 | 0.3× | 8.9 | 122.4 |

#### Serve a fixture directory: start → first HTTP 200

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | base | 200 OK | 11.2 | 10.3 | 11.4 | — | 2.5 | 123.2 |
| python -m http.server | 11 | 35 | 46 | +15% | 200 OK | 37.5 | 33.2 | 39.8 | 3.4× | 37.0 | 123.2 |
| node inline server | 227 | 13 | 240 | +500% | 200 OK | 33.4 | 30.2 | 36.4 | 3.0× | 34.1 | 123.2 |

#### Wait until a server answers

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 806 | 805 | 806 | — | 3.7 | 123.2 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,028 | 1,023 | 1,029 | 1.3× | 21.2 | 123.2 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 768 | 764 | 776 | 1.0× | 52.5 | 123.2 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 851 | 844 | 857 | 1.1× | 49.9 | 123.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 751 | 748 | 756 | 0.9× | 50.5 | 123.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | base | 4/4 PNGs | 649 | 599 | 649 | — | 801 | 219.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | -19% | 4/4 PNGs | 1,542 | 1,484 | 1,559 | 2.4× | 2,243 | 216.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 401 | 375 | 772 | — | 651 | 215.4 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 880 | 791 | 911 | 2.2× | 1,215 | 209.9 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
