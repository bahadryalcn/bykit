# Bykit benchmark tables

Windows 11 x64, macOS 27.0.1 (Apple M5 Pro) and Linux (Debian trixie in Docker on WSL2) · 2026-12-06 · 693 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Times are milliseconds. CPU ms is the user + kernel time of the whole process tree a call started; Peak MB is the largest peak memory of one of its processes (private commit on Windows, resident set on Linux and macOS). Token counts include the command and its output. Blank measurements mean the harness did not report that value. Compare arms within the same platform, workload, scale and suite.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 10.7 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 7.8 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 25.8 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 30.8 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 36.2 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 19.3 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 185.0 | — | — | — | Reported |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 105.49 | 112.92 | 65.62 | 1.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 105.89 | 111.64 | 66.41 | 1.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 265.94 | 283.63 | 218.75 | 5.9 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 334.83 | 351.32 | 311.72 | 19.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 13.95 | 15.69 | 7.81 | 1.0 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 69.64 | 78.85 | 49.22 | 7.6 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 48.05 | 53.99 | 32.81 | 6.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 13.53 | 14.86 | 9.38 | 1.0 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 54.27 | 56.69 | 42.19 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 74.21 | 80.74 | 56.25 | 9.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 42.32 | 46.06 | 32.03 | 6.2 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 22.1 | 24.51 | 17.97 | 2.1 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 41 | 90 | 780.22 | 831.76 | 611.72 | 102.4 | PID found |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 39.16 | 42.51 | 39.06 | 6.8 | PID found |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 151.62 | 156.19 | 39.06 | 2.1 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 893.49 | 903.12 | 564.45 | 102.2 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 41 | 50 | 47.37 | 55.97 | 14.06 | 1.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 159.96 | 177.65 | 123.44 | 14.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 77.78 | 89.72 | 56.25 | 53.1 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 850.77 | 856.78 | 14.06 | 1.1 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1190.65 | 1213.24 | 120.31 | 6.2 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 870.83 | 898.65 | 232.81 | 6.2 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1334.06 | 1344.01 | 103.12 | 12.7 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1238.25 | 1257.71 | 90.62 | 12.7 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 145 | 187 | 920.63 | 927.56 | 3312.5 | 135.2 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2067.83 | 2099.48 | 4031.25 | 157.2 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 565.49 | 571.79 | 2465.62 | 99.4 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 972.66 | 987.93 | 2571.88 | 113.5 | 100% |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 17.23 | 18.81 | 26.56 | 3.5 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 16.75 | 20.11 | 32.03 | 3.6 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 2,026 | 2,031 | 16.6 | 17.68 | 25.0 | 3.1 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 30.81 | 34.08 | 48.44 | 4.8 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 36.89 | 38.57 | 39.06 | 6.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 33.51 | 35.65 | 29.69 | 6.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 14.99 | 17.41 | 13.28 | 4.6 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 15.15 | 18.2 | 11.72 | 4.5 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 13.8 | 16.35 | 9.38 | 5.8 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 14.07 | 17.0 | 12.5 | 5.9 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 9.29 | 12.22 | 7.81 | 1.2 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 17.25 | 18.75 | 13.28 | 4.7 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 28.84 | 31.29 | 18.75 | 5.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 528 | 588 | 41.56 | 44.65 | 30.47 | 6.3 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 9.53 | 10.33 | 5.47 | 1.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 14.15 | 15.85 | 8.59 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 10.15 | 11.24 | 9.38 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 44.46 | 47.78 | 39.84 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 41.15 | 42.84 | 34.38 | 19.1 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 9.56 | 10.06 | 3.91 | 1.0 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 43.81 | 45.06 | 33.59 | 7.2 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 40.35 | 42.31 | 39.06 | 19.5 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 54.19 | 57.12 | 18.75 | 1.9 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 79.76 | 84.99 | 36.72 | 7.5 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 71.26 | 80.13 | 35.94 | 18.3 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 9.7 | 11.2 | 4.69 | 1.0 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 11.89 | 13.13 | 9.38 | 1.4 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 40.75 | 43.67 | 31.25 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 9.94 | 10.9 | 6.25 | 1.0 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 22.85 | 25.72 | 14.06 | 1.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 39.88 | 45.27 | 30.47 | 6.2 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 157 | 167 | 54.58 | 58.37 | 138.28 | 2.7 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 106.98 | 113.59 | 78.12 | 7.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 208.46 | 219.89 | 150.78 | 6.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 87.05 | 115.23 | 114.84 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 157.74 | 174.29 | 146.88 | 6.1 | all files identical |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 52.67 | 55.16 | 75.0 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 37.01 | 38.67 | 33.59 | 2.2 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 37.68 | 40.04 | 39.84 | 3.2 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 56.93 | 59.87 | 44.53 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 31.35 | 34.67 | 25.0 | 5.9 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 70.82 | 93.27 | 78.12 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 73.2 | 93.1 | 69.53 | 6.1 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 142 | 150 | 58.8 | 63.41 | 46.09 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 32.79 | 34.19 | 23.44 | 5.9 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 72.29 | 93.91 | 75.0 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 92.58 | 103.36 | 75.0 | 6.1 | Partial: 86% |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 54.94 | 58.59 | 362.5 | 5.5 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 49.43 | 52.25 | 382.03 | 5.4 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 41,732 | 41,737 | 49.7 | 52.66 | 385.94 | 4.2 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 82.32 | 86.62 | 675.0 | 36.0 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 485.43 | 509.07 | 446.09 | 6.1 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 414.14 | 448.31 | 412.5 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 17.17 | 18.03 | 15.62 | 5.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 17.3 | 20.1 | 11.72 | 5.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 14.13 | 15.67 | 9.38 | 5.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 14.12 | 15.92 | 8.59 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 9.54 | 10.29 | 7.03 | 1.3 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 18.88 | 20.05 | 14.06 | 5.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 30.52 | 32.34 | 24.22 | 6.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 562 | 622 | 42.78 | 44.74 | 37.5 | 7.7 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 9.8 | 11.23 | 7.81 | 1.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 14.21 | 15.39 | 7.81 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 9.96 | 11.38 | 4.69 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 43.92 | 45.53 | 28.91 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 41.53 | 43.29 | 36.72 | 19.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 13.05 | 14.03 | 7.81 | 3.0 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 46.25 | 48.56 | 38.28 | 7.9 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 42.47 | 44.42 | 36.72 | 20.7 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 62.35 | 66.02 | 35.16 | 6.4 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 87.85 | 92.79 | 44.53 | 8.0 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 81.74 | 85.77 | 41.41 | 26.6 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 10.0 | 10.79 | 7.03 | 1.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 11.56 | 13.07 | 5.47 | 1.5 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 40.02 | 42.78 | 33.59 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 24.22 | 25.21 | 24.22 | 3.2 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 43.12 | 46.72 | 38.28 | 3.7 | 100% |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 55.31 | 59.22 | 42.97 | 8.4 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 168 | 178 | 965.83 | 1034.06 | 2195.31 | 8.9 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 2663.69 | 2690.77 | 726.56 | 7.8 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 5516.64 | 5802.18 | 1681.64 | 6.1 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 232.92 | 242.48 | 607.42 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 2764.69 | 3252.6 | 1507.81 | 6.1 | all files identical |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 69.83 | 71.9 | 143.75 | 13.6 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 50.3 | 52.72 | 75.0 | 12.5 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 57.98 | 59.99 | 60.16 | 12.9 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 59.63 | 64.94 | 43.75 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 32.98 | 35.15 | 25.0 | 5.9 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 95.29 | 113.59 | 92.19 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 128.46 | 141.59 | 88.28 | 6.1 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 154 | 162 | 59.94 | 64.19 | 50.0 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 32.47 | 35.0 | 22.66 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 105.2 | 112.89 | 79.69 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 139.55 | 141.93 | 76.56 | 6.1 | Partial: 86% |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 17.01 | 18.7 | 51.04 | 3.5 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 16.92 | 18.1 | 42.71 | 3.7 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 38.15 | 55.12 | 32.29 | 3.1 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 130.09 | 144.4 | 106.25 | 5.9 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 108.03 | 125.34 | 91.67 | 5.9 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 17.33 | 18.72 | 12.5 | 2.9 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 15.17 | 17.19 | 13.54 | 4.7 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 15.21 | 16.3 | 14.58 | 4.5 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 26.08 | 61.98 | 20.83 | 2.9 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 29.13 | 64.98 | 20.83 | 2.9 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 27.12 | 73.53 | 14.58 | 2.6 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 8.69 | 9.48 | 1.04 | 1.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 20.58 | 21.66 | 17.71 | 2.6 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 19.88 | 21.81 | 16.67 | 2.5 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 53.33 | 57.6 | 79.17 | 3.9 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 93.92 | 106.25 | 90.62 | 3.2 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 71.7 | 76.25 | 79.17 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 35.04 | 38.04 | 36.46 | 2.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 59.76 | 68.63 | 47.92 | 5.8 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 61.86 | 64.71 | 45.83 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 61.25 | 66.59 | 53.12 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 99.49 | 108.72 | 95.83 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 34.83 | 36.38 | 21.88 | 5.8 | 100% |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 50.46 | 53.83 | 448.96 | 5.4 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 48.67 | 50.26 | 395.83 | 5.7 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 98.41 | 102.75 | 384.38 | 4.2 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 978.39 | 1021.35 | 863.54 | 8.9 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 850.05 | 903.46 | 830.21 | 6.0 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 52.27 | 56.33 | 358.33 | 4.1 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 17.84 | 20.2 | 14.58 | 4.9 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 17.4 | 20.03 | 14.58 | 5.0 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 29.84 | 30.49 | 19.79 | 3.2 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 30.8 | 32.2 | 17.71 | 3.5 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 28.03 | 29.36 | 17.71 | 2.5 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 8.9 | 9.52 | 7.29 | 1.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 28.5 | 31.44 | 14.58 | 2.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 28.02 | 31.32 | 15.62 | 2.5 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 72.84 | 77.72 | 143.75 | 13.6 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 143.46 | 155.02 | 151.04 | 13.0 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 87.96 | 92.75 | 122.92 | 12.7 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 54.13 | 58.23 | 98.96 | 12.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 63.13 | 67.54 | 53.12 | 5.9 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 86.09 | 90.22 | 45.83 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 90.93 | 98.17 | 66.67 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 398.96 | 409.36 | 364.58 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 33.84 | 37.61 | 20.83 | 5.8 | 100% |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 123 | 131 | 1045.53 | 1090.67 | 897.32 | 46.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 189 | 192 | 1067.0 | 1087.14 | 904.02 | 46.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 449 | 453 | 1007.27 | 1013.9 | 866.07 | 46.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 137 | 143 | 109.55 | 110.67 | 113.84 | 3.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 214 | 218 | 137.38 | 141.01 | 125.0 | 4.4 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 78.64 | 80.22 | 87.05 | 3.2 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 83 | 92 | 554.9 | 561.3 | 1185.27 | 228.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 569.93 | 581.37 | 1187.5 | 229.3 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 537.12 | 545.4 | 1180.8 | 229.3 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 263.78 | 273.41 | 292.41 | 86.8 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 286.0 | 290.49 | 310.27 | 86.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 166 | 168 | 230.78 | 234.87 | 267.86 | 86.5 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 155 | 162 | 679.62 | 691.59 | 5267.86 | 139.4 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 52 | 57 | 700.76 | 713.83 | 5381.7 | 139.5 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 721 | 724 | 669.8 | 675.38 | 5354.91 | 139.3 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 163 | 169 | 1490.37 | 1505.0 | 18102.68 | 118.6 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 1505.67 | 1511.32 | 18223.21 | 117.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 104 | 109 | 1520.11 | 1544.12 | 18093.75 | 118.3 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,702 | 1,705 | 1228.98 | 1279.63 | 17767.86 | 118.4 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 556 | 558 | 1454.24 | 1496.98 | 17787.95 | 118.0 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 143 | 185 | 984.81 | 999.31 | 2931.25 | 134.7 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 184 | 297 | 1400.36 | 1778.57 | 3890.62 | 154.7 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 184 | 303 | 1182.34 | 1231.19 | 3528.12 | 155.4 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 926.09 | 948.14 | 3003.12 | 127.7 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1116.35 | 1127.81 | 3112.5 | 123.9 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1107.47 | 1121.2 | 3615.62 | 134.5 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1094.72 | 1104.49 | 3278.12 | 131.6 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 126.37 | 127.9 | 34.38 | 3.4 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 929.97 | 989.1 | 3437.5 | 164.7 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 1099.71 | 1209.79 | 3743.75 | 156.9 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 157 | 191 | 1191.11 | 1192.88 | 3659.38 | 155.4 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 915.89 | 970.8 | 3365.62 | 165.6 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1158.36 | 1176.04 | 3803.12 | 157.2 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1123.33 | 1190.9 | 3703.12 | 156.4 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 911.75 | 912.69 | 3215.62 | 167.2 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1146.84 | 1148.15 | 3812.5 | 156.5 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1157.94 | 1186.24 | 3884.38 | 155.7 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 17.62 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 18.0 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 16.94 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 19.75 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 41.64 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 44.5 | — | — | — | Reported |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 5.5 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 4.4 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 7.0 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 22.5 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 41.5 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 4.7 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 78.77 | 85.51 | 31.79 | 4.3 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 76.57 | 84.76 | 31.13 | 4.4 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 192.43 | 198.42 | 166.8 | 14.4 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 354.09 | 358.4 | 333.48 | 39.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 10.22 | 11.24 | 4.2 | 5.0 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 32.2 | 35.54 | 29.52 | 15.4 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 23.77 | 25.8 | 20.92 | 14.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 10.36 | 11.05 | 4.21 | 4.8 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 24.61 | 27.04 | 22.02 | 14.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 40.04 | 41.72 | 36.41 | 18.4 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 23.14 | 25.92 | 20.35 | 14.3 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 76 | 82 | 8.55 | 9.53 | 5.64 | 3.9 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 67 | 84 | 37.77 | 38.69 | 33.48 | 2.1 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 11.49 | 13.91 | 9.12 | 4.0 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 43.15 | 44.28 | 40.59 | 2.4 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 54 | 63 | 6.96 | 7.5 | 3.8 | 4.0 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 80.1 | 82.24 | 55.13 | 24.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 73.67 | 75.81 | 52.22 | 43.7 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 758.42 | 767.87 | 7.67 | 4.1 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1073.07 | 1077.24 | 44.96 | 4.6 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 774.12 | 780.75 | 104.51 | 4.6 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 903.21 | 908.45 | 67.31 | 26.4 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 816.34 | 820.98 | 68.61 | 26.3 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 158 | 200 | 697.06 | 710.68 | 1379.82 | 202.7 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1651.35 | 1652.17 | 2673.04 | 194.7 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 439.76 | 451.26 | 1200.28 | 200.5 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1026.11 | 1033.97 | 1506.87 | 190.0 | 100% |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 10.06 | 12.09 | 23.69 | 7.2 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 10.08 | 11.63 | 23.71 | 7.2 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 10.47 | 11.68 | 18.89 | 6.5 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 10.63 | 11.84 | 27.91 | 9.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 10.97 | 11.56 | 8.68 | 1.7 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 10.18 | 10.81 | 7.93 | 1.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 9.89 | 10.67 | 7.81 | 8.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 9.89 | 10.48 | 7.86 | 8.7 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 3.44 | 4.19 | 1.59 | 1.4 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 4.29 | 4.94 | 2.52 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 5.55 | 6.08 | 3.6 | 5.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 10.46 | 11.14 | 8.01 | 8.6 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 7.86 | 8.73 | 3.9 | 1.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 23.19 | 25.0 | 20.66 | 14.3 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.01 | 6.67 | 3.36 | 4.1 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 3.82 | 4.21 | 1.71 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 4.97 | 5.84 | 3.18 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 24.91 | 26.99 | 22.12 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.17 | 46.87 | 42.3 | 39.8 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 6.11 | 6.79 | 3.5 | 4.3 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 24.86 | 26.33 | 21.87 | 14.6 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 45.14 | 46.86 | 43.08 | 40.0 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 13.38 | 13.93 | 10.13 | 5.2 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 28.2 | 29.46 | 24.19 | 14.7 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 42.87 | 44.53 | 40.29 | 37.9 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 5.89 | 6.88 | 3.42 | 4.9 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 6.6 | 7.23 | 2.97 | 2.9 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 26.42 | 27.74 | 23.21 | 15.5 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 5.72 | 6.24 | 3.38 | 4.9 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 12.71 | 13.58 | 5.82 | 3.0 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 25.32 | 27.47 | 22.67 | 15.6 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 157 | 167 | 26.52 | 27.46 | 50.38 | 7.2 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 35.09 | 36.82 | 31.7 | 15.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 23.05 | 24.9 | 22.15 | 2.4 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 25.33 | 27.05 | 36.72 | 6.6 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 15.82 | 17.56 | 19.15 | 8.5 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 9.81 | 11.49 | 7.86 | 8.3 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 10.46 | 11.77 | 8.27 | 8.4 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 159 | 167 | 29.3 | 31.87 | 25.32 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 22.97 | 26.14 | 20.58 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 27.26 | 29.37 | 25.28 | 14.4 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 26.98 | 29.23 | 25.36 | 14.3 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 156 | 164 | 30.35 | 32.42 | 25.7 | 14.4 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 24.46 | 25.77 | 20.82 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 26.4 | 29.11 | 24.99 | 14.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 26.41 | 28.88 | 25.17 | 14.4 | Partial: 86% |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 44.68 | 45.27 | 426.29 | 9.6 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 42.97 | 43.91 | 426.14 | 9.3 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 42.11 | 42.8 | 374.37 | 6.8 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 44.73 | 46.49 | 456.53 | 40.9 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 425.91 | 449.39 | 428.17 | 1.8 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 430.67 | 441.85 | 426.9 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 12.46 | 13.07 | 10.03 | 9.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.29 | 13.25 | 10.04 | 9.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 3.95 | 4.66 | 1.74 | 1.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 7.66 | 8.43 | 5.6 | 1.6 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 6.0 | 6.52 | 3.79 | 5.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 12.52 | 13.37 | 9.92 | 9.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 9.22 | 10.25 | 4.82 | 1.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 23.66 | 25.63 | 21.0 | 15.2 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.43 | 6.89 | 3.4 | 4.1 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 3.99 | 4.57 | 1.74 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.43 | 6.07 | 3.24 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 25.52 | 26.66 | 22.05 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.22 | 45.79 | 42.1 | 39.9 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 8.46 | 9.09 | 5.34 | 6.5 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 26.54 | 28.54 | 23.35 | 15.8 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 45.45 | 47.02 | 43.46 | 41.2 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 18.31 | 19.41 | 14.77 | 9.3 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 34.28 | 35.79 | 30.32 | 16.1 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 51.15 | 53.08 | 48.77 | 42.5 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 6.31 | 6.97 | 3.53 | 4.9 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 6.53 | 7.34 | 3.01 | 3.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 26.8 | 28.62 | 23.33 | 15.5 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 10.48 | 11.74 | 7.84 | 7.3 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 24.8 | 25.85 | 17.35 | 11.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 31.05 | 32.79 | 27.78 | 17.9 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 168 | 178 | 285.84 | 322.47 | 1040.49 | 14.5 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 187.88 | 196.36 | 184.35 | 15.2 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 292.54 | 296.23 | 286.93 | 2.4 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 229.01 | 237.56 | 628.0 | 6.8 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 40.77 | 42.64 | 81.52 | 9.8 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 31.52 | 33.77 | 47.29 | 9.7 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 32.91 | 34.18 | 48.26 | 9.6 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 170 | 178 | 34.31 | 36.39 | 29.44 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 26.81 | 28.53 | 22.59 | 14.5 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 32.07 | 35.12 | 31.88 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 31.54 | 34.27 | 31.57 | 14.4 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 169 | 177 | 33.89 | 36.45 | 29.24 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 27.49 | 28.66 | 22.9 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 33.18 | 34.59 | 32.43 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 32.0 | 34.09 | 31.7 | 14.4 | Partial: 86% |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 10.08 | 12.14 | 22.91 | 7.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 10.57 | 11.5 | 23.6 | 7.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 17.56 | 18.49 | 24.88 | 12.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 30.05 | 32.2 | 27.24 | 13.2 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 25.94 | 27.79 | 23.06 | 12.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 10.77 | 12.63 | 18.79 | 6.4 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 10.67 | 11.72 | 8.08 | 8.7 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 10.19 | 11.36 | 7.96 | 8.7 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 9.02 | 10.1 | 6.54 | 12.2 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.31 | 9.76 | 6.49 | 12.3 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 8.53 | 9.85 | 5.85 | 10.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.37 | 6.37 | 3.12 | 4.1 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.11 | 9.14 | 5.79 | 11.1 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.84 | 9.13 | 5.63 | 11.0 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 14.97 | 16.24 | 18.14 | 8.4 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 22.59 | 24.78 | 19.7 | 11.8 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 23.53 | 25.39 | 19.94 | 11.2 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 9.63 | 11.09 | 7.23 | 8.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 157 | 165 | 29.02 | 33.63 | 25.73 | 14.3 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 32.93 | 35.56 | 28.41 | 14.3 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 31.82 | 34.05 | 29.15 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 120 | 127 | 43.68 | 46.05 | 39.91 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 24.08 | 26.39 | 20.81 | 14.3 | 100% |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 43.8 | 45.76 | 426.07 | 9.6 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 42.6 | 43.58 | 424.37 | 9.2 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 54.1 | 55.53 | 389.77 | 13.7 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 153.26 | 158.56 | 164.91 | 18.0 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 125.84 | 131.75 | 125.0 | 13.6 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 42.41 | 43.35 | 373.56 | 6.7 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 12.51 | 13.41 | 10.01 | 9.2 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.44 | 12.97 | 9.99 | 9.1 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 9.51 | 10.5 | 6.83 | 12.8 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 10.36 | 11.11 | 7.17 | 13.0 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 9.05 | 9.98 | 6.1 | 11.1 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.63 | 6.38 | 3.17 | 4.1 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 7.93 | 8.98 | 5.67 | 11.0 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.04 | 9.47 | 5.8 | 11.0 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 26.19 | 28.29 | 63.86 | 9.8 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 34.93 | 38.08 | 71.92 | 12.1 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 49.03 | 51.54 | 85.26 | 11.2 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 15.74 | 17.27 | 32.95 | 9.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 168 | 176 | 35.03 | 36.49 | 29.85 | 14.4 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 36.44 | 38.44 | 32.31 | 14.4 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 39.53 | 41.62 | 40.06 | 14.4 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 130 | 137 | 245.06 | 248.98 | 241.23 | 14.4 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 26.91 | 28.43 | 22.98 | 14.4 | 100% |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 136 | 144 | 325.49 | 332.16 | 320.62 | 49.4 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 315.31 | 320.12 | 307.85 | 48.8 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 418 | 422 | 315.63 | 322.34 | 312.19 | 49.4 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 150 | 156 | 41.59 | 42.76 | 37.93 | 20.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 218 | 222 | 41.31 | 41.77 | 41.71 | 20.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,036 | 3,038 | 31.5 | 35.45 | 31.4 | 20.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 83 | 92 | 423.61 | 424.37 | 905.66 | 206.5 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 425.81 | 429.68 | 903.77 | 206.6 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 420.8 | 425.2 | 900.52 | 205.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 154.74 | 157.38 | 190.4 | 80.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 154.0 | 154.82 | 187.87 | 80.9 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 208 | 210 | 147.7 | 149.57 | 182.34 | 81.4 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 169 | 176 | 544.46 | 573.06 | 4289.44 | 106.7 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 69 | 74 | 540.19 | 544.12 | 4247.81 | 106.6 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 742 | 745 | 513.94 | 556.01 | 4302.93 | 107.3 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 176 | 182 | 807.68 | 864.19 | 6492.03 | 90.2 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 793.91 | 816.98 | 6340.4 | 91.1 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 817.76 | 822.21 | 6426.13 | 91.2 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,703 | 1,706 | 696.97 | 766.73 | 6456.94 | 91.1 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 812.47 | 889.91 | 6490.57 | 91.3 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 158 | 200 | 625.78 | 707.28 | 1367.81 | 203.0 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 244 | 357 | 836.89 | 839.31 | 1600.9 | 203.8 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 244 | 363 | 769.28 | 776.92 | 1544.33 | 205.7 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 443.62 | 450.88 | 1185.03 | 200.5 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 537.24 | 540.21 | 1273.46 | 199.2 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 631.68 | 664.24 | 1530.78 | 203.5 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 622.26 | 629.66 | 1421.12 | 204.2 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 117.59 | 119.66 | 11.31 | 7.8 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 406.81 | 409.63 | 1035.91 | 202.5 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 162 | 194 | 625.44 | 627.02 | 1470.7 | 205.5 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 156 | 190 | 616.72 | 617.04 | 1369.54 | 204.2 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 416.83 | 455.08 | 1117.34 | 203.8 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 601.34 | 605.07 | 1502.53 | 205.7 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 608.33 | 626.33 | 1353.96 | 203.7 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 422.76 | 426.82 | 1099.56 | 203.6 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 663.7 | 674.02 | 1557.76 | 205.8 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 625.08 | 634.52 | 1403.86 | 205.9 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 8.44 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 8.76 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 7.43 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 8.79 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 52.35 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 59.28 | — | — | — | Reported |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.3 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 1.0 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 1.1 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 7.6 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 15.6 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 1.2 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 27.21 | 28.87 | 14.63 | 6.8 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 27.11 | 28.41 | 13.88 | 6.9 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 59.87 | 63.74 | 58.51 | 8.3 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 151.66 | 168.66 | 155.92 | 44.5 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 4.02 | 4.47 | 2.3 | 7.2 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 20.04 | 23.55 | 20.36 | 11.2 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 11.76 | 13.42 | 11.74 | 9.9 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 4.06 | 4.48 | 2.21 | 7.0 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 16.3 | 19.01 | 16.33 | 11.2 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 24.6 | 27.65 | 25.0 | 13.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 11.78 | 13.67 | 11.75 | 9.9 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 67 | 73 | 6.67 | 7.23 | 6.62 | 6.0 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 52 | 69 | 5.5 | 6.02 | 5.37 | 3.3 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 28.51 | 29.31 | 18.33 | 6.1 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 30.6 | 37.81 | 7.42 | 3.2 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 31 | 40 | 10.92 | 10.98 | 1.68 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 32.59 | 35.03 | 31.38 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 26.64 | 28.3 | 28.25 | — | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 730.32 | 730.74 | 4.68 | 6.3 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1022.39 | 1023.29 | 17.04 | 11.9 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 758.13 | 761.16 | 43.14 | 12.1 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 841.07 | 844.26 | 40.16 | 22.2 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 743.13 | 745.22 | 41.59 | 22.2 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 135 | 177 | 457.26 | 459.26 | 1470.0 | 219.1 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1182.79 | 1216.44 | 3702.35 | 220.5 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 449.37 | 458.64 | 1290.0 | 213.8 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 684.59 | 694.67 | 1362.33 | 211.3 | 100% |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 5.13 | 5.86 | 7.46 | 7.9 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 5.04 | 5.62 | 6.98 | 8.2 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 5.59 | 6.24 | 10.59 | 5.1 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 13.8 | 14.28 | 27.49 | 6.6 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 3.83 | 4.1 | 2.75 | 1.9 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 3.55 | 3.89 | 2.52 | 2.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 6.1 | 6.67 | 5.99 | 9.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 6.27 | 6.98 | 6.03 | 9.6 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 1.76 | 1.9 | 0.63 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.13 | 2.44 | 1.07 | 2.2 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.12 | 2.46 | 2.03 | 4.6 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 6.04 | 6.73 | 6.0 | 9.6 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 3.02 | 3.28 | 1.47 | 1.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 11.35 | 11.69 | 11.21 | 9.6 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.67 | 1.99 | 1.5 | 6.5 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 1.75 | 1.84 | 0.61 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.82 | 2.11 | 1.47 | 3.2 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 12.28 | 13.27 | 12.24 | 9.9 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 18.19 | 19.39 | 18.8 | 44.5 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.85 | 2.35 | 1.74 | 6.4 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 13.39 | 16.06 | 13.25 | 9.8 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 20.62 | 23.38 | 21.45 | 46.2 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 7.34 | 8.48 | 7.1 | 7.1 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 14.66 | 16.99 | 15.07 | 10.1 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 20.27 | 22.49 | 20.91 | 42.7 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 2.2 | 2.59 | 1.97 | 7.6 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.77 | 2.11 | 1.67 | 4.3 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 13.24 | 14.09 | 12.56 | 11.0 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 2.29 | 2.46 | 2.05 | 7.4 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 3.4 | 3.87 | 3.13 | 4.3 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 12.52 | 14.1 | 12.29 | 11.0 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 157 | 167 | 19.81 | 22.76 | 35.78 | 8.9 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 20.54 | 22.53 | 20.2 | 10.6 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 9.09 | 11.58 | 6.86 | 3.2 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 12.1 | 14.16 | 16.59 | 6.6 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 5.3 | 5.43 | 6.1 | 6.5 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 2.68 | 2.93 | 2.56 | 4.7 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 2.89 | 3.09 | 2.64 | 4.8 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 133 | 141 | 11.06 | 11.47 | 10.4 | 8.2 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 7.24 | 7.74 | 7.13 | 8.1 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 8.62 | 9.46 | 7.09 | 8.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 8.56 | 9.12 | 7.25 | 8.0 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 131 | 139 | 11.06 | 11.34 | 10.5 | 8.1 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 7.45 | 7.75 | 7.31 | 8.0 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 8.74 | 9.45 | 8.23 | 8.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 8.65 | 9.48 | 8.31 | 8.1 | Partial: 86% |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 14.45 | 15.14 | 59.24 | 8.4 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 11.52 | 13.37 | 56.09 | 8.5 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 20.42 | 21.65 | 78.23 | 7.7 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 188.37 | 191.2 | 395.36 | 36.0 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 54.89 | 56.51 | 53.0 | 2.5 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 49.07 | 52.67 | 48.44 | 2.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 7.96 | 8.63 | 7.88 | 9.9 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 7.71 | 8.49 | 7.45 | 10.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.01 | 2.11 | 0.78 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 2.74 | 2.95 | 1.65 | 2.2 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.06 | 2.28 | 1.99 | 4.6 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 7.83 | 8.71 | 7.86 | 9.8 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 3.27 | 3.59 | 1.87 | 2.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 11.75 | 13.1 | 11.79 | 10.1 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.7 | 2.03 | 1.57 | 6.4 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 1.79 | 1.87 | 0.65 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.86 | 2.28 | 1.24 | 3.2 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 12.05 | 13.19 | 12.13 | 10.0 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 18.57 | 20.61 | 19.14 | 44.6 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 3.56 | 4.09 | 3.5 | 7.9 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 13.37 | 14.45 | 12.92 | 11.3 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 21.19 | 21.98 | 21.3 | 47.5 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 14.77 | 24.35 | 18.3 | 12.9 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 21.01 | 22.56 | 20.85 | 11.3 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 29.74 | 32.0 | 30.4 | 46.9 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 1.7 | 1.95 | 1.35 | 7.7 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.39 | 1.56 | 1.28 | 4.2 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 10.16 | 10.81 | 9.9 | 11.1 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 7.4 | 8.3 | 7.38 | 9.2 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 12.86 | 14.56 | 12.7 | 6.3 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 16.33 | 18.74 | 16.64 | 12.8 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 168 | 178 | 236.67 | 243.0 | 456.82 | 12.9 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 142.58 | 167.25 | 141.02 | 10.6 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 118.55 | 130.39 | 119.66 | 3.3 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 94.83 | 143.62 | 175.77 | 7.7 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 20.83 | 23.11 | 28.19 | 6.4 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 17.08 | 18.08 | 17.64 | 5.5 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 19.4 | 22.3 | 21.5 | 5.4 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 14.04 | 15.92 | 14.29 | 8.2 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 9.91 | 10.8 | 9.42 | 8.2 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 10.7 | 11.4 | 9.89 | 8.3 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 10.52 | 11.62 | 9.94 | 8.1 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 144 | 152 | 14.05 | 16.26 | 13.9 | 8.3 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 9.46 | 10.38 | 9.31 | 8.1 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 10.86 | 11.67 | 9.69 | 8.2 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 10.57 | 11.23 | 9.72 | 8.1 | Partial: 86% |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 5.93 | 6.68 | 9.23 | 7.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 5.79 | 6.33 | 7.87 | 7.7 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 27.14 | 29.41 | 15.99 | 10.4 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 138.5 | 152.69 | 22.73 | 11.3 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 28.16 | 31.0 | 9.69 | 10.5 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 6.3 | 7.15 | 11.28 | 4.8 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 7.13 | 8.08 | 7.02 | 10.1 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 6.96 | 7.92 | 6.72 | 10.1 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 23.28 | 25.37 | 4.9 | 10.2 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 23.1 | 24.26 | 4.87 | 10.7 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 22.16 | 23.72 | 4.03 | 8.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.91 | 2.43 | 1.66 | 6.5 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 20.37 | 25.78 | 3.68 | 9.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 21.45 | 23.72 | 3.86 | 9.3 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 5.54 | 5.87 | 6.5 | 6.6 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 25.83 | 28.15 | 6.5 | 10.3 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 25.26 | 26.57 | 5.72 | 9.3 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 2.88 | 3.51 | 2.66 | 4.7 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 132 | 140 | 11.86 | 13.28 | 11.49 | 8.3 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 41.2 | 44.13 | 15.29 | 11.0 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 41.83 | 55.31 | 17.63 | 11.2 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 111 | 118 | 38.69 | 40.93 | 20.68 | 10.6 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 8.72 | 9.57 | 8.33 | 8.0 | 100% |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 12.27 | 13.1 | 58.92 | 8.8 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 10.96 | 12.08 | 55.18 | 8.8 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 62.38 | 64.51 | 95.82 | 11.9 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 220.78 | 235.35 | 102.32 | 17.5 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 105.57 | 110.75 | 74.69 | 11.9 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 16.54 | 19.09 | 75.85 | 5.5 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 8.82 | 10.64 | 8.84 | 9.9 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 8.47 | 10.7 | 8.51 | 10.2 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 21.75 | 22.98 | 4.92 | 10.9 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 22.88 | 26.09 | 5.48 | 11.7 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 21.14 | 22.46 | 4.02 | 9.4 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.91 | 2.17 | 1.61 | 6.7 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 20.05 | 21.65 | 3.52 | 9.4 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 19.84 | 22.44 | 3.61 | 9.3 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 12.25 | 13.87 | 17.44 | 6.5 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 39.65 | 44.13 | 22.25 | 10.3 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 38.08 | 39.94 | 17.84 | 9.3 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 8.49 | 11.12 | 10.02 | 5.5 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 142 | 150 | 16.6 | 18.88 | 15.83 | 8.4 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 48.09 | 55.38 | 20.77 | 12.1 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 52.63 | 57.88 | 29.28 | 12.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 194.19 | 220.52 | 176.76 | 12.0 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 11.77 | 13.43 | 11.33 | 8.1 | 100% |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 112 | 120 | 273.83 | 294.13 | 276.53 | 37.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 311.66 | 318.67 | 287.16 | 36.2 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 390 | 394 | 293.58 | 299.45 | 292.0 | 37.0 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 126 | 132 | 36.36 | 38.06 | 44.88 | 18.4 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 211 | 215 | 70.29 | 70.99 | 52.32 | 18.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,994 | 2,996 | 34.55 | 38.18 | 35.07 | 18.3 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 83 | 92 | 652.16 | 659.99 | 1254.51 | 242.7 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 674.73 | 687.79 | 1260.03 | 247.3 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 646.75 | 682.89 | 1247.74 | 246.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 167.95 | 169.81 | 206.07 | 86.1 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 111 | 116 | 207.34 | 209.38 | 214.37 | 86.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 127 | 129 | 168.06 | 172.76 | 205.67 | 86.7 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 144 | 151 | 472.51 | 475.72 | 3750.98 | 128.6 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 42 | 47 | 486.62 | 494.35 | 3695.19 | 130.4 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 711 | 714 | 456.55 | 469.75 | 3723.14 | 129.1 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 151 | 157 | 750.74 | 758.63 | 11487.26 | 97.7 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 780.29 | 809.59 | 11496.66 | 97.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 105 | 110 | 758.83 | 788.96 | 11340.84 | 97.5 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,309 | 1,312 | 673.01 | 694.31 | 11115.96 | 97.2 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 723.17 | 736.99 | 11011.34 | 97.8 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 133 | 175 | 573.16 | 593.2 | 1506.0 | 219.6 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 144 | 257 | 1117.5 | 1123.7 | 2078.72 | 219.8 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 144 | 263 | 795.05 | 853.21 | 1552.82 | 216.4 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 344.47 | 458.77 | 1140.0 | 215.0 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 410.53 | 536.11 | 1316.67 | 213.6 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 664.59 | 781.77 | 1657.62 | 219.1 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 522.65 | 653.23 | 1270.0 | 214.2 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 135.25 | 136.91 | 43.22 | 51.5 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 319.83 | 328.24 | 1012.0 | 213.7 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 156 | 188 | 595.29 | 607.6 | 1532.0 | 214.4 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 498.38 | 499.89 | 1080.0 | 215.3 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 292.59 | 348.24 | 974.0 | 213.5 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 603.19 | 603.87 | 1471.35 | 215.2 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 504.0 | 506.26 | 1130.0 | 214.4 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 346.14 | 452.35 | 1126.0 | 214.6 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 635.2 | 731.31 | 1603.55 | 215.1 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 626.8 | 637.42 | 1338.0 | 214.9 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 29.28 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 11.88 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 29.05 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 13.4 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 64.07 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 60.14 | — | — | — | Reported |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 7 | 19 | 16.67 | 17.77 | 9.38 | 1.0 | 1/1 files |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 39.56 | 41.9 | 35.16 | 47.8 | 0/1 files |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 458 | 470 | 16.07 | 17.56 | 12.5 | 4.7 | 100% |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 27.02 | 29.75 | 23.44 | 4.7 | 100% |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 157 | 171 | 107.85 | 116.47 | 135.94 | 2.5 | 200/200 files |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 386.29 | 436.67 | 213.28 | 5.0 | 200/200 files |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 982.57 | 1001.47 | 3292.19 | 134.1 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 243 | 387 | 2266.47 | 2581.24 | 3853.12 | 153.5 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 778.34 | 812.87 | 2906.25 | 118.1 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 377 | 464 | 3014.93 | 3105.81 | 4443.75 | 128.5 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 790.01 | 841.98 | 3159.38 | 137.6 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 290 | 376 | 2285.66 | 2319.18 | 4534.38 | 153.2 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 797.88 | 814.63 | 3176.56 | 140.7 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 284 | 371 | 2324.64 | 2383.08 | 4584.38 | 152.7 | 100% |

## macOS · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 682.8 | 718.11 | 1384.9 | 204.6 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 242 | 386 | 2123.88 | 2147.4 | 2104.17 | 194.3 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 456.79 | 469.24 | 1219.57 | 200.5 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 375 | 462 | 2784.84 | 2802.09 | 2500.78 | 193.1 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 411.68 | 476.35 | 1115.62 | 203.4 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 289 | 375 | 2062.17 | 2065.74 | 2234.4 | 196.5 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 448.31 | 484.81 | 1190.47 | 203.9 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 283 | 370 | 2070.8 | 2073.24 | 2294.4 | 196.7 | 100% |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 12.08 | 12.62 | 20.34 | 6.6 | 100% |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 7.76 | 8.38 | 9.3 | 5.5 | 100% |
| What changed? (60 modified files) | tokf run git diff --stat | 7 | 968 | 975 | 27.87 | 28.28 | 12.22 | 13.1 | 100% |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 37.9 | 38.51 | 20.89 | 10.1 | 100% |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 112 | 123 | 251.49 | 260.49 | 252.11 | 37.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 391 | 399 | 272.42 | 278.87 | 272.8 | 37.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 209 | 219 | 320.34 | 341.26 | 285.72 | 37.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 192 | 201 | 294.35 | 300.62 | 270.12 | 36.2 | 100% |
