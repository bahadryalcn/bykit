# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.3 | 1.2 |
| rg --version | 1.0 | 0.9 |
| git --version | 1.1 | 0.9 |
| python -c pass | 7.6 | 6.8 |
| node -e 0 | 15.6 | 14.1 |
| bash -c : | 1.2 | 1.0 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 27.2 | 25.8 | 28.9 | — | 14.6 | 113.2 |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 27.1 | 23.9 | 28.4 | 1.0× | 13.9 | 113.2 |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 59.9 | 56.6 | 63.7 | 2.2× | 58.5 | 113.2 |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 152 | 144 | 169 | 5.6× | 156 | 113.2 |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 4.0 | 3.4 | 4.5 | — | 2.3 | 113.2 |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 20.0 | 17.7 | 23.5 | 5.0× | 20.4 | 113.2 |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 11.8 | 10.3 | 13.4 | 2.9× | 11.7 | 113.2 |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 4.1 | 3.8 | 4.5 | — | 2.2 | 113.2 |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 16.3 | 14.7 | 19.0 | 4.0× | 16.3 | 113.2 |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 24.6 | 23.1 | 27.7 | 6.1× | 25.0 | 113.2 |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 11.8 | 10.1 | 13.7 | 2.9× | 11.7 | 113.2 |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 5.1 | 4.6 | 5.9 | — | 7.5 | 114.0 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 5.0 | 4.6 | 5.6 | 1.0× | 7.0 | 114.0 |
| rg -n | 5 | 1,858 | 1,863 | +34% | 100% | 5.6 | 5.0 | 6.2 | 1.1× | 10.6 | 114.0 |
| git grep -n | 6 | 1,778 | 1,784 | +28% | 100% | 13.8 | 13.0 | 14.3 | 2.7× | 27.5 | 114.0 |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +751% | 100% | 3.8 | 3.7 | 4.1 | 0.7× | 2.8 | 114.0 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +34% | 100% | 3.6 | 3.4 | 3.9 | 0.7× | 2.5 | 114.0 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 701 | 710 | base | 100% | 6.1 | 5.6 | 6.7 | — | 6.0 | 114.0 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 6.3 | 5.6 | 7.0 | 1.0× | 6.0 | 114.0 |
| cat | 5 | 12,154 | 12,159 | +1613% | 100% | 1.8 | 1.7 | 1.9 | 0.3× | 0.6 | 114.0 |
| grep -nE declarations | 23 | 672 | 695 | -2% | 100% | 2.1 | 2.0 | 2.4 | 0.3× | 1.1 | 114.0 |
| rg -n declarations | 22 | 672 | 694 | -2% | 100% | 2.1 | 1.8 | 2.5 | 0.3× | 2.0 | 114.0 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 6.0 | 5.6 | 6.7 | — | 6.0 | 114.0 |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 3.0 | 2.8 | 3.3 | 0.5× | 1.5 | 114.0 |
| python script | 60 | 527 | 587 | +25% | 100% | 11.4 | 10.4 | 11.7 | 1.9× | 11.2 | 114.0 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 1.7 | 1.4 | 2.0 | — | 1.5 | 114.0 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.8 | 1.6 | 1.8 | 1.0× | 0.6 | 114.0 |
| jq | 5 | 59 | 64 | -2% | 100% | 1.8 | 1.7 | 2.1 | 1.1× | 1.5 | 114.0 |
| python -c | 25 | 59 | 84 | +29% | 100% | 12.3 | 11.1 | 13.3 | 7.3× | 12.2 | 114.0 |
| node -e | 19 | 59 | 78 | +20% | 100% | 18.2 | 16.8 | 19.4 | 10.9× | 18.8 | 114.0 |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 1.9 | 1.5 | 2.4 | — | 1.7 | 114.0 |
| python script | 60 | 14 | 74 | +185% | 100% | 13.4 | 11.7 | 16.1 | 7.2× | 13.3 | 114.0 |
| node -e | 40 | 14 | 54 | +108% | 100% | 20.6 | 17.3 | 23.4 | 11.1× | 21.4 | 114.0 |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 7.3 | 6.2 | 8.5 | — | 7.1 | 114.0 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 14.7 | 13.6 | 17.0 | 2.0× | 15.1 | 114.0 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 20.3 | 16.3 | 22.5 | 2.8× | 20.9 | 114.0 |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 2.2 | 1.8 | 2.6 | — | 2.0 | 114.0 |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 1.8 | 1.5 | 2.1 | 0.8× | 1.7 | 114.0 |
| python script | 55 | 124 | 179 | +41% | 100% | 13.2 | 11.0 | 14.1 | 6.0× | 12.6 | 114.0 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 2.3 | 1.8 | 2.5 | — | 2.0 | 114.0 |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 3.4 | 3.0 | 3.9 | 1.5× | 3.1 | 114.0 |
| python script | 71 | 8 | 79 | +259% | 100% | 12.5 | 10.1 | 14.1 | 5.5× | 12.3 | 114.0 |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 157 | 167 | base | all files identical | 19.8 | 18.5 | 22.8 | — | 35.8 | 114.0 |
| python script | 66 | 0 | 66 | -60% | all files identical | 20.5 | 17.8 | 22.5 | 1.0× | 20.2 | 114.0 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -88% | all files identical | 9.1 | 7.5 | 11.6 | 0.5× | 6.9 | 114.0 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -88% | all files identical | 12.1 | 10.8 | 14.2 | 0.6× | 16.6 | 114.0 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 5.3 | 4.9 | 5.4 | — | 6.1 | 114.0 |
| git diff --stat ¹ | 4 | 140 | 144 | +57% | 100% files named | 2.7 | 2.5 | 2.9 | 0.5× | 2.6 | 114.0 |
| git diff | 2 | 2,759 | 2,761 | +2901% | 100% files named | 2.9 | 2.7 | 3.1 | 0.5× | 2.6 | 114.0 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | base | 100% | 11.1 | 10.7 | 11.5 | — | 10.4 | 114.0 |
| raw output | 4 | 6,035 | 6,039 | +4183% | 100% | 7.2 | 6.9 | 7.7 | 0.7× | 7.1 | 114.0 |
| | tail -40 ¹ | 12 | 792 | 804 | +470% | 14% | 8.6 | 8.2 | 9.5 | 0.8× | 7.1 | 114.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -29% | 86% | 8.6 | 8.1 | 9.1 | 0.8× | 7.2 | 114.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | base | 100% | 11.1 | 10.1 | 11.3 | — | 10.5 | 114.0 |
| raw output | 4 | 6,033 | 6,037 | +4243% | 100% | 7.5 | 6.7 | 7.8 | 0.7× | 7.3 | 114.0 |
| | tail -40 ¹ | 12 | 792 | 804 | +478% | 14% | 8.7 | 8.1 | 9.5 | 0.8× | 8.2 | 114.0 |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -30% | 86% | 8.7 | 8.0 | 9.5 | 0.8× | 8.3 | 114.0 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.0s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 14.5 | 12.9 | 15.1 | 1.3× | 59.2 | 118.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 11.5 | 9.6 | 13.4 | — | 56.1 | 118.9 |
| rg -n | 5 | 38,270 | 38,275 | +35% | 100% | 20.4 | 13.1 | 21.7 | 1.8× | 78.2 | 118.9 |
| git grep -n | 6 | 36,670 | 36,676 | +29% | 100% | 188 | 184 | 191 | 16.4× | 395 | 118.9 |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +740% | 100% | 54.9 | 50.0 | 56.5 | 4.8× | 53.0 | 118.9 |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +35% | 100% | 49.1 | 45.0 | 52.7 | 4.3× | 48.4 | 118.9 |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 4,053 | 4,062 | base | 100% | 8.0 | 7.4 | 8.6 | — | 7.9 | 122.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 7.7 | 7.4 | 8.5 | 1.0× | 7.4 | 122.1 |
| cat | 5 | 72,294 | 72,299 | +1680% | 100% | 2.0 | 1.9 | 2.1 | 0.3× | 0.8 | 122.1 |
| grep -nE declarations | 23 | 3,940 | 3,963 | -2% | 100% | 2.7 | 2.6 | 2.9 | 0.3× | 1.7 | 122.1 |
| rg -n declarations | 22 | 3,940 | 3,962 | -2% | 100% | 2.1 | 1.9 | 2.3 | 0.3× | 2.0 | 122.1 |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 7.8 | 7.3 | 8.7 | — | 7.9 | 122.1 |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 3.3 | 3.1 | 3.6 | 0.4× | 1.9 | 122.1 |
| python script | 60 | 561 | 621 | +18% | 100% | 11.7 | 11.1 | 13.1 | 1.5× | 11.8 | 122.1 |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 1.7 | 1.5 | 2.0 | — | 1.6 | 122.1 |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.8 | 1.7 | 1.9 | 1.1× | 0.7 | 122.1 |
| jq | 5 | 59 | 64 | -2% | 100% | 1.9 | 1.6 | 2.3 | 1.1× | 1.2 | 122.1 |
| python -c | 25 | 59 | 84 | +29% | 100% | 12.0 | 11.3 | 13.2 | 7.1× | 12.1 | 122.1 |
| node -e | 19 | 59 | 78 | +20% | 100% | 18.6 | 17.5 | 20.6 | 10.9× | 19.1 | 122.1 |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 3.6 | 3.3 | 4.1 | — | 3.5 | 122.1 |
| python script | 60 | 174 | 234 | +26% | 100% | 13.4 | 12.3 | 14.4 | 3.8× | 12.9 | 122.1 |
| node -e | 40 | 174 | 214 | +15% | 100% | 21.2 | 18.7 | 22.0 | 6.0× | 21.3 | 122.1 |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 14.8 | 12.2 | 24.3 | — | 18.3 | 122.1 |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 21.0 | 19.3 | 22.6 | 1.4× | 20.9 | 122.1 |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 29.7 | 27.6 | 32.0 | 2.0× | 30.4 | 122.1 |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 1.7 | 1.6 | 1.9 | — | 1.3 | 122.1 |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 1.4 | 1.3 | 1.6 | 0.8× | 1.3 | 122.1 |
| python script | 55 | 140 | 195 | +36% | 100% | 10.2 | 9.4 | 10.8 | 6.0× | 9.9 | 122.1 |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 7.4 | 6.9 | 8.3 | — | 7.4 | 122.1 |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 12.9 | 12.0 | 14.6 | 1.7× | 12.7 | 122.1 |
| python script | 71 | 9 | 80 | +248% | 100% | 16.3 | 15.1 | 18.7 | 2.2× | 16.6 | 122.1 |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 168 | 178 | base | all files identical | 237 | 235 | 243 | — | 457 | 122.1 |
| python script | 66 | 0 | 66 | -63% | all files identical | 143 | 112 | 167 | 0.6× | 141 | 122.1 |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -89% | all files identical | 119 | 107 | 130 | 0.5× | 120 | 122.1 |
| rg -l | xargs sed -i | 20 | 0 | 20 | -89% | all files identical | 94.8 | 87.9 | 144 | 0.4× | 176 | 122.1 |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 20.8 | 18.7 | 23.1 | — | 28.2 | 122.7 |
| git diff --stat ¹ | 4 | 968 | 972 | +42% | 100% files named | 17.1 | 15.6 | 18.1 | 0.8× | 17.6 | 122.7 |
| git diff | 2 | 22,011 | 22,013 | +3118% | 100% files named | 19.4 | 18.2 | 22.3 | 0.9× | 21.5 | 122.7 |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 14.0 | 13.5 | 15.9 | — | 14.3 | 122.7 |
| raw output | 4 | 108,039 | 108,043 | +71452% | 100% | 9.9 | 8.4 | 10.8 | 0.7× | 9.4 | 122.7 |
| | tail -40 ¹ | 12 | 872 | 884 | +485% | 14% | 10.7 | 10.0 | 11.4 | 0.8× | 9.9 | 122.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -28% | 86% | 10.5 | 9.6 | 11.6 | 0.7× | 9.9 | 122.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 14.0 | 12.6 | 16.3 | — | 13.9 | 122.7 |
| raw output | 4 | 108,041 | 108,045 | +70982% | 100% | 9.5 | 8.7 | 10.4 | 0.7× | 9.3 | 122.7 |
| | tail -40 ¹ | 12 | 872 | 884 | +482% | 14% | 10.9 | 9.7 | 11.7 | 0.8× | 9.7 | 122.7 |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -28% | 86% | 10.6 | 9.6 | 11.2 | 0.8× | 9.7 | 122.7 |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 48333?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 67 | 73 | base | PID found | 6.7 | 6.4 | 7.2 | — | 6.6 | 122.7 |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -i | 17 | 52 | 69 | -5% | PID found | 5.5 | 5.2 | 6.0 | 0.8× | 5.4 | 122.7 |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 18 | 26 | base | freed 9/9 | 28.5 | 28.0 | 29.3 | — | 18.3 | 122.7 |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -31% | freed 9/9 | 30.6 | 7.5 | 37.8 | 1.1× | 7.4 | 122.7 |

#### Serve a fixture directory: start → first HTTP 200

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 31 | 40 | base | 200 OK | 10.9 | 10.7 | 11.0 | — | 1.7 | 123.7 |
| python -m http.server | 11 | 35 | 46 | +15% | 200 OK | 32.6 | 28.9 | 35.0 | 3.0× | 31.4 | 123.7 |
| node inline server | 227 | 13 | 240 | +500% | 200 OK | 26.6 | 24.5 | 28.3 | 2.4× | 28.3 | 123.7 |

#### Wait until a server answers

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 730 | 730 | 731 | — | 4.7 | 123.7 |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,022 | 1,021 | 1,023 | 1.4× | 17.0 | 123.7 |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 758 | 754 | 761 | 1.0× | 43.1 | 123.7 |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 841 | 838 | 844 | 1.2× | 40.2 | 123.7 |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 743 | 738 | 745 | 1.0× | 41.6 | 123.7 |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 135 | 177 | base | 4/4 PNGs | 457 | 449 | 459 | — | 1,470 | 219.4 |
| Python Playwright script ¹ | 139 | 4 | 143 | -19% | 4/4 PNGs | 1,183 | 1,172 | 1,216 | 2.6× | 3,702 | 220.4 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 449 | 436 | 459 | — | 1,290 | 218.4 |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 685 | 660 | 695 | 1.5× | 1,362 | 214.5 |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
