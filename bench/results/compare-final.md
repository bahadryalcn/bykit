# bykit vs the usual tools: speed and tokens

- binary: bykit 0.2.3 (commit `314236b + uncommitted changes`), Windows 11, AMD64, 32 logical CPUs, Python 3.12.10
- competitors: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git version 2.56.1.windows.1; node v24.22.1; sqlite3 3.44.4; GNU grep/sed from Git for Windows
- not installed, so not measured: jq, yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; p90 = 90th percentile of the timed runs
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 27.7 | 17.2 |
| rg --version | 22.8 | 13.3 |
| git --version | 43.4 | 34.6 |
| python -c pass | 58.4 | 45.4 |
| node -e 0 | 60.1 | 54.4 |
| bash -c : | 40.5 | 31.3 |
| powershell -NoProfile -c 0 | 289 | 273 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | base | 8/8 | 299 | 247 | 334 | — |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 296 | 234 | 339 | 1.0× |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 565 | 456 | 670 | 1.9× |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 641 | 559 | 750 | 2.1× |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 1.2s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 44.4 | 35.2 | 62.0 | 0.9× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 48.0 | 38.0 | 57.5 | — |
| rg -n | 5 | 2,026 | 2,031 | +29% | 100% | 42.8 | 28.7 | 88.5 | 0.9× |
| git grep -n | 6 | 1,778 | 1,784 | +14% | 100% | 57.8 | 45.0 | 102 | 1.2× |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +656% | 100% | 73.8 | 65.3 | 99.1 | 1.5× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 31.8 | 25.2 | 37.3 | — |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 37.8 | 26.9 | 49.7 | 1.2× |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 34.3 | 27.0 | 49.8 | 1.1× |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 29.5 | 18.6 | 35.3 | 0.9× |

#### Read one method (`Engine.method15`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | base | 100% | 33.9 | 27.9 | 39.3 | — |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 72.2 | 65.4 | 96.5 | 2.1× |
| python script | 60 | 528 | 588 | +25% | 100% | 86.1 | 69.7 | 111 | 2.5× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 26.9 | 18.1 | 40.0 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 38.0 | 29.2 | 79.2 | 1.4× |
| python -c | 25 | 60 | 85 | +31% | 100% | 85.6 | 73.6 | 94.4 | 3.2× |
| node -e | 19 | 59 | 78 | +20% | 100% | 75.8 | 64.5 | 99.3 | 2.8× |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | base | 100% | 28.7 | 18.6 | 36.2 | — |
| python script | 60 | 15 | 75 | +188% | 100% | 85.6 | 75.6 | 94.5 | 3.0× |
| node -e | 40 | 14 | 54 | +108% | 100% | 77.4 | 67.9 | 104 | 2.7× |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 95.5 | 78.7 | 120 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 147 | 134 | 181 | 1.5× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 123 | 99.8 | 162 | 1.3× |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | base | 100% | 30.1 | 21.4 | 48.7 | — |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 28.7 | 20.0 | 64.8 | 1.0× |
| python script | 55 | 125 | 180 | +42% | 100% | 79.5 | 70.9 | 106 | 2.6× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | base | 100% | 32.8 | 24.0 | 70.7 | — |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 63.3 | 51.6 | 99.4 | 1.9× |
| python script | 71 | 9 | 80 | +264% | 100% | 85.8 | 71.0 | 99.2 | 2.6× |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | base | all files identical | 89.5 | 72.3 | 106 | — |
| python script | 66 | 0 | 66 | -88% | all files identical | 167 | 125 | 187 | 1.9× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 397 | 334 | 455 | 4.4× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -93% | MISMATCH (no-op) | 193 | 137 | 247 | 2.2× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (8 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 149 | 131 | 213 | — |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 68.7 | 52.8 | 78.9 | 0.5× |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 67.3 | 54.0 | 93.7 | 0.5× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | base | 100% | 132 | 105 | 166 | — |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 60.8 | 50.9 | 68.4 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +16% | 14% | 171 | 122 | 212 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -86% | 86% | 150 | 123 | 226 | 1.1× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 451 | 459 | base | 100% | 116 | 105 | 144 | — |
| raw output | 4 | 6,034 | 6,038 | +1215% | 100% | 52.8 | 47.6 | 76.5 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +75% | 14% | 153 | 111 | 180 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -79% | 86% | 126 | 104 | 152 | 1.1× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 13.5s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 152 | 132 | 185 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 150 | 138 | 176 | — |
| rg -n | 5 | 41,732 | 41,737 | +32% | 100% | 114 | 104 | 137 | 0.8× |
| git grep -n | 6 | 36,670 | 36,676 | +16% | 100% | 113 | 102 | 156 | 0.7× |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +655% | 100% | 672 | 604 | 763 | 4.5× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | base | 18% | 34.3 | 25.4 | 46.4 | — |
| cat | 5 | 72,294 | 72,299 | +6064% | 100% | 36.1 | 27.4 | 48.4 | 1.1× |
| grep -nE declarations | 23 | 3,940 | 3,963 | +238% | 100% | 35.9 | 28.1 | 40.8 | 1.0× |
| rg -n declarations | 22 | 3,940 | 3,962 | +238% | 100% | 27.6 | 20.5 | 37.0 | 0.8× |

Note (added after the run): the base here is the first outline page, which covers only 18% of the
declarations, so the token ratios above are not like for like. This run had no
`bykit read --outline --all` arm; `compare.py` has one now, and the next run will use it as base.

#### Read one method (`Engine.method85`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | base | 100% | 35.0 | 27.9 | 63.8 | — |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 76.9 | 59.7 | 111 | 2.2× |
| python script | 60 | 562 | 622 | +18% | 100% | 75.4 | 60.2 | 84.4 | 2.2× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | base | 100% | 26.7 | 20.2 | 61.7 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 33.6 | 27.8 | 60.4 | 1.3× |
| python -c | 25 | 60 | 85 | +31% | 100% | 85.2 | 69.9 | 114 | 3.2× |
| node -e | 19 | 59 | 78 | +20% | 100% | 67.5 | 62.0 | 95.3 | 2.5× |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | base | 100% | 29.9 | 24.6 | 35.8 | — |
| python script | 60 | 175 | 235 | +26% | 100% | 81.7 | 75.5 | 94.6 | 2.7× |
| node -e | 40 | 174 | 214 | +15% | 100% | 74.7 | 67.1 | 80.5 | 2.5× |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | base | 8/8 files | 99.7 | 87.2 | 115 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 142 | 131 | 180 | 1.4× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 131 | 118 | 147 | 1.3× |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | base | 100% | 25.5 | 20.4 | 41.1 | — |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 26.4 | 22.1 | 29.6 | 1.0× |
| python script | 55 | 141 | 196 | +37% | 100% | 73.6 | 65.4 | 79.2 | 2.9× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | base | 100% | 44.8 | 36.2 | 67.0 | — |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 95.0 | 72.3 | 120 | 2.1× |
| python script | 71 | 10 | 81 | +252% | 100% | 95.8 | 80.1 | 112 | 2.1× |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | base | all files identical | 910 | 838 | 991 | — |
| python script | 66 | 0 | 66 | -96% | all files identical | 3,002 | 837 | 3,142 | 3.3× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 7,277 | 6,112 | 7,742 | 8.0× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -97% | MISMATCH (no-op) | 146 | 138 | 181 | 0.2× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (60 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 165 | 129 | 185 | — |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 84.3 | 71.2 | 102 | 0.5× |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 91.9 | 76.9 | 101 | 0.6× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 750 | 758 | base | 100% | 132 | 122 | 161 | — |
| raw output | 4 | 108,040 | 108,044 | +14154% | 100% | 60.6 | 53.7 | 64.0 | 0.5× |
| | tail -40 ¹ | 12 | 873 | 885 | +17% | 14% | 163 | 134 | 204 | 1.2× |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 206 | 186 | 223 | 1.6× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 495 | 503 | base | 100% | 127 | 111 | 135 | — |
| raw output | 4 | 108,042 | 108,046 | +21380% | 100% | 56.8 | 52.0 | 64.8 | 0.4× |
| | tail -40 ¹ | 12 | 873 | 885 | +76% | 14% | 170 | 131 | 194 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 201 | 169 | 224 | 1.6× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 54391?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | base | PID found | 135 | 118 | 153 | — |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 1,180 | 1,114 | 1,223 | 8.7× |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 80.3 | 72.7 | 95.7 | 0.6× |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

8 runs each, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 29 | 37 | base | freed 8/8 | 361 | 330 | 412 | — |
| PowerShell Stop-Process | 41 | 0 | 41 | +11% | freed 8/8 | 1,283 | 1,255 | 1,305 | 3.6× |

#### Serve a fixture directory: start → first HTTP 200

10 runs each. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 40 | 49 | base | 200 OK | 52.2 | 43.3 | 107 | — |
| python -m http.server | 11 | 35 | 46 | -6% | 200 OK | 200 | 180 | 210 | 3.8× |
| node inline server | 227 | 13 | 240 | +390% | 200 OK | 131 | 87.4 | 164 | 2.5× |

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup, both arms drive the same browser.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 221 | 263 | base | 4/4 PNGs | 1,722 | 1,674 | 1,723 | — |
| Python Playwright script ¹ | 143 | 5 | 148 | -44% | 4/4 PNGs | 1,938 | 1,919 | 1,980 | 1.1× |

¹ Python Playwright script: same installed Edge (channel=msedge), nothing downloaded

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | base | 100% | 1,458 | 1,311 | 1,469 | — |
| Python Playwright script | 147 | 44 | 191 | +112% | 100% | 1,299 | 1,093 | 1,336 | 0.9× |
