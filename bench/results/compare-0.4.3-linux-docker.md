# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 372f59e; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.4 | 1.3 |
| rg --version | 1.0 | 0.9 |
| git --version | 1.1 | 1.0 |
| python -c pass | 8.2 | 7.2 |
| node -e 0 | 18.7 | 15.3 |
| bash -c : | 1.3 | 1.1 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 62.4 | 58.7 | 66.0 | — | 16.7 | 113.2 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 60.6 | 57.7 | 68.1 | 1.0× | 16.3 | 113.2 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 64.7 | 60.3 | 71.0 | 1.0× | 64.1 | 113.2 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 169 | 155 | 178 | 2.7× | 171 | 113.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 8.1 | 7.4 | 8.4 | — | 2.3 | 113.2 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 21.6 | 19.5 | 23.9 | 2.7× | 21.7 | 113.2 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 12.6 | 10.6 | 15.0 | 1.6× | 12.5 | 113.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 8.4 | 7.9 | 9.0 | — | 2.3 | 113.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 17.5 | 15.7 | 18.7 | 2.1× | 17.3 | 113.2 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 26.9 | 24.3 | 29.8 | 3.2× | 27.0 | 113.2 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 12.5 | 11.0 | 13.6 | 1.5× | 12.3 | 113.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 5.2 | 4.9 | 6.1 | — | 7.5 | 113.7 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 5.6 | 4.7 | 6.2 | 1.1× | 7.7 | 113.7 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 5.6 | 5.0 | 6.1 | 1.1× | 11.8 | 113.7 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 15.0 | 14.2 | 15.6 | 2.9× | 29.2 | 113.7 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 4.3 | 3.5 | 4.7 | 0.8× | 3.1 | 113.7 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 3.8 | 3.6 | 4.2 | 0.7× | 2.7 | 113.7 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 6.6 | 6.2 | 6.9 | — | 6.5 | 113.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 6.6 | 6.1 | 7.7 | 1.0× | 6.6 | 113.7 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 1.9 | 1.0 | 2.1 | 0.3× | 0.7 | 113.7 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 2.3 | 2.1 | 2.6 | 0.4× | 1.2 | 113.7 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 2.1 | 2.1 | 2.6 | 0.3× | 2.1 | 113.7 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 6.4 | 6.0 | 7.2 | — | 6.4 | 113.7 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 3.2 | 3.0 | 3.4 | 0.5× | 1.7 | 113.7 |
| python script | 60 | 527 | 587 | +25% | 100% | 11.9 | 10.9 | 13.1 | 1.9× | 11.8 | 113.7 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 1.8 | 1.5 | 2.1 | — | 1.6 | 113.7 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.8 | 1.7 | 2.0 | 1.0× | 0.7 | 113.7 |
| jq | 5 | 59 | 64 | -2% | 100% | 1.9 | 1.7 | 2.1 | 1.1× | 1.3 | 113.7 |
| python -c | 25 | 59 | 84 | +29% | 100% | 13.1 | 11.1 | 15.0 | 7.2× | 13.3 | 113.7 |
| node -e | 19 | 59 | 78 | +20% | 100% | 20.6 | 18.1 | 22.1 | 11.3× | 20.8 | 113.7 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 1.9 | 1.7 | 2.3 | — | 1.8 | 113.7 |
| python script | 60 | 14 | 74 | +185% | 100% | 14.2 | 12.4 | 15.7 | 7.6× | 13.9 | 113.7 |
| node -e | 40 | 14 | 54 | +108% | 100% | 21.1 | 18.9 | 23.7 | 11.2× | 22.1 | 113.7 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 15.7 | 14.6 | 16.6 | — | 6.6 | 113.7 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 14.7 | 13.1 | 17.5 | 0.9× | 14.9 | 113.7 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 19.4 | 16.8 | 20.3 | 1.2× | 19.7 | 113.7 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 1.9 | 1.7 | 2.4 | — | 1.8 | 113.7 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 1.7 | 1.4 | 1.9 | 0.9× | 1.5 | 113.7 |
| python script | 55 | 124 | 179 | +41% | 100% | 12.0 | 11.0 | 14.1 | 6.2× | 11.9 | 113.7 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 2.0 | 1.6 | 2.4 | — | 1.8 | 113.7 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 3.2 | 2.7 | 3.9 | 1.6× | 2.9 | 113.7 |
| python script | 71 | 8 | 79 | +259% | 100% | 11.2 | 10.4 | 12.2 | 5.7× | 11.0 | 113.7 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 10 | 20 | base | all files identical | 22.4 | 20.7 | 23.9 | — | 16.1 | 113.7 |
| python script | 66 | 0 | 66 | +230% | all files identical | 20.3 | 18.2 | 22.2 | 0.9× | 20.2 | 113.7 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | +0% | all files identical | 9.2 | 8.0 | 10.3 | 0.4× | 6.8 | 113.7 |
| rg -l | xargs sed -i | 20 | 0 | 20 | +0% | all files identical | 12.1 | 11.0 | 13.0 | 0.5× | 17.8 | 113.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 5.2 | 5.0 | 5.5 | — | 6.0 | 113.7 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 2.7 | 2.5 | 3.0 | 0.5× | 2.6 | 113.7 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 3.0 | 2.7 | 3.2 | 0.6× | 2.8 | 113.7 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | base | 100% | 12.4 | 11.2 | 14.4 | — | 12.1 | 113.7 |
| raw output | 4 | 6,035 | 6,039 | +4123% | 100% | 7.9 | 7.1 | 9.0 | 0.6× | 7.8 | 113.7 |
| | tail -40 ¹ | 12 | 792 | 804 | +462% | 14% | 10.0 | 8.7 | 11.0 | 0.8× | 9.2 | 113.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -30% | 86% | 9.6 | 8.6 | 10.7 | 0.8× | 9.5 | 113.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | base | 100% | 12.3 | 11.2 | 12.5 | — | 11.4 | 113.7 |
| raw output | 4 | 6,033 | 6,037 | +4182% | 100% | 8.3 | 7.4 | 9.1 | 0.7× | 8.1 | 113.7 |
| | tail -40 ¹ | 12 | 792 | 804 | +470% | 14% | 9.6 | 8.7 | 10.5 | 0.8× | 8.5 | 113.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -31% | 86% | 9.5 | 8.7 | 10.2 | 0.8× | 8.5 | 113.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.3s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 12.9 | 11.4 | 13.8 | 1.2× | 57.3 | 118.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 10.9 | 10.2 | 11.8 | — | 54.8 | 118.4 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 22.0 | 18.8 | 23.9 | 2.0× | 82.3 | 118.4 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 201 | 190 | 211 | 18.3× | 412 | 118.4 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 55.8 | 52.6 | 58.5 | 5.1× | 54.7 | 118.4 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 51.1 | 49.2 | 54.2 | 4.7× | 50.5 | 118.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 8.6 | 7.7 | 10.0 | — | 8.7 | 121.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 8.6 | 8.0 | 9.4 | 1.0× | 8.4 | 121.4 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 2.2 | 1.4 | 2.5 | 0.3× | 0.9 | 121.4 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 2.9 | 2.7 | 3.5 | 0.3× | 1.9 | 121.4 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 2.3 | 2.0 | 2.6 | 0.3× | 2.2 | 121.4 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 8.3 | 7.6 | 8.8 | — | 8.0 | 121.4 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 3.5 | 3.2 | 4.1 | 0.4× | 1.9 | 121.4 |
| python script | 60 | 561 | 621 | +18% | 100% | 13.2 | 11.9 | 14.5 | 1.6× | 13.1 | 121.4 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 1.8 | 1.5 | 2.0 | — | 1.6 | 121.4 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.8 | 1.7 | 2.1 | 1.0× | 0.7 | 121.4 |
| jq | 5 | 59 | 64 | -2% | 100% | 1.9 | 1.8 | 2.2 | 1.1× | 1.3 | 121.4 |
| python -c | 25 | 59 | 84 | +29% | 100% | 13.0 | 11.8 | 15.0 | 7.3× | 13.2 | 121.4 |
| node -e | 19 | 59 | 78 | +20% | 100% | 19.8 | 17.5 | 20.8 | 11.1× | 20.1 | 121.4 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 4.3 | 3.7 | 5.0 | — | 4.2 | 121.4 |
| python script | 60 | 174 | 234 | +26% | 100% | 16.0 | 13.5 | 19.8 | 3.7× | 15.9 | 121.4 |
| node -e | 40 | 174 | 214 | +15% | 100% | 25.8 | 20.9 | 28.1 | 6.0× | 26.4 | 121.4 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.3 | 12.3 | 26.7 | — | 17.6 | 121.4 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 22.6 | 20.2 | 26.7 | 1.6× | 23.1 | 121.4 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 33.7 | 29.4 | 36.1 | 2.4× | 33.3 | 121.4 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 2.0 | 1.6 | 2.1 | — | 1.7 | 121.4 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 1.7 | 1.4 | 1.8 | 0.8× | 1.5 | 121.4 |
| python script | 55 | 140 | 195 | +36% | 100% | 11.4 | 10.1 | 12.2 | 5.8× | 11.3 | 121.4 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 8.1 | 7.3 | 8.6 | — | 7.8 | 121.4 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 13.9 | 12.8 | 15.1 | 1.7× | 13.6 | 121.4 |
| python script | 71 | 9 | 80 | +248% | 100% | 17.6 | 16.6 | 19.1 | 2.2× | 17.2 | 121.4 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 11 | 21 | base | all files identical | 63.7 | 62.1 | 65.0 | — | 168 | 121.4 |
| python script | 66 | 0 | 66 | +214% | all files identical | 113 | 103 | 162 | 1.8× | 126 | 121.4 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -5% | all files identical | 101 | 97.5 | 103 | 1.6× | 100 | 121.4 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -5% | all files identical | 96.8 | 90.7 | 106 | 1.5× | 176 | 121.4 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 21.1 | 19.5 | 22.6 | — | 27.8 | 122.3 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 17.4 | 16.3 | 18.4 | 0.8× | 17.8 | 122.3 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 19.4 | 18.7 | 20.7 | 0.9× | 20.9 | 122.3 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | base | 100% | 15.1 | 13.7 | 16.2 | — | 14.3 | 122.3 |
| raw output | 4 | 108,039 | 108,043 | +70516% | 100% | 10.2 | 8.9 | 11.0 | 0.7× | 10.0 | 122.3 |
| | tail -40 ¹ | 12 | 872 | 884 | +478% | 14% | 11.9 | 10.7 | 12.8 | 0.8× | 10.8 | 122.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -29% | 86% | 11.1 | 10.3 | 11.6 | 0.7× | 10.5 | 122.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 150 | 158 | base | 100% | 15.2 | 13.8 | 16.9 | — | 14.8 | 122.3 |
| raw output | 4 | 108,041 | 108,045 | +68283% | 100% | 9.6 | 8.9 | 11.0 | 0.6× | 9.6 | 122.3 |
| | tail -40 ¹ | 12 | 872 | 884 | +459% | 14% | 10.9 | 10.4 | 12.6 | 0.7× | 9.8 | 122.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -31% | 86% | 11.3 | 10.2 | 13.5 | 0.7× | 10.7 | 122.3 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 35995?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 67 | 73 | base | PID found | 7.1 | 6.8 | 7.9 | — | 7.1 | 122.3 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 54 | 71 | -3% | PID found | 6.4 | 5.6 | 7.0 | 0.9× | 6.2 | 122.3 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 9/9 | 28.3 | 27.3 | 28.6 | — | 17.6 | 122.3 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 9/9 | 33.9 | 8.7 | 45.9 | 1.2× | 7.9 | 122.3 |

#### Serve a fixture directory: start → first HTTP 200

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 33 | 42 | base | 200 OK | 11.0 | 10.7 | 11.0 | — | 1.9 | 123.1 |
| python -m http.server | 11 | 35 | 46 | +10% | 200 OK | 32.5 | 30.2 | 35.1 | 3.0× | 32.9 | 123.1 |
| node inline server | 227 | 13 | 240 | +471% | 200 OK | 29.3 | 25.8 | 31.1 | 2.7× | 29.9 | 123.1 |

#### Wait until a server answers

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 730 | 730 | 731 | — | 5.1 | 123.1 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,023 | 1,022 | 1,025 | 1.4× | 16.6 | 123.1 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 759 | 756 | 760 | 1.0× | 42.8 | 123.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 844 | 839 | 845 | 1.2× | 41.9 | 123.1 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 743 | 739 | 745 | 1.0× | 42.0 | 123.1 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 137 | 179 | base | 4/4 PNGs | 456 | 452 | 465 | — | 1,418 | 215.1 |
| Python Playwright script ¹ | 139 | 4 | 143 | -20% | 4/4 PNGs | 1,227 | 1,215 | 1,231 | 2.7× | 3,776 | 220.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 339 | 324 | 344 | — | 1,038 | 214.2 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 658 | 649 | 661 | 1.9× | 1,388 | 215.6 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
