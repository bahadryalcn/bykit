# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 372f59e; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 5 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.2 | 2.1 |
| rg --version | 1.8 | 1.8 |
| git --version | 2.0 | 1.9 |
| python -c pass | 8.9 | 7.9 |
| node -e 0 | 17.5 | 17.1 |
| bash -c : | 2.2 | 1.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 71.3 | 68.6 | 75.9 | — | 17.8 | 7.1 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 73.8 | 65.6 | 75.8 | 1.0× | 17.2 | 7.0 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 74.2 | 69.7 | 76.6 | 1.0× | 57.6 | 8.3 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 167 | 165 | 171 | 2.3× | 169 | 44.5 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 8.8 | 8.7 | 8.8 | — | 2.4 | 7.3 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 23.0 | 19.7 | 23.5 | 2.6× | 20.3 | 11.2 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 13.9 | 12.1 | 14.0 | 1.6× | 11.4 | 9.8 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 9.1 | 8.6 | 9.5 | — | 2.3 | 7.3 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 17.3 | 16.3 | 17.7 | 1.9× | 14.8 | 11.2 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 27.1 | 26.5 | 28.5 | 3.0× | 24.9 | 13.3 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 12.7 | 12.2 | 13.0 | 1.4× | 10.1 | 9.8 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 6.1 | 5.8 | 6.5 | — | 7.4 | 7.7 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 5.9 | 5.7 | 6.1 | 1.0× | 7.8 | 7.9 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 6.3 | 5.7 | 6.8 | 1.0× | 11.4 | 5.3 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 15.6 | 14.6 | 15.8 | 2.6× | 27.6 | 6.1 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 4.0 | 4.0 | 4.2 | 0.7× | 1.3 | 2.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 3.5 | 3.4 | 3.8 | 0.6× | 1.5 | 2.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 7.5 | 7.2 | 8.2 | — | 4.9 | 10.1 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 7.5 | 7.0 | 7.9 | 1.0× | 4.5 | 10.0 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 1.7 | 1.7 | 2.7 | 0.2× | 0.6 | 1.6 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 2.1 | 2.0 | 2.3 | 0.3× | 1.2 | 2.2 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 2.9 | 2.8 | 3.4 | 0.4× | 1.1 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 8.4 | 7.4 | 9.0 | — | 5.7 | 9.9 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 6.1 | 4.7 | 6.5 | 0.7× | 1.7 | 1.9 |
| python script | 60 | 527 | 587 | +25% | 100% | 15.0 | 14.0 | 15.1 | 1.8× | 12.0 | 9.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 3.0 | 2.6 | 3.9 | — | 1.4 | 6.5 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.7 | 1.6 | 2.9 | 0.9× | 0.9 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 3.3 | 2.8 | 3.8 | 1.1× | 1.0 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 100% | 14.4 | 12.3 | 15.1 | 4.9× | 10.9 | 10.0 |
| node -e | 19 | 59 | 78 | +20% | 100% | 22.2 | 20.7 | 22.8 | 7.5× | 21.6 | 44.5 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 3.1 | 2.7 | 3.8 | — | 1.3 | 6.2 |
| python script | 60 | 14 | 74 | +185% | 100% | 14.4 | 13.7 | 14.5 | 4.6× | 11.6 | 9.8 |
| node -e | 40 | 14 | 54 | +108% | 100% | 21.9 | 19.6 | 22.3 | 7.0× | 21.8 | 46.2 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 17.2 | 16.5 | 17.6 | — | 7.4 | 7.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 15.1 | 14.5 | 15.4 | 0.9× | 12.8 | 10.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 18.7 | 18.3 | 19.3 | 1.1× | 19.9 | 42.6 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 2.8 | 2.5 | 2.9 | — | 1.0 | 7.5 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 2.8 | 2.6 | 3.2 | 1.0× | 1.2 | 4.2 |
| python script | 55 | 124 | 179 | +41% | 100% | 12.1 | 11.1 | 12.5 | 4.4× | 9.0 | 11.1 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 3.2 | 2.6 | 3.3 | — | 0.6 | 7.5 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 5.0 | 4.7 | 6.2 | 1.6× | 1.9 | 4.3 |
| python script | 71 | 8 | 79 | +259% | 100% | 11.6 | 11.0 | 12.4 | 3.7× | 8.2 | 11.1 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 22.6 | 21.4 | 22.8 | — | 15.2 | 8.8 |
| python script | 66 | 0 | 66 | +230% | all files identical | 20.1 | 18.8 | 23.1 | 0.9× | 18.4 | 10.5 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 10.0 | 9.0 | 10.3 | 0.4× | 7.5 | 3.3 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 12.4 | 11.6 | 12.8 | 0.5× | 17.7 | 5.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 6.0 | 5.8 | 6.0 | — | 6.0 | 6.5 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 3.5 | 3.3 | 3.7 | 0.6× | 1.6 | 4.7 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 3.9 | 3.6 | 3.9 | 0.7× | 2.5 | 4.7 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | base | 100% | 13.0 | 12.4 | 13.0 | — | 9.8 | 8.2 |
| raw output | 4 | 6,035 | 6,039 | +4214% | 100% | 8.3 | 8.1 | 9.0 | 0.6× | 5.9 | 8.2 |
| | tail -40 ¹ | 12 | 792 | 804 | +474% | 14% | 10.0 | 9.8 | 11.0 | 0.8× | 8.1 | 8.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -29% | 86% | 10.3 | 9.9 | 11.7 | 0.8× | 10.3 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 129 | 137 | base | 100% | 12.6 | 12.0 | 13.8 | — | 9.5 | 8.3 |
| raw output | 4 | 6,033 | 6,037 | +4307% | 100% | 9.2 | 8.1 | 9.6 | 0.7× | 6.5 | 8.1 |
| | tail -40 ¹ | 12 | 792 | 804 | +487% | 14% | 10.8 | 9.6 | 11.3 | 0.9× | 9.1 | 8.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -29% | 86% | 10.7 | 9.9 | 11.0 | 0.8× | 8.8 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 14.3 | 13.3 | 14.6 | 1.2× | 57.9 | 9.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 11.8 | 11.5 | 11.9 | — | 53.8 | 8.7 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 21.0 | 19.9 | 22.1 | 1.8× | 81.5 | 7.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 191 | 190 | 194 | 16.3× | 391 | 36.3 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 54.3 | 53.2 | 56.1 | 4.6× | 52.0 | 2.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 51.6 | 49.9 | 52.5 | 4.4× | 48.2 | 2.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 10.5 | 9.4 | 10.8 | — | 8.6 | 9.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 9.5 | 9.0 | 9.5 | 0.9× | 7.0 | 10.1 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 2.2 | 2.0 | 2.5 | 0.2× | 1.4 | 1.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 4.0 | 2.7 | 4.1 | 0.4× | 0.9 | 2.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 4.4 | 3.2 | 4.4 | 0.4× | 1.3 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 9.7 | 8.8 | 9.8 | — | 7.5 | 9.8 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 4.1 | 3.9 | 5.6 | 0.4× | 1.5 | 2.0 |
| python script | 60 | 561 | 621 | +18% | 100% | 13.9 | 12.8 | 14.7 | 1.4× | 11.6 | 10.1 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 3.7 | 2.6 | 3.8 | — | 1.2 | 6.3 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.2 | 1.7 | 2.8 | 0.6× | 0.8 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 3.8 | 2.6 | 3.9 | 1.0× | 1.4 | 3.3 |
| python -c | 25 | 59 | 84 | +29% | 100% | 14.4 | 13.5 | 16.8 | 3.9× | 12.6 | 10.1 |
| node -e | 19 | 59 | 78 | +20% | 100% | 22.6 | 20.1 | 23.0 | 6.1× | 22.2 | 44.5 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 5.6 | 4.9 | 5.9 | — | 3.2 | 7.8 |
| python script | 60 | 174 | 234 | +26% | 100% | 16.0 | 15.7 | 16.3 | 2.9× | 13.6 | 11.2 |
| node -e | 40 | 174 | 214 | +15% | 100% | 23.5 | 21.7 | 24.4 | 4.2× | 23.8 | 47.5 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 23.8 | 22.8 | 24.4 | — | 17.7 | 13.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 23.1 | 22.6 | 24.6 | 1.0× | 22.1 | 11.2 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 31.3 | 29.5 | 31.4 | 1.3× | 31.3 | 47.0 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 3.7 | 2.6 | 3.8 | — | 1.0 | 7.5 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 3.4 | 2.3 | 3.4 | 0.9× | 0.8 | 4.2 |
| python script | 55 | 140 | 195 | +36% | 100% | 12.5 | 11.8 | 12.6 | 3.4× | 9.2 | 11.0 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 9.4 | 8.4 | 9.6 | — | 5.7 | 9.3 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 15.8 | 15.0 | 17.3 | 1.7× | 11.9 | 6.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 19.6 | 17.8 | 20.6 | 2.1× | 17.1 | 12.6 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 84.1 | 76.3 | 84.2 | — | 182 | 13.0 |
| python script | 66 | 0 | 66 | +214% | all files identical | 168 | 105 | 179 | 2.0× | 151 | 10.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 105 | 99.8 | 153 | 1.3× | 119 | 3.3 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 99.2 | 94.7 | 113 | 1.2× | 189 | 7.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 20.7 | 20.4 | 22.6 | — | 28.9 | 6.5 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 18.1 | 17.6 | 18.6 | 0.9× | 16.0 | 5.5 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 20.9 | 19.3 | 22.4 | 1.0× | 17.2 | 5.6 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | base | 100% | 16.3 | 15.5 | 17.7 | — | 13.1 | 8.4 |
| raw output | 4 | 108,039 | 108,043 | +71929% | 100% | 11.2 | 10.3 | 11.3 | 0.7× | 7.7 | 8.1 |
| | tail -40 ¹ | 12 | 872 | 884 | +489% | 14% | 13.6 | 12.2 | 13.6 | 0.8× | 11.5 | 8.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -28% | 86% | 12.1 | 11.8 | 13.6 | 0.7× | 10.3 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 14.9 | 14.8 | 16.0 | — | 13.0 | 8.2 |
| raw output | 4 | 108,041 | 108,045 | +71453% | 100% | 11.2 | 10.2 | 11.4 | 0.7× | 9.4 | 8.1 |
| | tail -40 ¹ | 12 | 872 | 884 | +485% | 14% | 12.6 | 11.9 | 13.3 | 0.8× | 11.5 | 8.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -28% | 86% | 12.5 | 12.4 | 12.6 | 0.8× | 12.1 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 38799?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 67 | 73 | base | PID found | 8.1 | 7.6 | 8.2 | — | 6.9 | 6.1 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 54 | 71 | -3% | PID found | 7.7 | 6.8 | 7.7 | 0.9× | 6.3 | 3.3 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 6/6 | 29.9 | 29.7 | 30.9 | — | 18.2 | 6.3 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 6/6 | 31.2 | 9.1 | 39.3 | 1.0× | 8.5 | 3.2 |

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
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 732 | 731 | 732 | — | 5.3 | 6.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,023 | 1,022 | 1,024 | 1.4× | 16.7 | 11.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 758 | 756 | 758 | 1.0× | 42.6 | 12.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 843 | 842 | 843 | 1.2× | 39.1 | 22.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 747 | 742 | 748 | 1.0× | 42.8 | 22.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 136 | 178 | base | 4/4 PNGs | 628 | 613 | 701 | — | 1,554 | 220.1 |
| Python Playwright script ¹ | 139 | 4 | 143 | -20% | 4/4 PNGs | 1,269 | 1,231 | 1,289 | 2.0× | 3,817 | 220.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 332 | 317 | 335 | — | 1,044 | 213.1 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 667 | 649 | 674 | 2.0× | 1,384 | 213.8 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
