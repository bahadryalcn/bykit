# bykit vs the usual tools: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.3.0; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0 (rev af60c2de9d); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; sqlite3: 3.46.1 2024-08-13 09:16:08 c9c2ab54ba1f5f46360f1b4f35d849cd3f080e6fc2b6c60e91b16c63f69aalt1 (64-bit); grep: grep (GNU grep) 3.11; bykit's browser: chromium-bench Chromium 156.0.8078.114 built on Debian GNU/Linux 13 (trixie); Playwright's browser: chromium-bench Chromium 156.0.8078.114 built on Debian GNU/Linux 13 (trixie)
- not installed, so not measured: yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 1.9 | 1.5 |
| rg --version | 1.2 | 0.9 |
| git --version | 1.2 | 1.1 |
| python -c pass | 9.7 | 7.6 |
| node -e 0 | 23.2 | 17.4 |
| bash -c : | 1.7 | 1.3 |
| powershell -NoProfile -c 0 | skipped: Windows only | — |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 35.7 | 30.3 | 38.4 | — |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 33.1 | 28.5 | 36.2 | 0.9× |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 76.8 | 65.8 | 87.6 | 2.2× |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 193 | 179 | 213 | 5.4× |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

#### Change one nested value in a YAML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 12 | 7 | 19 | base | 100% (no damage) | 4.5 | 3.7 | 5.1 | — |
| python PyYAML script | 57 | 0 | 57 | +200% | values ok; damage: 7/7 comments lost, 14/26 other lines changed | 24.4 | 21.3 | 27.9 | 5.4× |
| python regex script | 89 | 0 | 89 | +368% | 100% (no damage) | 15.0 | 11.8 | 17.4 | 3.3× |

#### Change one nested value in a TOML file (`server.port`; another `port` follows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = the original file with only that value changed. The load-and-dump script is what agents usually write; the regex script keeps the text but only knows this file's layout.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set | 13 | 8 | 21 | base | 100% (no damage) | 4.3 | 3.5 | 5.0 | — |
| python tomllib + tomli_w script | 51 | 0 | 51 | +143% | values ok; damage: 7/7 comments lost, 13/22 other lines changed | 20.5 | 16.1 | 26.2 | 4.8× |
| python tomlkit script | 69 | 0 | 69 | +229% | 100% (no damage) | 32.1 | 26.4 | 36.3 | 7.4× |
| python regex script | 91 | 0 | 91 | +333% | 100% (no damage) | 15.9 | 12.9 | 19.6 | 3.7× |

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 5.6 | 4.6 | 6.5 | 1.0× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 5.4 | 4.5 | 6.8 | — |
| rg -n | 5 | 1,858 | 1,863 | +19% | 100% | 5.5 | 4.6 | 6.0 | 1.0× |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 14.7 | 13.4 | 16.6 | 2.7× |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 4.2 | 3.8 | 5.1 | 0.8× |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 1,858 | 1,874 | +19% | 100% | 4.0 | 3.4 | 5.0 | 0.7× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 976-line file (declarations: 37)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 769 | 778 | base | 100% | 5.1 | 4.6 | 6.0 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 5.1 | 4.4 | 5.9 | 1.0× |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 1.8 | 1.7 | 2.1 | 0.4× |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 2.3 | 2.0 | 2.6 | 0.5× |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 2.0 | 1.8 | 2.5 | 0.4× |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method15`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 5.6 | 4.7 | 6.3 | — |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 3.6 | 3.2 | 4.0 | 0.6× |
| python script | 60 | 527 | 587 | +25% | 100% | 14.0 | 11.3 | 17.0 | 2.5× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 1.8 | 1.6 | 2.9 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 1.9 | 1.7 | 2.5 | 1.0× |
| jq | 5 | 59 | 64 | -2% | 100% | 2.1 | 1.8 | 3.0 | 1.1× |
| python -c | 25 | 59 | 84 | +29% | 100% | 14.8 | 13.1 | 16.7 | 8.1× |
| node -e | 19 | 59 | 78 | +20% | 100% | 22.9 | 18.9 | 26.0 | 12.5× |

#### Keys missing in de.json (200 keys, 3 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 1.9 | 1.7 | 2.9 | — |
| python script | 60 | 14 | 74 | +185% | 100% | 16.7 | 13.6 | 19.0 | 8.6× |
| node -e | 40 | 14 | 54 | +108% | 100% | 23.9 | 20.2 | 26.6 | 12.3× |

#### Add one key to 8 locale files (200 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 7.6 | 6.4 | 9.3 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 17.0 | 13.8 | 19.1 | 2.2× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 22.8 | 18.9 | 24.5 | 3.0× |

#### SQLite: latest 8 sessions (400 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 2.2 | 1.7 | 2.8 | — |
| sqlite3 -readonly | 24 | 99 | 123 | -3% | 100% | 2.1 | 1.6 | 2.6 | 0.9× |
| python script | 55 | 124 | 179 | +41% | 100% | 13.9 | 11.2 | 17.3 | 6.3× |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 2.2 | 1.9 | 2.6 | — |
| sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | +100% | 100% | 3.7 | 3.4 | 4.7 | 1.7× |
| python script | 71 | 8 | 79 | +259% | 100% | 13.2 | 10.9 | 16.6 | 6.1× |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 53.4 | 36.1 | 67.7 | — |
| python script | 66 | 0 | 66 | -88% | all files identical | 24.4 | 18.7 | 27.0 | 0.5× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 11.5 | 8.8 | 13.0 | 0.2× |
| rg -l | xargs sed -i | 20 | 0 | 20 | -96% | all files identical | 13.3 | 10.8 | 16.2 | 0.2× |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 7.8 | 7.3 | 8.0 | — |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 3.2 | 2.6 | 4.6 | 0.4× |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 3.3 | 3.0 | 4.6 | 0.4× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 676 | 684 | base | 100% | 20.8 | 19.5 | 25.2 | — |
| raw output | 4 | 6,035 | 6,039 | +783% | 100% | 9.0 | 8.2 | 11.3 | 0.4× |
| | tail -40 ¹ | 12 | 792 | 804 | +18% | 14% | 10.9 | 9.3 | 14.0 | 0.5× |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -85% | 86% | 11.6 | 9.8 | 14.2 | 0.6× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 438 | 446 | base | 100% | 28.7 | 22.5 | 31.8 | — |
| raw output | 4 | 6,033 | 6,037 | +1254% | 100% | 12.3 | 8.5 | 14.5 | 0.4× |
| | tail -40 ¹ | 12 | 792 | 804 | +80% | 14% | 14.3 | 9.4 | 17.6 | 0.5× |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -78% | 86% | 13.4 | 10.8 | 16.3 | 0.5× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 2.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 18.5 | 14.5 | 20.9 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 17.6 | 14.2 | 20.9 | — |
| rg -n | 5 | 38,270 | 38,275 | +21% | 100% | 24.2 | 19.3 | 26.3 | 1.4× |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 226 | 202 | 242 | 12.8× |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 61.9 | 59.1 | 75.6 | 3.5× |
| grep -rn (excl. .git, node_modules) ¹ | 16 | 38,270 | 38,286 | +21% | 100% | 59.3 | 53.6 | 68.4 | 3.4× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits · grep -rn (excl. .git, node_modules): searches what bykit, rg and git grep search

#### Understand a 5,498-line file (declarations: 205)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline ¹ | 9 | 1,164 | 1,173 | -74% | 18% | 7.7 | 5.6 | 9.4 | 1.1× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 6.7 | 5.6 | 8.6 | — |
| cat | 5 | 72,294 | 72,299 | +1526% | 100% | 2.5 | 2.1 | 2.7 | 0.4× |
| grep -nE declarations | 23 | 3,940 | 3,963 | -11% | 100% | 3.0 | 2.7 | 3.3 | 0.4× |
| rg -n declarations | 22 | 3,940 | 3,962 | -11% | 100% | 2.4 | 2.1 | 3.1 | 0.4× |

¹ bykit read --outline: first page only when the outline overflows the budget

#### Read one method (`Engine.method85`, 31 lines) of that file

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 7.3 | 6.2 | 8.4 | — |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 4.1 | 3.6 | 4.8 | 0.6× |
| python script | 60 | 561 | 621 | +18% | 100% | 17.8 | 14.9 | 21.1 | 2.4× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 2.0 | 1.8 | 2.5 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 2.0 | 1.8 | 2.3 | 1.0× |
| jq | 5 | 59 | 64 | -2% | 100% | 2.3 | 1.9 | 3.0 | 1.1× |
| python -c | 25 | 59 | 84 | +29% | 100% | 16.5 | 12.8 | 19.1 | 8.1× |
| node -e | 19 | 59 | 78 | +20% | 100% | 25.6 | 19.3 | 33.3 | 12.5× |

#### Keys missing in de.json (3,000 keys, 31 missing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 4.1 | 3.6 | 5.0 | — |
| python script | 60 | 174 | 234 | +26% | 100% | 16.3 | 14.1 | 22.3 | 4.0× |
| node -e | 40 | 174 | 214 | +15% | 100% | 26.3 | 22.3 | 30.9 | 6.4× |

#### Add one key to 8 locale files (3,000 keys each)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 15.0 | 13.0 | 18.4 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 25.5 | 21.8 | 27.5 | 1.7× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 36.8 | 32.6 | 39.9 | 2.4× |

#### SQLite: latest 8 sessions (200,000 rows)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 2.1 | 1.7 | 3.3 | — |
| sqlite3 -readonly | 24 | 115 | 139 | -3% | 100% | 2.0 | 1.6 | 3.0 | 1.0× |
| python script | 55 | 140 | 195 | +36% | 100% | 13.0 | 11.2 | 15.7 | 6.1× |

#### SQLite: tables with row counts

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 9.6 | 8.1 | 11.7 | — |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +96% | 100% | 16.3 | 13.7 | 19.2 | 1.7× |
| python script | 71 | 9 | 80 | +248% | 100% | 21.1 | 18.0 | 23.8 | 2.2× |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 408 | 389 | 430 | — |
| python script | 66 | 0 | 66 | -96% | all files identical | 128 | 115 | 137 | 0.3× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 126 | 113 | 138 | 0.3× |
| rg -l | xargs sed -i | 20 | 0 | 20 | -99% | all files identical | 117 | 105 | 127 | 0.3× |
| rg -l --path-separator // | xargs sed -i | — | — | — | — | skipped: Windows only | — | — | — | — |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 18.0 | 12.6 | 28.4 | — |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 11.9 | 7.9 | 18.6 | 0.7× |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 13.5 | 10.5 | 23.3 | 0.7× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 741 | 749 | base | 100% | 29.4 | 23.4 | 32.4 | — |
| raw output | 4 | 108,039 | 108,043 | +14325% | 100% | 13.2 | 10.3 | 17.5 | 0.4× |
| | tail -40 ¹ | 12 | 872 | 884 | +18% | 14% | 14.9 | 12.6 | 17.3 | 0.5× |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 15.0 | 12.2 | 16.4 | 0.5× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 482 | 490 | base | 100% | 27.1 | 22.4 | 28.8 | — |
| raw output | 4 | 108,041 | 108,045 | +21950% | 100% | 12.0 | 10.0 | 13.3 | 0.4× |
| | tail -40 ¹ | 12 | 872 | 884 | +80% | 14% | 12.8 | 11.0 | 14.9 | 0.5× |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 12.3 | 11.3 | 15.1 | 0.5× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 60907?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 68 | 74 | base | PID found | 7.4 | 6.9 | 8.1 | — |
| PowerShell Get-NetTCPConnection | — | — | — | — | skipped: Windows only | — | — | — | — |
| netstat -ano | findstr | — | — | — | — | skipped: Windows only | — | — | — | — |
| lsof -i | 17 | 54 | 71 | -4% | PID found | 6.4 | 6.0 | 7.6 | 0.9× |

#### Free a port: kill the listener until the port accepts no connection

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

8 timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 85 | 93 | base | freed 9/9 | 126 | 124 | 127 | — |
| PowerShell Stop-Process | — | — | — | — | skipped: Windows only | — | — | — | — |
| lsof -t | xargs kill | 18 | 0 | 18 | -81% | freed 9/9 | 34.3 | 9.7 | 47.9 | 0.3× |

#### Serve a fixture directory: start → first HTTP 200

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 30 | 39 | base | 200 OK | 11.0 | 10.8 | 11.5 | — |
| python -m http.server | 11 | 35 | 46 | +18% | 200 OK | 39.3 | 34.5 | 42.4 | 3.6× |
| node inline server | 227 | 13 | 240 | +515% | 200 OK | 35.9 | 32.5 | 38.7 | 3.3× |

#### Wait until a server answers

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

10 runs after 1 warmup. Each run launches (untimed) a server that answers about 0.7 s later, so the times include that delay; differences come from startup and polling interval.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit wait URL | 16 | 24 | 40 | base | 200 OK | 806 | 805 | 807 | — |
| curl loop (0.5 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 1,029 | 1,023 | 1,034 | 1.3× |
| curl loop (0.1 s) ¹ | 31 | 0 | 31 | -22% | 200 OK | 771 | 765 | 780 | 1.0× |
| python polling script (0.2 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 852 | 847 | 857 | 1.1× |
| python polling script (0.1 s) ¹ | 56 | 0 | 56 | +40% | 200 OK | 754 | 747 | 758 | 0.9× |

¹ curl loop (0.5 s): no time limit: it never ends if the server does not start · curl loop (0.1 s): no time limit: it never ends if the server does not start · python polling script (0.2 s): no time limit either · python polling script (0.1 s): no time limit either

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both arms drive the same browser. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 134 | 176 | base | 4/4 PNGs | 496 | 475 | 604 | — |
| Python Playwright script ¹ | 139 | 4 | 143 | -19% | 4/4 PNGs | 1,390 | 1,373 | 1,398 | 2.8× |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 371 | 346 | 393 | — |
| Python Playwright script ¹ | 143 | 43 | 186 | +107% | 100% | 766 | 729 | 826 | 2.1× |

¹ Python Playwright script: same browser binary as bykit, nothing downloaded; written tokens count a bare launch()
