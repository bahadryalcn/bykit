# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 5 runs after 1 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 2.1 | 2.0 |
| rg --version | 1.8 | 1.7 |
| git --version | 1.9 | 1.8 |
| python -c pass | 8.3 | 8.3 |
| node -e 0 | 16.9 | 16.8 |
| bash -c : | 1.9 | 1.9 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 65.0 | 62.7 | 68.2 | — | 16.9 | 6.8 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 66.0 | 63.9 | 66.6 | 1.0× | 16.4 | 6.9 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 66.5 | 64.0 | 68.4 | 1.0× | 50.2 | 8.3 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 158 | 154 | 161 | 2.4× | 158 | 44.5 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 9.2 | 7.9 | 9.5 | — | 2.5 | 7.2 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 22.3 | 20.1 | 22.4 | 2.4× | 19.0 | 11.2 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 12.5 | 11.6 | 12.9 | 1.4× | 11.7 | 9.9 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 8.5 | 8.2 | 9.8 | — | 2.3 | 7.0 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 16.9 | 15.5 | 17.1 | 2.0× | 14.4 | 11.2 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 24.5 | 24.1 | 24.8 | 2.9× | 21.6 | 13.2 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 12.1 | 11.1 | 12.9 | 1.4× | 11.1 | 9.9 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 5.7 | 5.4 | 5.9 | — | 8.2 | 7.9 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 6.6 | 5.2 | 6.7 | 1.2× | 7.9 | 8.2 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 6.5 | 6.4 | 6.9 | 1.1× | 10.6 | 5.1 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 14.4 | 14.2 | 14.5 | 2.5× | 27.9 | 6.6 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 3.6 | 3.5 | 4.7 | 0.6× | 1.1 | 1.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 3.4 | 3.2 | 3.9 | 0.6× | 2.4 | 2.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 9.0 | 7.9 | 9.3 | — | 5.1 | 9.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 8.9 | 7.4 | 9.4 | 1.0× | 6.6 | 9.6 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 2.2 | 2.1 | 2.8 | 0.2× | 0.8 | 1.6 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 3.3 | 2.6 | 3.4 | 0.4× | 0.8 | 2.2 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 4.2 | 4.0 | 4.4 | 0.5× | 1.0 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 8.1 | 7.0 | 8.2 | — | 5.3 | 9.6 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 4.0 | 3.7 | 6.0 | 0.5× | 1.4 | 1.9 |
| python script | 60 | 527 | 587 | +25% | 100% | 13.9 | 11.2 | 14.1 | 1.7× | 9.9 | 9.6 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 3.1 | 2.5 | 3.4 | — | 0.9 | 6.5 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.7 | 1.6 | 2.9 | 0.5× | 0.9 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 2.9 | 2.6 | 4.0 | 0.9× | 1.6 | 3.2 |
| python -c | 25 | 59 | 84 | +29% | 100% | 15.1 | 13.6 | 16.3 | 4.8× | 12.9 | 9.9 |
| node -e | 19 | 59 | 78 | +20% | 100% | 20.3 | 19.8 | 21.3 | 6.4× | 21.1 | 44.5 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 4.2 | 3.7 | 4.2 | — | 1.4 | 6.4 |
| python script | 60 | 14 | 74 | +185% | 100% | 14.0 | 13.6 | 14.7 | 3.4× | 12.6 | 9.8 |
| node -e | 40 | 14 | 54 | +108% | 100% | 23.1 | 20.8 | 23.9 | 5.6× | 22.6 | 46.2 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 16.3 | 16.0 | 16.4 | — | 7.4 | 7.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 15.6 | 15.1 | 18.6 | 1.0× | 16.3 | 10.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 22.5 | 18.8 | 23.5 | 1.4× | 21.8 | 42.7 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 2.9 | 2.6 | 3.1 | — | 1.2 | 7.6 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 2.8 | 2.4 | 3.1 | 1.0× | 1.2 | 4.3 |
| python script | 55 | 124 | 179 | +41% | 100% | 12.3 | 10.7 | 13.2 | 4.3× | 10.2 | 11.0 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 4.2 | 3.9 | 4.3 | — | 1.1 | 7.4 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 6.1 | 5.0 | 7.9 | 1.4× | 1.8 | 4.3 |
| python script | 71 | 8 | 79 | +259% | 100% | 14.1 | 13.5 | 14.4 | 3.3× | 11.0 | 11.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 157 | 167 | base | all files identical | 44.7 | 44.1 | 45.5 | — | 34.4 | 8.9 |
| python script | 66 | 0 | 66 | -60% | all files identical | 21.8 | 19.5 | 22.2 | 0.5× | 19.9 | 10.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -88% | all files identical | 11.4 | 10.3 | 11.6 | 0.3× | 8.3 | 3.2 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -88% | all files identical | 15.2 | 13.8 | 16.1 | 0.3× | 19.1 | 6.6 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 6.4 | 6.0 | 6.5 | — | 6.2 | 6.5 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 3.7 | 3.4 | 3.8 | 0.6× | 1.9 | 4.7 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 3.9 | 3.6 | 4.0 | 0.6× | 1.9 | 4.8 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | base | 100% | 11.9 | 11.8 | 12.8 | — | 9.6 | 8.2 |
| raw output | 4 | 6,035 | 6,039 | +4123% | 100% | 8.8 | 7.9 | 9.2 | 0.7× | 6.2 | 8.1 |
| | tail -40 ¹ | 12 | 792 | 804 | +462% | 14% | 10.5 | 9.1 | 10.6 | 0.9× | 8.0 | 8.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -30% | 86% | 10.2 | 9.1 | 10.8 | 0.9× | 8.6 | 8.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | base | 100% | 12.3 | 12.0 | 12.4 | — | 9.7 | 8.1 |
| raw output | 4 | 6,033 | 6,037 | +4212% | 100% | 9.4 | 7.7 | 10.0 | 0.8× | 6.6 | 8.0 |
| | tail -40 ¹ | 12 | 792 | 804 | +474% | 14% | 10.7 | 9.8 | 10.9 | 0.9× | 8.0 | 8.1 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -31% | 86% | 10.3 | 9.1 | 10.4 | 0.8× | 9.4 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 15.1 | 14.4 | 15.2 | 1.2× | 57.2 | 8.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 12.2 | 10.6 | 13.9 | — | 55.4 | 8.5 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 22.0 | 18.0 | 22.3 | 1.8× | 77.0 | 7.7 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 190 | 188 | 193 | 15.6× | 401 | 36.0 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 55.3 | 52.1 | 55.7 | 4.6× | 51.6 | 2.5 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 50.1 | 45.9 | 50.2 | 4.1× | 46.3 | 2.4 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 8.7 | 8.0 | 9.5 | — | 7.2 | 9.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 8.7 | 8.6 | 9.4 | 1.0× | 7.5 | 10.4 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 2.1 | 1.8 | 3.2 | 0.2× | 1.4 | 1.8 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 2.7 | 2.6 | 3.6 | 0.3× | 0.9 | 2.2 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 3.0 | 2.9 | 3.5 | 0.3× | 0.6 | 4.6 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 10.2 | 8.3 | 10.4 | — | 7.0 | 9.8 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 5.3 | 4.1 | 6.2 | 0.5× | 1.6 | 2.0 |
| python script | 60 | 561 | 621 | +18% | 100% | 14.3 | 13.4 | 14.5 | 1.4× | 11.1 | 10.1 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 2.5 | 2.3 | 2.8 | — | 1.1 | 6.4 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.6 | 1.5 | 2.9 | 0.6× | 0.7 | 1.6 |
| jq | 5 | 59 | 64 | -2% | 100% | 2.8 | 2.6 | 3.0 | 1.1× | 1.0 | 3.2 |
| python -c | 25 | 59 | 84 | +29% | 100% | 14.8 | 12.8 | 15.1 | 5.8× | 11.8 | 10.0 |
| node -e | 19 | 59 | 78 | +20% | 100% | 20.7 | 19.8 | 21.6 | 8.2× | 20.7 | 44.6 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 5.0 | 4.6 | 5.0 | — | 2.3 | 7.9 |
| python script | 60 | 174 | 234 | +26% | 100% | 15.8 | 14.6 | 16.9 | 3.2× | 13.0 | 11.3 |
| node -e | 40 | 174 | 214 | +15% | 100% | 23.4 | 22.7 | 24.5 | 4.7× | 23.9 | 47.5 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 24.1 | 23.2 | 24.2 | — | 17.2 | 12.9 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 21.4 | 19.9 | 23.4 | 0.9× | 20.3 | 11.3 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 30.2 | 28.4 | 30.4 | 1.3× | 30.8 | 46.9 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 2.6 | 2.5 | 2.7 | — | 1.0 | 7.7 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 2.4 | 2.2 | 2.8 | 0.9× | 0.8 | 4.2 |
| python script | 55 | 140 | 195 | +36% | 100% | 11.8 | 11.0 | 12.3 | 4.5× | 10.0 | 11.1 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 9.5 | 8.2 | 9.5 | — | 4.9 | 9.2 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 14.4 | 13.7 | 17.2 | 1.5× | 10.3 | 6.3 |
| python script | 71 | 9 | 80 | +248% | 100% | 18.1 | 16.9 | 18.7 | 1.9× | 15.2 | 12.8 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 168 | 178 | base | all files identical | 638 | 228 | 654 | — | 541 | 12.9 |
| python script | 66 | 0 | 66 | -63% | all files identical | 160 | 104 | 168 | 0.3× | 153 | 10.6 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -89% | all files identical | 103 | 99.5 | 103 | 0.2× | 101 | 3.3 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -89% | all files identical | 93.2 | 88.7 | 140 | 0.1× | 183 | 7.7 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 22.0 | 20.6 | 22.0 | — | 28.5 | 6.4 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 19.9 | 17.5 | 20.1 | 0.9× | 17.2 | 5.5 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 19.9 | 19.0 | 20.8 | 0.9× | 17.9 | 5.4 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 15.9 | 14.3 | 16.1 | — | 12.9 | 8.2 |
| raw output | 4 | 108,039 | 108,043 | +70981% | 100% | 9.9 | 9.3 | 10.3 | 0.6× | 8.0 | 8.2 |
| | tail -40 ¹ | 12 | 872 | 884 | +482% | 14% | 11.4 | 11.0 | 12.0 | 0.7× | 9.9 | 8.3 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -29% | 86% | 12.9 | 11.6 | 12.9 | 0.8× | 10.8 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 147 | 155 | base | 100% | 14.4 | 14.2 | 14.5 | — | 11.4 | 8.3 |
| raw output | 4 | 108,041 | 108,045 | +69606% | 100% | 10.2 | 9.7 | 10.2 | 0.7× | 7.9 | 8.1 |
| | tail -40 ¹ | 12 | 872 | 884 | +470% | 14% | 11.2 | 10.7 | 11.5 | 0.8× | 10.0 | 8.2 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -30% | 86% | 11.0 | 10.9 | 11.2 | 0.8× | 9.5 | 8.1 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 55291?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 67 | 73 | base | PID found | 7.4 | 7.2 | 7.9 | — | 6.7 | 6.0 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | -5% | PID found | 6.2 | 6.1 | 6.5 | 0.8× | 5.6 | 3.3 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 6/6 | 29.6 | 29.3 | 30.0 | — | 16.7 | 6.1 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 6/6 | 35.0 | 33.3 | 37.1 | 1.2× | 8.4 | 3.2 |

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
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 732 | 731 | 732 | — | 4.6 | 6.3 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,024 | 1,022 | 1,024 | 1.4× | 18.9 | 11.9 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 756 | 755 | 759 | 1.0× | 41.0 | 12.1 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 845 | 837 | 846 | 1.2× | 39.9 | 22.2 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 744 | 741 | 744 | 1.0× | 40.4 | 22.2 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | base | 4/4 PNGs | 451 | 433 | 467 | — | 1,412 | 219.1 |
| Python Playwright script ¹ | 139 | 4 | 143 | -19% | 4/4 PNGs | 1,165 | 1,149 | 1,188 | 2.6× | 3,708 | 220.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 331 | 317 | 332 | — | 1,022 | 213.8 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 629 | 603 | 631 | 1.9× | 1,322 | 211.3 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
