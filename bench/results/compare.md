# bykit vs the usual tools: speed and tokens

- binary: bykit 0.2.2 (commit `921e8c3`), Windows 11, AMD64, 32 logical CPUs, Python 3.12.10
- competitors: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git version 2.56.1.windows.1; node v24.22.1; sqlite3 3.44.4; GNU grep/sed from Git for Windows
- not installed, so not measured: jq, yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; cold = very first run
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `× bykit time` > 1 means the other tool is slower; < 1 means it is faster

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 15.9 | 12.4 |
| rg --version | 14.7 | 11.2 |
| git --version | 32.3 | 27.9 |
| python -c pass | 42.0 | 36.8 |
| node -e 0 | 47.8 | 42.3 |
| bash -c : | 28.5 | 24.7 |
| powershell -NoProfile -c 0 | 224 | 200 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | — | 8/8 | 163 | 144 | 237 | — |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 160 | 148 | 208 | 1.0× |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 334 | 311 | 368 | 2.0× |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 428 | 384 | 592 | 2.6× |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | — | 76% | 27.7 | 24.0 | 112 | — |
| bykit find --all | 8 | 1,562 | 1,570 | +26% | 100% | 27.0 | 24.1 | 28.6 | 1.0× |
| rg -n | 5 | 2,026 | 2,031 | +64% | 100% | 24.0 | 20.9 | 25.0 | 0.9× |
| git grep -n | 6 | 1,778 | 1,784 | +44% | 100% | 36.9 | 34.0 | 37.4 | 1.3× |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +856% | 100% | 45.8 | 42.9 | 49.5 | 1.7× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | — | 100% | 20.5 | 18.3 | 20.8 | — |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 22.8 | 18.6 | 23.7 | 1.1× |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 22.6 | 18.2 | 21.4 | 1.1× |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 17.5 | 13.1 | 16.2 | 0.9× |

#### Read one method (`Engine.method15`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | — | 100% | 20.6 | 17.2 | 24.7 | — |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 41.4 | 37.8 | 44.5 | 2.0× |
| python script | 60 | 528 | 588 | +25% | 100% | 52.2 | 46.2 | 48.7 | 2.5× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | — | 100% | 14.6 | 12.4 | 16.1 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 21.4 | 18.5 | 26.8 | 1.5× |
| python -c | 25 | 60 | 85 | +31% | 100% | 63.3 | 52.9 | 64.7 | 4.3× |
| node -e | 19 | 59 | 78 | +20% | 100% | 52.9 | 48.3 | 52.0 | 3.6× |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | — | 100% | 17.6 | 14.0 | 16.0 | — |
| python script | 60 | 15 | 75 | +188% | 100% | 64.8 | 53.2 | 56.8 | 3.7× |
| node -e | 40 | 14 | 54 | +108% | 100% | 61.5 | 49.4 | 56.6 | 3.5× |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | — | 8/8 files | 74.9 | 66.5 | 82.8 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 99.2 | 92.8 | 126 | 1.3× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 89.3 | 77.8 | 93.7 | 1.2× |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | — | 100% | 17.5 | 13.5 | 16.5 | — |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 22.1 | 18.3 | 23.6 | 1.3× |
| python script | 55 | 125 | 180 | +42% | 100% | 58.0 | 49.2 | 54.7 | 3.3× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | — | 100% | 16.5 | 14.1 | 21.2 | — |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 44.2 | 36.7 | 50.4 | 2.7× |
| python script | 71 | 9 | 80 | +264% | 100% | 62.3 | 50.8 | 62.1 | 3.8× |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | — | all files identical | 178 | 149 | 161 | — |
| python script | 66 | 0 | 66 | -88% | all files identical | 131 | 89.9 | 126 | 0.7× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 288 | 230 | 316 | 1.6× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -93% | MISMATCH (no-op) | 129 | 96.0 | 110 | 0.7× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (8 modified files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | — | 100% files named | 202 | 171 | 257 | — |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 49.0 | 40.4 | 52.1 | 0.2× |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 48.5 | 41.4 | 63.4 | 0.2× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 657 | 665 | — | 71% | 86.9 | 76.3 | 90.7 | — |
| raw output | 4 | 6,036 | 6,040 | +808% | 100% | 40.0 | 36.0 | 42.1 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +21% | 14% | 110 | 81.3 | 92.0 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -85% | 86% | 103 | 83.4 | 108 | 1.2× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 396 | 404 | — | 43% | 78.6 | 72.6 | 81.6 | — |
| raw output | 4 | 6,034 | 6,038 | +1395% | 100% | 39.5 | 35.3 | 36.7 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +99% | 14% | 101 | 79.8 | 87.8 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -76% | 86% | 109 | 78.5 | 108 | 1.4× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 11.2s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | — | 4% | 143 | 117 | 2,079 | — |
| bykit find --all | 8 | 31,549 | 31,557 | +2405% | 100% | 139 | 119 | 1,573 | 1.0× |
| rg -n | 5 | 41,732 | 41,737 | +3212% | 100% | 102 | 92.0 | 105 | 0.7× |
| git grep -n | 6 | 36,670 | 36,676 | +2811% | 100% | 104 | 93.2 | 100 | 0.7× |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +18811% | 100% | 654 | 606 | 627 | 4.6× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | — | 18% | 23.0 | 19.3 | 22.6 | — |
| cat | 5 | 72,294 | 72,299 | +6064% | 100% | 25.0 | 19.9 | 20.7 | 1.1× |
| grep -nE declarations | 23 | 3,940 | 3,963 | +238% | 100% | 24.2 | 21.6 | 21.2 | 1.1× |
| rg -n declarations | 22 | 3,940 | 3,962 | +238% | 100% | 17.0 | 14.8 | 15.0 | 0.7× |

#### Read one method (`Engine.method85`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | — | 100% | 23.6 | 20.3 | 25.2 | — |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 50.0 | 42.6 | 79.8 | 2.1× |
| python script | 60 | 562 | 622 | +18% | 100% | 58.1 | 50.1 | 54.3 | 2.5× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | — | 100% | 15.7 | 13.9 | 16.4 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 22.0 | 18.7 | 25.3 | 1.4× |
| python -c | 25 | 60 | 85 | +31% | 100% | 60.9 | 56.2 | 71.4 | 3.9× |
| node -e | 19 | 59 | 78 | +20% | 100% | 52.4 | 48.8 | 61.6 | 3.3× |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | — | 100% | 18.8 | 16.2 | 18.9 | — |
| python script | 60 | 175 | 235 | +26% | 100% | 63.4 | 55.1 | 58.3 | 3.4× |
| node -e | 40 | 174 | 214 | +15% | 100% | 56.5 | 51.6 | 54.7 | 3.0× |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | — | 8/8 files | 99.8 | 87.9 | 103 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 132 | 112 | 222 | 1.3× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 120 | 104 | 156 | 1.2× |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | — | 100% | 16.0 | 14.0 | 16.7 | — |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 21.1 | 17.7 | 24.5 | 1.3× |
| python script | 55 | 141 | 196 | +37% | 100% | 63.3 | 48.6 | 60.4 | 4.0× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | — | 100% | 31.8 | 29.3 | 35.6 | — |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 62.9 | 56.9 | 65.6 | 2.0× |
| python script | 71 | 10 | 81 | +252% | 100% | 70.8 | 65.6 | 74.3 | 2.2× |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | — | all files identical | 3,505 | 2,924 | 3,068 | — |
| python script | 66 | 0 | 66 | -96% | all files identical | 3,460 | 886 | 4,594 | 1.0× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 8,314 | 6,014 | 8,854 | 2.4× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -97% | MISMATCH (no-op) | 136 | 108 | 148 | 0.0× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (60 modified files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | — | 100% files named | 232 | 217 | 387 | — |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 69.6 | 62.8 | 63.2 | 0.3× |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 77.1 | 69.2 | 81.6 | 0.3× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 718 | 726 | — | 71% | 101 | 89.1 | 99.6 | — |
| raw output | 4 | 108,040 | 108,044 | +14782% | 100% | 46.7 | 41.6 | 48.7 | 0.5× |
| | tail -40 ¹ | 12 | 873 | 885 | +22% | 14% | 135 | 108 | 136 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -85% | 86% | 173 | 153 | 157 | 1.7× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 431 | 439 | — | 43% | 95.0 | 82.3 | 99.1 | — |
| raw output | 4 | 108,042 | 108,046 | +24512% | 100% | 44.8 | 38.9 | 47.2 | 0.5× |
| | tail -40 ¹ | 12 | 873 | 885 | +102% | 14% | 125 | 107 | 126 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -75% | 86% | 172 | 139 | 204 | 1.8× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 60565?

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 848 | 686 | 846 | — |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 896 | 830 | 1,209 | 1.1× |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 52.3 | 45.6 | 91.8 | 0.1× |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

8 runs each, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 29 | 37 | — | freed 8/8 | 1,480 | 1,285 | 1,373 | — |
| PowerShell Stop-Process | 41 | 0 | 41 | +11% | freed 8/8 | 1,021 | 961 | 992 | 0.7× |

#### Serve a fixture directory: start → first HTTP 200

10 runs each. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 39 | 48 | — | 200 OK | 38.9 | 30.0 | 73.5 | — |
| python -m http.server | 11 | 35 | 46 | -4% | 200 OK | 178 | 164 | 177 | 4.6× |
| node inline server | 227 | 13 | 240 | +400% | 200 OK | 86.4 | 69.8 | 87.3 | 2.2× |

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup, both arms drive the same browser.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 217 | 259 | — | 4/4 PNGs | 1,201 | 1,114 | 1,242 | — |
| Python Playwright script ¹ | 143 | 5 | 148 | -43% | 4/4 PNGs | 2,146 | 1,780 | 1,867 | 1.8× |

¹ Python Playwright script: same installed Edge (channel=msedge), nothing downloaded

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 980 | 964 | 870 | — |
| Python Playwright script | 147 | 44 | 191 | +112% | 100% | 1,357 | 1,251 | 1,371 | 1.4× |

## Follow-up checks (by hand, after the run above)

- **ripgrep version matters.** A first run used VS Code's bundled ripgrep 13.0.0: 133 ms on the small tree,
  about 4× bykit. Cursor's bundled ripgrep 15.1.0 takes 32 ms on the same tree, and this report uses it.
  The script now picks the newest bundled rg it finds (or `$BENCH_RG`).
- **Large rename is noisy on Windows** (antivirus scans of restored files). Over 8 runs the python script
  ranged from 0.89 s to 4.6 s, and bykit from 2.9 s to 3.5 s. In a separate check with an 8 s settle
  (4 runs), python took 0.75 s median and `bykit replace --apply` 4.9 s; even the dry run took 3.2 s.
  `bykit find` over the same tree takes 0.12 s, so `replace` itself is slow at this size. In
  `src/search.rs` it canonicalizes every walked path, reads each file twice (`fs::read`, then
  `Document::load`), and runs on one thread. These are likely causes, not yet profiled.
- **`bykit port` time is `tasklist`.** `netstat -ano` takes 56 ms, the full `tasklist /FO CSV /NH`
  936 ms, and `tasklist /FI "PID eq N"` 355 ms.
- **`read --outline` on the 5,498-line file is paged**: page 1 of 4 holds 18 % of the declarations.
  `--all` holds all 205 for 4,435 tokens, against 3,940 for `grep -nE` and 72,294 for `cat`.
- **`run` folds similar lines.** The three `FAIL …` headers show once as `(×3 similar)`, so two of the
  three failing test names appear only in the log. All three distinct error messages are shown.
- **The cold column is harness order, not a tool property.** Round 0 runs bykit first, so it pays the
  cold filesystem cache for everyone (for example 2,079 ms for large `find`).
- **The "vs bykit" column compares unequal coverage** where bykit's first page is partial (`find` page 1,
  `--outline`, `run`). Compare `find --all` with `rg` / `git grep` instead.
