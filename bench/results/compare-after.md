# bykit vs the usual tools: speed and tokens

- binary: bykit 0.2.2 (commit `921e8c3` + uncommitted changes), Windows 11, AMD64, 32 logical CPUs, Python 3.12.10
- competitors: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git version 2.56.1.windows.1; node v24.22.1; sqlite3 3.44.4; GNU grep/sed from Git for Windows
- not installed, so not measured: jq, yq, fd, sd, ast-grep, hyperfine
- tokens: tiktoken o200k_base (an approximation for Claude's tokenizer); time: median/min of 20 runs after 3 warmups, arms interleaved; cold = very first run
- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back
- `× bykit time` > 1 means the other tool is slower; < 1 means it is faster

#### Floor: process startup alone

| process | median ms | min ms |
|---|---:|---:|
| bykit --version | 16.6 | 12.9 |
| rg --version | 15.3 | 10.9 |
| git --version | 33.8 | 28.0 |
| python -c pass | 40.8 | 36.3 |
| node -e 0 | 49.4 | 42.1 |
| bash -c : | 30.0 | 23.7 |
| powershell -NoProfile -c 0 | 215 | 202 |

## Edit


#### Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)

Time is the sum of the 8 processes; resetting the files between runs is not timed.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit edit (raw patch) | 575 | 97 | 672 | — | 8/8 | 180 | 159 | 247 | — |
| bykit edit (JSON plan) | 848 | 97 | 945 | +41% | 8/8 | 174 | 151 | 230 | 1.0× |
| python heredoc | 1,007 | 1 | 1,008 | +50% | 7/8 (1 EOL damage) | 374 | 321 | 429 | 2.1× |
| node script ¹ | 1,330 | 238 | 1,568 | +133% | 7/8 | 454 | 409 | 560 | 2.5× |
| native Edit tool (sim) ¹ | 839 | 132 | 971 | +44% | 7/8 | — | — | — | — |

¹ node script: throws on the CRLF task: its LF old text is not found, so nothing is written · native Edit tool (sim): runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it

## Scale: small

200 source files, a 30-method class file, 8 locales × 200 keys, 400 + 1,200 SQLite rows (generated in 0.7s).

#### Search a repo: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | — | 76% | 28.0 | 24.8 | 235 | — |
| bykit find --all | 8 | 1,562 | 1,570 | +26% | 100% | 28.0 | 25.5 | 60.7 | 1.0× |
| rg -n | 5 | 2,026 | 2,031 | +64% | 100% | 26.9 | 22.3 | 58.5 | 1.0× |
| git grep -n | 6 | 1,778 | 1,784 | +44% | 100% | 38.7 | 36.6 | 38.7 | 1.4× |
| grep -rn (excl. .git) ¹ | 11 | 11,858 | 11,869 | +856% | 100% | 48.1 | 45.1 | 86.1 | 1.7× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 976-line file (declarations: 37)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | — | 100% | 22.8 | 19.0 | 24.2 | — |
| cat | 5 | 12,154 | 12,159 | +1463% | 100% | 25.1 | 21.5 | 38.2 | 1.1× |
| grep -nE declarations | 23 | 672 | 695 | -11% | 100% | 24.2 | 21.4 | 21.8 | 1.1× |
| rg -n declarations | 22 | 672 | 694 | -11% | 100% | 17.6 | 13.9 | 20.0 | 0.8× |

#### Read one method (`Engine.method15`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 458 | 470 | — | 100% | 21.1 | 18.9 | 23.8 | — |
| grep -n + sed -n (2 calls) ¹ | 24 | 546 | 570 | +21% | 100% | 44.7 | 39.7 | 44.7 | 2.1× |
| python script | 60 | 528 | 588 | +25% | 100% | 53.1 | 47.3 | 48.6 | 2.5× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | — | 100% | 17.0 | 14.1 | 18.0 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 24.3 | 20.7 | 24.2 | 1.4× |
| python -c | 25 | 60 | 85 | +31% | 100% | 61.9 | 51.5 | 58.3 | 3.6× |
| node -e | 19 | 59 | 78 | +20% | 100% | 56.1 | 50.9 | 60.1 | 3.3× |

#### Keys missing in de.json (200 keys, 3 missing)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 14 | 26 | — | 100% | 16.1 | 12.9 | 15.6 | — |
| python script | 60 | 15 | 75 | +188% | 100% | 57.1 | 51.2 | 66.6 | 3.6× |
| node -e | 40 | 14 | 54 | +108% | 100% | 54.8 | 49.7 | 61.9 | 3.4× |

#### Add one key to 8 locale files (200 keys each)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | — | 8/8 files | 61.9 | 56.1 | 69.5 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 97.2 | 89.4 | 100 | 1.6× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 87.4 | 78.1 | 129 | 1.4× |

#### SQLite: latest 8 sessions (400 rows)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 104 | 127 | — | 100% | 15.4 | 12.9 | 14.2 | — |
| sqlite3 -readonly | 24 | 100 | 124 | -2% | 100% | 19.0 | 16.7 | 20.0 | 1.2× |
| python script | 55 | 125 | 180 | +42% | 100% | 50.6 | 46.7 | 100 | 3.3× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 17 | 22 | — | 100% | 15.6 | 12.8 | 15.3 | — |
| sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | +105% | 100% | 38.7 | 34.3 | 39.2 | 2.5× |
| python script | 71 | 9 | 80 | +264% | 100% | 51.0 | 46.8 | 52.8 | 3.3× |

#### Rename `useTranslation` → `useT` across 200 files (40 change)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 518 | 528 | — | all files identical | 51.4 | 47.0 | 86.4 | — |
| python script | 66 | 0 | 66 | -88% | all files identical | 120 | 87.8 | 141 | 2.3× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -96% | all files identical | 263 | 221 | 277 | 5.1× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -93% | MISMATCH (no-op) | 120 | 101 | 108 | 2.3× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (8 modified files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | — | 100% files named | 95.8 | 80.0 | 117 | — |
| git diff --stat ¹ | 4 | 140 | 144 | +0% | 100% files named | 46.3 | 40.4 | 47.6 | 0.5× |
| git diff | 2 | 2,759 | 2,761 | +1817% | 100% files named | 46.0 | 41.3 | 49.1 | 0.5× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (300 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | — | 100% | 83.6 | 79.1 | 95.9 | — |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 40.0 | 37.5 | 46.0 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +16% | 14% | 102 | 85.9 | 113 | 1.2× |
| | grep -E 'FAIL|Error' ¹ | 17 | 83 | 100 | -86% | 86% | 96.4 | 89.6 | 110 | 1.2× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (300 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 451 | 459 | — | 100% | 84.9 | 76.8 | 87.6 | — |
| raw output | 4 | 6,034 | 6,038 | +1215% | 100% | 39.9 | 36.4 | 39.1 | 0.5× |
| | tail -40 ¹ | 12 | 793 | 805 | +75% | 14% | 95.8 | 85.0 | 93.0 | 1.1× |
| | grep -E 'FAIL|Error' ¹ | 17 | 80 | 97 | -79% | 86% | 108 | 93.5 | 92.5 | 1.3× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Scale: large

4,000 source files, a 170-method class file, 8 locales × 3,000 keys, 200,000 + 600,000 SQLite rows (generated in 10.1s).

#### Search a repo: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | — | 4% | 126 | 110 | 2,041 | — |
| bykit find --all | 8 | 31,549 | 31,557 | +2405% | 100% | 123 | 112 | 1,447 | 1.0× |
| rg -n | 5 | 41,732 | 41,737 | +3212% | 100% | 94.8 | 85.6 | 101 | 0.8× |
| git grep -n | 6 | 36,670 | 36,676 | +2811% | 100% | 95.3 | 89.7 | 101 | 0.8× |
| grep -rn (excl. .git) ¹ | 11 | 238,270 | 238,281 | +18811% | 100% | 577 | 535 | 662 | 4.6× |

¹ grep -rn (excl. .git): grep does not read .gitignore, so it also prints the node_modules hits

#### Understand a 5,498-line file (declarations: 205)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | — | 18% | 22.9 | 19.6 | 27.2 | — |
| cat | 5 | 72,294 | 72,299 | +6064% | 100% | 24.4 | 21.9 | 26.4 | 1.1× |
| grep -nE declarations | 23 | 3,940 | 3,963 | +238% | 100% | 24.7 | 22.7 | 23.6 | 1.1× |
| rg -n declarations | 22 | 3,940 | 3,962 | +238% | 100% | 18.8 | 14.5 | 17.1 | 0.8× |

#### Read one method (`Engine.method85`, 31 lines) of that file

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --symbol | 12 | 514 | 526 | — | 100% | 22.3 | 20.3 | 23.6 | — |
| grep -n + sed -n (2 calls) ¹ | 26 | 581 | 607 | +15% | 100% | 48.0 | 43.4 | 50.5 | 2.2× |
| python script | 60 | 562 | 622 | +18% | 100% | 53.9 | 49.9 | 56.3 | 2.4× |

¹ grep -n + sed -n (2 calls): the agent guesses a 40-line window after seeing the grep line

#### Read `scripts` from package.json

jq is not installed on this machine, so it is not measured.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json | 6 | 59 | 65 | — | 100% | 15.9 | 14.5 | 14.4 | — |
| cat | 3 | 1,333 | 1,336 | +1955% | 100% | 23.0 | 20.1 | 21.0 | 1.4× |
| python -c | 25 | 60 | 85 | +31% | 100% | 57.9 | 52.6 | 52.2 | 3.6× |
| node -e | 19 | 59 | 78 | +20% | 100% | 55.2 | 50.2 | 49.3 | 3.5× |

#### Keys missing in de.json (3,000 keys, 31 missing)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --missing-in | 12 | 174 | 186 | — | 100% | 20.3 | 18.1 | 50.6 | — |
| python script | 60 | 175 | 235 | +26% | 100% | 59.8 | 54.8 | 58.1 | 2.9× |
| node -e | 40 | 174 | 214 | +15% | 100% | 58.4 | 50.5 | 56.9 | 2.9× |

#### Add one key to 8 locale files (3,000 keys each)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json --set-each | 121 | 8 | 129 | — | 8/8 files | 81.8 | 72.1 | 71.1 | — |
| python script | 158 | 0 | 158 | +22% | 8/8 files | 117 | 109 | 102 | 1.4× |
| node -e | 149 | 0 | 149 | +16% | 8/8 files | 114 | 102 | 106 | 1.4× |

#### SQLite: latest 8 sessions (200,000 rows)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql | 23 | 120 | 143 | — | 100% | 17.4 | 14.6 | 21.9 | — |
| sqlite3 -readonly | 24 | 116 | 140 | -2% | 100% | 21.9 | 19.8 | 25.9 | 1.3× |
| python script | 55 | 141 | 196 | +37% | 100% | 59.7 | 49.6 | 58.2 | 3.4× |

#### SQLite: tables with row counts

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit sql (no query) | 5 | 18 | 23 | — | 100% | 39.3 | 32.4 | 37.6 | — |
| sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | +100% | 100% | 72.3 | 62.1 | 135 | 1.8× |
| python script | 71 | 10 | 81 | +252% | 100% | 79.3 | 69.1 | 100 | 2.0× |

#### Rename `useTranslation` → `useT` across 4,000 files (800 change)

Only changed files are restored between runs, then 5 s settle (untimed) so the antivirus scan of the restore is not timed.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit replace --apply | 10 | 1,458 | 1,468 | — | all files identical | 769 | 631 | 900 | — |
| python script | 66 | 0 | 66 | -96% | all files identical | 3,483 | 777 | 4,602 | 4.5× |
| grep -rl | xargs sed -i ¹ | 20 | 0 | 20 | -99% | all files identical | 8,995 | 6,688 | 8,708 | 11.7× |
| rg -l | xargs sed -i ¹ | 20 | 19 | 39 | -97% | MISMATCH (no-op) | 141 | 123 | 146 | 0.2× |

¹ grep -rl | xargs sed -i: a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count · rg -l | xargs sed -i: on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist

#### What changed? (60 modified files)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | — | 100% files named | 132 | 111 | 427 | — |
| git diff --stat ¹ | 4 | 968 | 972 | -9% | 100% files named | 75.4 | 64.0 | 65.7 | 0.6× |
| git diff | 2 | 22,011 | 22,013 | +1961% | 100% files named | 83.9 | 76.1 | 79.2 | 0.6× |

¹ git diff --stat: --stat shortens long paths with '…/', so a path may be partly hidden

#### Run a failing test suite (5,000 output lines, 3 different failures)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 751 | 759 | — | 100% | 105 | 93.3 | 118 | — |
| raw output | 4 | 108,040 | 108,044 | +14135% | 100% | 49.9 | 43.7 | 53.0 | 0.5× |
| | tail -40 ¹ | 12 | 873 | 885 | +17% | 14% | 148 | 116 | 171 | 1.4× |
| | grep -E 'FAIL|Error' ¹ | 17 | 91 | 108 | -86% | 86% | 187 | 138 | 185 | 1.8× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

#### Run a failing test suite (5,000 output lines, 3 failures with the same message)

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 496 | 504 | — | 100% | 109 | 89.1 | 104 | — |
| raw output | 4 | 108,042 | 108,046 | +21338% | 100% | 50.9 | 41.9 | 52.1 | 0.5× |
| | tail -40 ¹ | 12 | 873 | 885 | +76% | 14% | 143 | 121 | 164 | 1.3× |
| | grep -E 'FAIL|Error' ¹ | 17 | 92 | 109 | -78% | 86% | 174 | 165 | 155 | 1.6× |

¹ | tail -40: bash pipeline (includes bash startup) · | grep -E 'FAIL|Error': the agent must already know what to grep for, and loses the summary line

## Processes and browser (scale-independent)


#### Who is listening on port 56680?

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port | 6 | 11 | 17 | — | PID found | 116 | 92.5 | 116 | — |
| PowerShell Get-NetTCPConnection | 49 | 41 | 90 | +429% | PID found | 1,467 | 1,271 | 1,966 | 12.6× |
| netstat -ano | findstr ¹ | 10 | 104 | 114 | +571% | PID found | 72.8 | 58.8 | 73.6 | 0.6× |

¹ netstat -ano | findstr: gives a PID only; a second call (tasklist) is needed for the process name

#### Free a port: kill the listener until the port accepts no connection

8 runs each, a new listener per run (started untimed). The written tokens use a generic port number.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit port --kill | 8 | 29 | 37 | — | freed 8/8 | 308 | 274 | 276 | — |
| PowerShell Stop-Process | 41 | 0 | 41 | +11% | freed 8/8 | 1,580 | 1,457 | 1,723 | 5.1× |

#### Serve a fixture directory: start → first HTTP 200

10 runs each. Output = the first lines the server printed. The written tokens count the server code the agent has to write.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit serve | 9 | 41 | 50 | — | 200 OK | 45.3 | 36.2 | 103 | — |
| python -m http.server | 11 | 35 | 46 | -8% | 200 OK | 222 | 205 | 253 | 4.9× |
| node inline server | 227 | 13 | 240 | +380% | 200 OK | 115 | 83.2 | 114 | 2.5× |

#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup, both arms drive the same browser.

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL | 42 | 225 | 267 | — | 4/4 PNGs | 1,463 | 1,437 | 1,463 | — |
| Python Playwright script ¹ | 143 | 5 | 148 | -45% | 4/4 PNGs | 2,112 | 1,990 | 3,491 | 1.4× |

¹ Python Playwright script: same installed Edge (channel=msedge), nothing downloaded

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs bykit | correct | median ms | min ms | cold ms | × bykit time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page --click --text --console | 25 | 65 | 90 | — | 100% | 991 | 956 | 950 | — |
| Python Playwright script | 147 | 44 | 191 | +112% | 100% | 1,363 | 1,294 | 1,303 | 1.4× |

## Follow-up checks (by hand, after the run above)

- **Drift between runs.** Arms that did not change also moved between the baseline run and this one:
  python heredoc 334 → 374 ms, PowerShell port lookup 896 → 1,467 ms, PowerShell kill 1,021 → 1,580 ms.
  Compare bykit with its own baseline, not with these.
- **Old vs new, interleaved.** The committed HEAD was built separately and alternated with the new
  binary. The 8 edit tasks (25 rounds) took 199 → 173 ms median. `shot` (8 rounds) took 1,412 → 1,427 ms,
  which is the same; the `shot` difference in the table is drift.
- **Tree kill.** A listener with a child process, plus an unrelated process, was killed with
  `bykit port N --kill`. The listener and its child were gone; the unrelated process kept running.
- **Large rename is still noisy for python**: 777 ms min, 3,483 ms median (antivirus). bykit:
  631 ms min, 769 ms median.
