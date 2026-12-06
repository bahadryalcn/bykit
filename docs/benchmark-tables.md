# Bykit benchmark tables

Windows 11 x64, macOS 27.0.1 (Apple M5 Pro) and Linux (Debian trixie in Docker on WSL2) · 2026-12-06 · 693 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Times are milliseconds. CPU ms is the user + kernel time of the whole process tree a call started; Peak MB is the largest peak memory of one of its processes (private commit on Windows, resident set on Linux and macOS). Token counts include the command and its output. Blank measurements mean the harness did not report that value. Compare arms within the same platform, workload, scale and suite.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 10.6 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 8.9 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 29.4 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 35.8 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 44.4 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 20.5 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 214.0 | — | — | — | Reported |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 124.3 | 134.57 | 70.31 | 1.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 121.84 | 131.03 | 74.22 | 1.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 309.83 | 324.23 | 247.66 | 5.9 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 381.08 | 405.58 | 328.91 | 19.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 16.1 | 18.41 | 8.59 | 1.0 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 80.17 | 91.78 | 55.47 | 7.6 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 51.54 | 60.53 | 44.53 | 6.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 15.91 | 17.7 | 7.81 | 1.0 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 65.89 | 70.11 | 50.0 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 87.54 | 92.4 | 67.19 | 9.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 51.48 | 54.81 | 43.75 | 6.2 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 28.57 | 30.65 | 20.31 | 2.3 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 41 | 90 | 4252.36 | 4352.17 | 661.72 | 102.9 | PID found |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 49.55 | 54.37 | 48.44 | 6.8 | PID found |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 177.85 | 179.97 | 50.78 | 2.3 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 4259.08 | 4299.24 | 652.34 | 102.7 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 40 | 49 | 39.74 | 52.51 | 7.81 | 1.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 175.18 | 181.64 | 126.56 | 14.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 78.91 | 94.73 | 62.5 | 53.0 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 877.81 | 890.89 | 29.69 | 1.1 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1198.35 | 1212.18 | 150.0 | 6.2 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 897.13 | 919.09 | 318.75 | 6.2 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1349.33 | 1360.22 | 98.44 | 12.7 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1250.61 | 1260.51 | 110.94 | 12.7 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 143 | 185 | 972.5 | 1023.66 | 3940.62 | 158.1 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2202.59 | 2230.17 | 4500.0 | 155.1 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 614.48 | 649.17 | 3093.75 | 100.6 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1032.28 | 1055.99 | 2709.38 | 113.4 | 100% |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 20.89 | 21.77 | 35.94 | 3.6 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 18.83 | 22.63 | 42.19 | 3.6 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 2,026 | 2,031 | 19.82 | 22.04 | 17.97 | 3.1 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 35.63 | 38.12 | 84.38 | 4.8 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 43.0 | 45.9 | 36.72 | 6.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 40.29 | 44.46 | 32.81 | 6.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 18.35 | 21.53 | 14.06 | 4.6 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 18.43 | 20.9 | 14.06 | 4.5 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 17.56 | 19.66 | 11.72 | 5.8 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 17.93 | 19.85 | 12.5 | 5.9 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 11.32 | 13.11 | 4.69 | 1.3 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 18.53 | 23.13 | 15.62 | 4.7 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 35.21 | 38.29 | 22.66 | 5.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 528 | 588 | 53.42 | 59.06 | 44.53 | 6.3 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 11.05 | 12.76 | 5.47 | 1.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 17.36 | 18.68 | 13.28 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 12.64 | 14.42 | 10.94 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 54.4 | 57.58 | 39.84 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 48.6 | 52.03 | 46.09 | 19.1 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 11.26 | 13.11 | 7.81 | 1.0 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 53.14 | 61.83 | 37.5 | 7.2 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 49.67 | 53.84 | 43.75 | 19.5 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 64.89 | 70.76 | 26.56 | 1.9 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 92.77 | 100.05 | 47.66 | 7.5 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 85.07 | 89.61 | 49.22 | 18.3 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 10.91 | 12.31 | 7.03 | 1.0 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 13.43 | 15.33 | 10.94 | 1.4 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 48.33 | 51.56 | 39.06 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 10.99 | 14.49 | 9.38 | 1.0 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 27.9 | 29.15 | 21.88 | 1.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 49.57 | 53.33 | 41.41 | 6.2 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 68.22 | 74.33 | 120.31 | 2.6 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 129.2 | 139.17 | 83.59 | 7.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 258.05 | 269.96 | 200.78 | 6.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 97.61 | 110.43 | 119.53 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 195.64 | 216.43 | 182.81 | 6.1 | all files identical |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 63.24 | 67.27 | 89.84 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 44.72 | 47.82 | 39.84 | 2.2 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 45.14 | 48.44 | 40.62 | 3.2 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 55.23 | 60.86 | 50.78 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 37.62 | 40.88 | 26.56 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 88.12 | 101.72 | 91.41 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 81.32 | 106.87 | 81.25 | 6.1 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 142 | 150 | 54.97 | 58.76 | 39.06 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 37.45 | 38.7 | 29.69 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 85.36 | 99.79 | 85.94 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 89.16 | 104.8 | 85.16 | 6.1 | Partial: 86% |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 59.87 | 63.15 | 410.94 | 5.6 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 55.84 | 60.15 | 482.03 | 5.5 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 41,732 | 41,737 | 56.45 | 58.07 | 427.34 | 4.0 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 93.89 | 96.96 | 834.38 | 36.0 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 520.84 | 548.23 | 469.53 | 6.1 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 438.91 | 448.78 | 429.69 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 20.42 | 21.92 | 15.62 | 5.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 20.79 | 22.85 | 13.28 | 5.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 17.39 | 19.58 | 11.72 | 5.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 17.47 | 20.17 | 10.94 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 11.66 | 13.76 | 6.25 | 1.2 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 20.16 | 22.35 | 14.84 | 5.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 33.14 | 35.83 | 22.66 | 6.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 562 | 622 | 47.31 | 51.83 | 35.16 | 7.6 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 10.52 | 11.4 | 4.69 | 1.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 15.75 | 16.84 | 11.72 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 11.15 | 13.09 | 8.59 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 51.92 | 54.81 | 41.41 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 45.77 | 48.43 | 41.41 | 19.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 13.87 | 15.52 | 7.03 | 3.0 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 52.99 | 56.82 | 39.06 | 7.9 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 49.13 | 52.71 | 46.09 | 20.8 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 73.12 | 78.02 | 42.19 | 6.5 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 108.93 | 114.42 | 60.94 | 8.0 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 95.9 | 104.07 | 56.25 | 26.5 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 12.01 | 15.59 | 7.81 | 1.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 15.2 | 16.63 | 8.59 | 1.5 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 49.83 | 56.37 | 36.72 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 26.33 | 30.62 | 22.66 | 3.2 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 49.11 | 52.79 | 38.28 | 3.7 | 100% |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 65.47 | 67.98 | 50.0 | 8.4 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 1664.16 | 1775.8 | 2289.06 | 9.0 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 3557.88 | 3629.97 | 900.39 | 7.8 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 7519.59 | 7629.22 | 1939.45 | 6.1 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 253.85 | 266.6 | 691.41 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 3966.83 | 4406.92 | 1822.27 | 6.1 | all files identical |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 78.0 | 83.97 | 150.0 | 13.6 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 56.56 | 61.16 | 68.75 | 12.6 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 63.31 | 68.52 | 80.47 | 12.9 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 155 | 163 | 55.23 | 57.94 | 43.75 | 5.9 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 37.75 | 41.53 | 30.47 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 97.98 | 108.86 | 94.53 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 153.35 | 157.29 | 94.53 | 6.1 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 156 | 164 | 54.43 | 56.49 | 40.62 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 36.94 | 41.16 | 28.91 | 5.9 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 98.35 | 111.58 | 89.06 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 149.55 | 155.66 | 97.66 | 6.1 | Partial: 86% |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 18.24 | 19.42 | 45.83 | 3.6 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 18.88 | 20.71 | 31.25 | 3.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 40.55 | 45.19 | 30.21 | 3.1 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 124.96 | 127.77 | 102.08 | 5.9 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 102.96 | 108.16 | 86.46 | 5.9 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 17.75 | 19.83 | 58.33 | 3.0 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 17.0 | 19.68 | 9.38 | 4.7 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 17.19 | 19.21 | 12.5 | 4.5 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 23.32 | 25.07 | 21.88 | 2.9 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 22.7 | 25.89 | 15.62 | 2.9 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 22.68 | 25.89 | 17.71 | 2.5 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 9.79 | 11.07 | 7.29 | 1.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 22.14 | 23.66 | 17.71 | 2.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 22.11 | 23.58 | 15.62 | 2.5 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 55.24 | 71.06 | 96.88 | 3.9 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 101.12 | 112.07 | 92.71 | 3.2 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 79.46 | 90.18 | 76.04 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 37.91 | 47.66 | 38.54 | 2.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 49.91 | 56.31 | 42.71 | 5.8 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 64.9 | 76.68 | 56.25 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 65.11 | 75.84 | 57.29 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 99.08 | 105.25 | 85.42 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 33.9 | 37.58 | 22.92 | 5.8 | 100% |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 55.13 | 72.02 | 466.67 | 5.5 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 52.37 | 56.21 | 417.71 | 5.5 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 85.34 | 92.53 | 437.5 | 3.9 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 999.22 | 1129.56 | 946.88 | 8.8 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 839.08 | 1010.67 | 872.92 | 6.0 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 52.85 | 58.56 | 414.58 | 4.1 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 19.31 | 21.08 | 15.62 | 4.9 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 19.19 | 20.34 | 16.67 | 5.0 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 31.71 | 33.56 | 19.79 | 3.3 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 32.08 | 35.17 | 18.75 | 3.5 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 30.1 | 34.04 | 18.75 | 2.5 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.07 | 11.7 | 7.29 | 1.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 31.34 | 43.15 | 19.79 | 2.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 30.03 | 33.61 | 13.54 | 2.5 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 75.02 | 79.08 | 145.83 | 13.6 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 149.31 | 156.77 | 191.67 | 13.0 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 92.84 | 102.09 | 133.33 | 12.7 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 55.59 | 57.44 | 72.92 | 12.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 55.69 | 61.88 | 44.79 | 5.8 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 91.37 | 96.2 | 58.33 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 94.93 | 104.32 | 62.5 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 388.59 | 437.47 | 377.08 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 36.3 | 38.2 | 31.25 | 5.8 | 100% |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 123 | 131 | 1176.08 | 1218.64 | 1006.7 | 45.9 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 1199.32 | 1218.64 | 997.77 | 46.2 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 449 | 453 | 1086.1 | 1245.51 | 962.05 | 46.0 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 135 | 141 | 116.58 | 122.0 | 113.84 | 3.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 218 | 222 | 154.66 | 164.22 | 154.02 | 4.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 97.37 | 103.0 | 93.75 | 3.2 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 662.26 | 741.4 | 1390.62 | 229.6 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 677.93 | 728.27 | 1477.68 | 229.2 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 657.75 | 675.16 | 1357.14 | 228.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 283.28 | 285.51 | 334.82 | 87.4 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 323.91 | 327.24 | 305.8 | 87.7 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 166 | 168 | 262.85 | 283.46 | 328.12 | 87.1 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 154 | 161 | 749.69 | 766.73 | 5754.46 | 139.5 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 52 | 57 | 805.95 | 814.42 | 5808.04 | 139.6 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 721 | 724 | 726.4 | 775.12 | 5562.5 | 140.3 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 162 | 168 | 1663.79 | 1783.67 | 18622.77 | 118.7 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 546 | 550 | 1718.21 | 1732.91 | 18680.8 | 118.2 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 1732.1 | 1756.18 | 18343.75 | 118.4 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,705 | 1,708 | 1401.77 | 1478.39 | 18169.64 | 118.1 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 558 | 560 | 1654.12 | 1721.68 | 18747.77 | 118.4 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 143 | 185 | 1098.99 | 1118.24 | 3643.75 | 135.4 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 184 | 297 | 1391.77 | 1402.4 | 4250.0 | 155.0 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 184 | 303 | 1300.33 | 1319.13 | 3934.38 | 154.9 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 962.07 | 992.74 | 3453.12 | 128.2 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1186.45 | 1204.69 | 3521.88 | 125.1 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1286.86 | 1314.47 | 3915.62 | 134.3 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1172.16 | 1207.01 | 3800.0 | 132.3 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 135.42 | 136.49 | 68.75 | 3.5 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 928.27 | 950.4 | 3653.12 | 166.4 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 1197.91 | 1211.84 | 4121.88 | 154.5 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 1180.72 | 1214.2 | 3893.75 | 154.9 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 956.22 | 992.99 | 3640.62 | 166.2 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1225.35 | 1254.41 | 4018.75 | 154.3 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1139.86 | 1190.44 | 4212.5 | 153.1 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 970.86 | 991.42 | 3681.25 | 168.3 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1287.59 | 1292.63 | 4021.87 | 153.7 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1210.58 | 1255.99 | 3650.0 | 154.6 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 20.57 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 24.07 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 18.67 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 25.57 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 41.6 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 48.8 | — | — | — | Reported |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 5.8 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 5.0 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 7.9 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 25.1 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 43.0 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 5.1 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 80.09 | 84.17 | 32.28 | 4.4 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 80.31 | 82.52 | 32.1 | 4.4 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 198.71 | 206.43 | 171.6 | 14.4 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 363.41 | 370.39 | 341.58 | 39.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 10.39 | 11.15 | 4.11 | 4.9 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 33.78 | 35.45 | 30.29 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 23.97 | 26.66 | 21.18 | 14.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 10.64 | 11.64 | 4.42 | 4.8 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 26.02 | 28.43 | 22.88 | 14.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 39.64 | 43.68 | 36.99 | 18.4 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 24.78 | 26.48 | 21.48 | 14.2 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 76 | 82 | 11.3 | 12.57 | 8.04 | 4.0 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 68 | 85 | 52.14 | 54.25 | 47.74 | 2.2 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 25.12 | 32.95 | 15.66 | 4.1 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 57.24 | 60.21 | 54.65 | 2.4 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 56 | 65 | 7.4 | 27.32 | 3.86 | 4.1 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 79.22 | 81.98 | 55.22 | 24.2 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 66.08 | 76.44 | 53.82 | 43.7 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 773.84 | 778.22 | 10.09 | 4.1 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1074.98 | 1081.97 | 47.68 | 4.6 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 767.4 | 773.89 | 110.03 | 4.6 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 890.44 | 894.64 | 67.66 | 26.3 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 800.22 | 812.05 | 70.87 | 26.3 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 160 | 202 | 734.65 | 735.25 | 1384.59 | 202.6 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1908.09 | 1994.36 | 2630.01 | 196.0 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 477.28 | 491.5 | 1218.83 | 200.2 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1078.57 | 1080.29 | 1555.51 | 189.7 | 100% |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 9.64 | 11.16 | 23.14 | 7.2 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 9.9 | 11.0 | 23.95 | 7.2 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 10.57 | 11.63 | 19.64 | 6.5 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 10.97 | 12.15 | 27.65 | 9.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 10.83 | 11.91 | 8.6 | 1.7 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 10.27 | 11.29 | 8.07 | 1.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 10.4 | 11.18 | 8.09 | 8.6 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 10.55 | 11.8 | 8.16 | 8.6 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 3.88 | 4.46 | 1.74 | 1.4 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 4.78 | 5.15 | 2.66 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 5.78 | 6.4 | 3.81 | 5.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 10.61 | 11.72 | 8.09 | 8.4 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 8.02 | 9.24 | 4.0 | 1.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 23.55 | 26.24 | 20.93 | 14.4 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 5.9 | 6.65 | 3.31 | 4.2 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 3.81 | 4.36 | 1.76 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.05 | 5.47 | 3.16 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 24.62 | 27.29 | 22.09 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.09 | 45.78 | 41.97 | 39.9 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 6.35 | 6.81 | 3.58 | 4.2 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 25.88 | 28.44 | 22.81 | 14.6 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 45.11 | 47.17 | 42.84 | 40.0 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 12.59 | 13.45 | 8.53 | 5.2 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 26.08 | 27.71 | 23.17 | 14.8 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 43.37 | 45.14 | 40.76 | 37.9 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 6.19 | 6.76 | 3.5 | 4.9 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 7.02 | 8.38 | 3.21 | 2.9 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 27.03 | 29.04 | 23.69 | 15.5 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 6.52 | 7.0 | 3.68 | 5.0 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 13.52 | 15.52 | 6.36 | 3.0 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 27.3 | 29.45 | 24.12 | 15.6 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 24.21 | 25.24 | 30.03 | 7.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 35.48 | 37.73 | 32.28 | 15.0 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 23.51 | 25.43 | 22.16 | 2.4 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 25.28 | 27.41 | 38.21 | 6.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 14.9 | 15.5 | 18.5 | 8.5 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 9.77 | 11.92 | 7.71 | 8.3 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 10.2 | 11.77 | 7.99 | 8.4 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 159 | 167 | 29.79 | 33.17 | 26.2 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 24.36 | 25.64 | 21.1 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 28.18 | 29.99 | 26.22 | 14.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 27.89 | 29.89 | 26.24 | 14.3 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 158 | 166 | 31.05 | 34.31 | 26.27 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 24.05 | 26.49 | 20.86 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 27.88 | 29.34 | 25.88 | 14.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 27.56 | 29.49 | 26.0 | 14.4 | Partial: 86% |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 45.28 | 46.82 | 433.55 | 9.6 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 43.5 | 44.86 | 423.72 | 9.2 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 42.77 | 43.91 | 375.15 | 6.8 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 46.52 | 47.8 | 454.53 | 40.9 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 423.97 | 469.31 | 430.55 | 1.8 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 413.52 | 424.48 | 411.86 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 12.62 | 13.86 | 10.14 | 9.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.98 | 13.73 | 10.13 | 9.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 4.48 | 5.07 | 1.84 | 1.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 7.91 | 8.69 | 5.67 | 1.6 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 6.52 | 7.19 | 3.98 | 5.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 12.97 | 13.66 | 10.07 | 8.9 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 9.6 | 10.82 | 4.95 | 1.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 24.2 | 26.48 | 21.46 | 15.2 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.26 | 6.93 | 3.37 | 4.1 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 4.02 | 4.8 | 1.74 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.34 | 6.24 | 3.24 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 25.32 | 27.44 | 22.15 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 45.18 | 46.45 | 42.35 | 39.8 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 8.25 | 9.08 | 5.38 | 6.5 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 26.89 | 29.35 | 23.92 | 15.7 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 46.37 | 48.76 | 44.18 | 41.1 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 18.46 | 20.3 | 13.29 | 9.3 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 33.35 | 35.66 | 29.96 | 16.1 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 50.64 | 52.57 | 48.37 | 42.5 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 6.27 | 6.87 | 3.45 | 5.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 6.85 | 7.73 | 3.06 | 3.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 25.88 | 28.52 | 23.07 | 15.6 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 11.16 | 11.38 | 8.0 | 7.3 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 25.9 | 27.02 | 18.01 | 11.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 32.37 | 33.05 | 28.53 | 18.0 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 234.94 | 241.14 | 535.29 | 13.4 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 188.64 | 194.23 | 188.02 | 15.2 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 290.08 | 293.79 | 290.08 | 2.4 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 232.15 | 241.76 | 678.52 | 6.8 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 40.77 | 42.37 | 80.29 | 9.8 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 32.13 | 33.98 | 47.11 | 9.6 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 31.9 | 33.91 | 46.82 | 9.7 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 169 | 177 | 34.92 | 37.36 | 30.04 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 26.58 | 28.05 | 22.6 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 32.85 | 35.75 | 32.62 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 31.97 | 33.94 | 31.45 | 14.4 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 171 | 179 | 34.87 | 37.32 | 29.77 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 27.11 | 29.0 | 22.98 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 33.32 | 34.81 | 32.51 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 32.41 | 34.34 | 32.12 | 14.4 | Partial: 86% |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 10.0 | 11.73 | 23.73 | 7.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 10.19 | 11.8 | 24.87 | 7.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 17.22 | 18.18 | 26.36 | 12.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 30.76 | 32.9 | 27.66 | 13.2 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 26.19 | 27.73 | 23.41 | 12.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 10.71 | 12.96 | 20.57 | 6.5 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 10.84 | 11.4 | 8.16 | 8.6 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 10.83 | 11.76 | 8.22 | 8.6 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 9.78 | 11.07 | 6.99 | 12.2 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.69 | 10.91 | 6.92 | 12.3 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 8.68 | 9.67 | 6.05 | 10.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.75 | 6.88 | 3.25 | 4.2 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.39 | 9.75 | 5.99 | 11.0 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.4 | 8.95 | 5.88 | 11.0 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 15.76 | 17.38 | 19.35 | 8.4 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 24.04 | 27.21 | 20.52 | 11.8 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 23.62 | 27.26 | 20.5 | 11.2 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 10.09 | 11.41 | 7.54 | 8.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 158 | 166 | 30.96 | 35.34 | 26.55 | 14.3 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 33.03 | 36.02 | 28.76 | 14.3 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 32.93 | 35.35 | 29.91 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 120 | 127 | 45.14 | 47.88 | 40.88 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 24.82 | 27.22 | 21.64 | 14.3 | 100% |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 44.69 | 47.48 | 434.34 | 9.7 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 43.77 | 44.61 | 443.84 | 9.1 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 55.0 | 56.13 | 392.61 | 13.8 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 152.94 | 156.04 | 164.8 | 18.0 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 125.76 | 128.44 | 124.2 | 13.5 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 43.32 | 43.8 | 377.2 | 6.7 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 12.49 | 13.25 | 9.97 | 9.0 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.7 | 13.66 | 10.18 | 9.0 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 9.73 | 11.06 | 7.01 | 12.8 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 10.11 | 10.63 | 7.19 | 13.1 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.74 | 9.67 | 6.05 | 11.1 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.92 | 6.49 | 3.27 | 4.2 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.27 | 9.67 | 5.99 | 11.0 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.25 | 9.75 | 6.02 | 11.0 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 26.83 | 28.13 | 64.27 | 9.8 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 36.96 | 39.53 | 71.88 | 12.1 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 48.61 | 51.61 | 84.56 | 11.2 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 15.84 | 17.22 | 32.8 | 9.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 167 | 175 | 33.51 | 35.69 | 29.48 | 14.4 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 35.3 | 38.54 | 31.73 | 14.5 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 39.73 | 42.42 | 39.81 | 14.4 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 130 | 137 | 243.6 | 248.82 | 239.5 | 14.5 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 26.2 | 27.62 | 22.69 | 14.4 | 100% |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 138 | 146 | 326.35 | 327.8 | 317.95 | 49.6 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 308.09 | 313.98 | 305.05 | 48.9 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 418 | 422 | 314.78 | 318.78 | 310.2 | 49.5 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 151 | 157 | 39.54 | 41.14 | 36.79 | 20.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 216 | 220 | 40.78 | 45.5 | 41.57 | 20.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,036 | 3,038 | 32.45 | 33.35 | 31.12 | 20.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 425.55 | 431.15 | 907.81 | 206.4 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 428.55 | 433.19 | 912.01 | 207.0 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 422.37 | 425.98 | 898.16 | 207.7 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 152.31 | 154.84 | 186.95 | 82.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 108 | 113 | 156.83 | 158.21 | 190.18 | 80.7 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 208 | 210 | 146.88 | 148.5 | 182.11 | 80.9 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 169 | 176 | 607.87 | 697.43 | 4625.73 | 107.3 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 69 | 74 | 606.93 | 674.81 | 4477.81 | 106.4 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 742 | 745 | 629.4 | 649.27 | 4537.15 | 107.2 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 176 | 182 | 970.97 | 989.8 | 6737.4 | 90.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 944.05 | 975.23 | 6790.01 | 90.7 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 107 | 112 | 954.39 | 962.66 | 6701.26 | 90.8 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,701 | 1,704 | 833.27 | 884.98 | 6601.2 | 91.0 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 932.57 | 967.36 | 6638.66 | 91.0 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 158 | 200 | 729.82 | 732.44 | 1374.5 | 202.9 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 244 | 357 | 971.28 | 974.6 | 1638.82 | 205.6 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 244 | 363 | 946.89 | 948.82 | 1591.03 | 203.8 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 466.29 | 477.18 | 1192.39 | 200.1 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 520.15 | 556.92 | 1287.07 | 198.9 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 680.93 | 685.98 | 1548.02 | 202.8 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 663.9 | 670.4 | 1459.96 | 202.8 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 114.29 | 115.12 | 12.42 | 10.6 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 484.89 | 489.71 | 1205.03 | 203.1 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 158 | 190 | 691.96 | 704.41 | 1650.98 | 205.5 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 159 | 193 | 673.68 | 675.78 | 1535.19 | 203.8 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 516.82 | 520.74 | 1324.55 | 203.3 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 676.41 | 677.94 | 1668.41 | 205.3 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 647.38 | 654.6 | 1537.3 | 204.2 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 533.01 | 556.74 | 1495.95 | 203.5 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 736.6 | 745.89 | 1864.37 | 205.6 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 653.66 | 659.63 | 1583.17 | 205.2 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 7.98 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 8.61 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 7.24 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 8.45 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 70.53 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 82.08 | — | — | — | Reported |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.4 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 1.0 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 1.1 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 8.2 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 18.7 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 1.3 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 62.37 | 65.97 | 16.71 | 7.1 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 60.56 | 68.13 | 16.34 | 7.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 64.73 | 71.04 | 64.07 | 8.3 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 168.84 | 178.07 | 170.99 | 44.5 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 8.05 | 8.42 | 2.28 | 7.3 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 21.64 | 23.93 | 21.7 | 11.2 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 12.56 | 15.03 | 12.46 | 9.8 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 8.37 | 9.04 | 2.31 | 7.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 17.51 | 18.65 | 17.27 | 11.2 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 26.93 | 29.81 | 27.01 | 13.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 12.49 | 13.56 | 12.34 | 9.8 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 67 | 73 | 7.11 | 7.94 | 7.1 | 6.1 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 54 | 71 | 6.41 | 6.97 | 6.22 | 3.3 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 28.27 | 28.63 | 17.61 | 6.3 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 33.91 | 45.9 | 7.95 | 3.2 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 33 | 42 | 10.96 | 11.04 | 1.94 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 32.47 | 35.09 | 32.89 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 29.26 | 31.11 | 29.94 | — | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 730.42 | 730.85 | 5.15 | 6.3 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1023.06 | 1024.6 | 16.62 | 11.9 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 759.04 | 760.22 | 42.83 | 12.1 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 843.77 | 844.86 | 41.94 | 22.2 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 743.17 | 745.21 | 41.99 | 22.2 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 137 | 179 | 455.71 | 465.24 | 1418.0 | 220.1 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1227.13 | 1231.0 | 3775.97 | 220.5 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 339.31 | 343.96 | 1038.0 | 213.1 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 657.63 | 660.83 | 1388.25 | 213.8 | 100% |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 5.16 | 6.1 | 7.49 | 7.7 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 5.61 | 6.16 | 7.68 | 7.9 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 5.65 | 6.15 | 11.8 | 5.3 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 15.05 | 15.64 | 29.24 | 6.1 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 4.25 | 4.68 | 3.13 | 2.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 3.84 | 4.22 | 2.68 | 2.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 6.59 | 6.92 | 6.45 | 10.1 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 6.56 | 7.75 | 6.59 | 10.0 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 1.92 | 2.06 | 0.74 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.34 | 2.6 | 1.21 | 2.2 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.14 | 2.61 | 2.11 | 4.6 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 6.36 | 7.18 | 6.4 | 9.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 3.22 | 3.38 | 1.71 | 1.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 11.89 | 13.09 | 11.78 | 9.6 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.82 | 2.14 | 1.64 | 6.5 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 1.82 | 1.95 | 0.67 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.93 | 2.11 | 1.29 | 3.3 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 13.09 | 15.0 | 13.32 | 10.0 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 20.55 | 22.13 | 20.75 | 44.5 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.87 | 2.3 | 1.76 | 6.2 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 14.22 | 15.72 | 13.92 | 9.8 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 21.06 | 23.74 | 22.11 | 46.2 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 15.72 | 16.59 | 6.56 | 7.0 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 14.69 | 17.5 | 14.86 | 10.1 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 19.39 | 20.3 | 19.66 | 42.6 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 1.92 | 2.36 | 1.82 | 7.5 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.67 | 1.92 | 1.54 | 4.2 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 11.99 | 14.09 | 11.91 | 11.1 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 1.97 | 2.36 | 1.77 | 7.5 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 3.16 | 3.86 | 2.85 | 4.3 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 11.17 | 12.19 | 10.97 | 11.1 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 22.39 | 23.89 | 16.06 | 8.8 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 20.28 | 22.21 | 20.22 | 10.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 9.21 | 10.34 | 6.83 | 3.3 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 12.11 | 13.03 | 17.78 | 5.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 5.25 | 5.48 | 5.95 | 6.5 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 2.68 | 3.02 | 2.59 | 4.7 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 2.95 | 3.23 | 2.82 | 4.7 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 135 | 143 | 12.45 | 14.38 | 12.12 | 8.2 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 7.92 | 9.03 | 7.78 | 8.2 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 9.98 | 10.96 | 9.19 | 8.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 9.56 | 10.71 | 9.48 | 8.1 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 133 | 141 | 12.26 | 12.52 | 11.41 | 8.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 8.29 | 9.08 | 8.13 | 8.1 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 9.6 | 10.46 | 8.46 | 8.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 9.5 | 10.21 | 8.53 | 8.1 | Partial: 86% |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 12.89 | 13.75 | 57.27 | 9.7 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 10.94 | 11.77 | 54.8 | 8.7 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 22.01 | 23.91 | 82.32 | 7.7 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 200.78 | 211.15 | 412.32 | 36.3 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 55.8 | 58.49 | 54.71 | 2.4 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 51.14 | 54.17 | 50.45 | 2.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 8.62 | 10.04 | 8.73 | 9.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 8.56 | 9.41 | 8.45 | 10.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.25 | 2.54 | 0.94 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 2.94 | 3.49 | 1.94 | 2.2 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.35 | 2.64 | 2.22 | 4.6 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 8.29 | 8.8 | 8.04 | 9.8 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 3.46 | 4.05 | 1.93 | 2.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 13.17 | 14.49 | 13.14 | 10.1 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.78 | 2.0 | 1.6 | 6.3 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 1.85 | 2.05 | 0.68 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.92 | 2.16 | 1.26 | 3.3 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 12.96 | 15.04 | 13.2 | 10.1 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 19.79 | 20.84 | 20.11 | 44.5 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.29 | 4.96 | 4.16 | 7.8 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 15.98 | 19.85 | 15.88 | 11.2 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 25.82 | 28.11 | 26.35 | 47.5 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 14.31 | 26.68 | 17.56 | 13.0 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 22.65 | 26.73 | 23.08 | 11.2 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 33.71 | 36.08 | 33.33 | 47.0 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 1.97 | 2.12 | 1.75 | 7.5 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.67 | 1.81 | 1.52 | 4.2 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 11.41 | 12.23 | 11.27 | 11.0 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 8.05 | 8.61 | 7.84 | 9.3 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 13.92 | 15.14 | 13.6 | 6.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 17.59 | 19.14 | 17.25 | 12.6 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 63.7 | 65.0 | 167.93 | 13.0 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 112.61 | 162.29 | 125.64 | 10.6 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 101.02 | 102.89 | 100.14 | 3.3 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 96.84 | 106.19 | 175.63 | 7.7 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 21.06 | 22.6 | 27.82 | 6.5 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 17.4 | 18.38 | 17.81 | 5.5 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 19.42 | 20.67 | 20.86 | 5.6 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 145 | 153 | 15.08 | 16.16 | 14.33 | 8.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 10.15 | 11.03 | 9.97 | 8.1 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 11.87 | 12.8 | 10.83 | 8.0 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 11.13 | 11.63 | 10.52 | 8.1 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 150 | 158 | 15.21 | 16.86 | 14.82 | 8.2 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 9.59 | 11.05 | 9.6 | 8.1 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 10.94 | 12.63 | 9.81 | 8.0 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 11.35 | 13.48 | 10.74 | 8.1 | Partial: 86% |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 5.78 | 6.65 | 8.39 | 7.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 5.7 | 6.32 | 8.2 | 7.9 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 15.09 | 17.02 | 16.79 | 10.3 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 49.24 | 54.1 | 15.49 | 11.3 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 16.18 | 17.15 | 9.62 | 10.7 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 6.13 | 6.52 | 12.45 | 5.1 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 7.27 | 8.62 | 7.27 | 9.7 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 7.17 | 8.42 | 7.19 | 9.7 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 9.95 | 11.54 | 4.9 | 10.2 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.96 | 10.76 | 4.81 | 10.5 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 9.35 | 10.04 | 3.78 | 8.8 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.68 | 2.09 | 1.46 | 6.5 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.51 | 8.93 | 3.57 | 9.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.29 | 8.61 | 3.46 | 9.4 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 89 | 92 | 5.32 | 5.97 | 6.05 | 6.7 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 13.72 | 15.0 | 6.16 | 10.0 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 13.34 | 14.47 | 5.78 | 9.4 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 2.66 | 3.11 | 2.44 | 4.7 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 134 | 142 | 11.43 | 12.5 | 10.94 | 8.0 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 22.15 | 118.42 | 13.57 | 10.7 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 22.42 | 109.48 | 15.3 | 11.1 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 111 | 118 | 26.66 | 84.21 | 19.78 | 10.7 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 8.1 | 8.76 | 7.86 | 8.0 | 100% |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 11.87 | 12.67 | 53.73 | 8.6 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 10.64 | 11.46 | 53.43 | 8.5 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 41.54 | 43.87 | 92.89 | 11.9 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 120.8 | 127.45 | 91.68 | 17.5 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 80.4 | 82.86 | 69.89 | 12.0 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 19.73 | 21.28 | 81.25 | 7.7 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 8.62 | 11.83 | 8.8 | 10.2 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 8.49 | 10.92 | 8.48 | 9.8 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 9.59 | 11.62 | 4.96 | 10.8 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 10.03 | 10.85 | 5.37 | 11.5 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.22 | 9.23 | 3.55 | 9.0 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.65 | 1.88 | 1.52 | 6.5 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 7.8 | 8.23 | 3.16 | 9.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.54 | 8.1 | 3.18 | 9.4 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 11.88 | 12.23 | 18.34 | 6.6 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 27.75 | 29.64 | 22.35 | 10.4 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 25.92 | 26.87 | 20.36 | 9.2 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 8.55 | 9.59 | 7.82 | 5.5 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 15.33 | 16.64 | 15.02 | 8.3 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 24.64 | 27.98 | 18.57 | 12.2 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 30.71 | 33.35 | 27.53 | 12.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 175.81 | 196.03 | 171.24 | 12.0 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 10.49 | 11.75 | 10.35 | 8.2 | 100% |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 113 | 121 | 267.8 | 296.43 | 277.97 | 37.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 297.39 | 302.13 | 289.47 | 36.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 388 | 392 | 286.18 | 300.13 | 287.54 | 37.1 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 126 | 132 | 36.92 | 38.57 | 48.87 | 18.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 213 | 217 | 50.62 | 51.5 | 52.63 | 18.0 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,994 | 2,996 | 37.15 | 37.67 | 36.28 | 18.2 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 658.65 | 669.03 | 1260.74 | 248.7 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 670.06 | 688.71 | 1251.51 | 246.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 635.83 | 674.81 | 1222.55 | 250.4 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 159.08 | 162.45 | 200.12 | 86.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 114 | 119 | 163.04 | 172.64 | 197.37 | 86.1 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 121 | 123 | 159.87 | 160.31 | 197.67 | 86.5 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 145 | 152 | 446.33 | 457.55 | 3694.98 | 130.0 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 40 | 45 | 470.59 | 491.35 | 3753.63 | 129.0 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 709 | 712 | 454.39 | 465.09 | 3681.8 | 130.0 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 153 | 159 | 794.77 | 804.88 | 12082.56 | 97.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 776.17 | 794.76 | 12139.91 | 97.5 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 104 | 109 | 780.17 | 822.56 | 12081.88 | 97.7 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,305 | 1,308 | 702.07 | 707.73 | 12138.62 | 97.5 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 780.2 | 844.37 | 12698.8 | 97.5 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 131 | 173 | 458.33 | 468.73 | 1450.0 | 216.9 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 136 | 249 | 997.94 | 1008.39 | 2059.83 | 219.3 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 136 | 255 | 633.05 | 634.01 | 1484.6 | 220.0 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 336.28 | 345.18 | 1048.0 | 213.8 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 359.81 | 367.64 | 1190.28 | 217.5 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 645.87 | 648.11 | 1615.24 | 219.5 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 504.52 | 505.98 | 1127.07 | 214.0 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 133.72 | 135.33 | 41.64 | 51.6 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 330.53 | 334.89 | 982.0 | 213.9 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 156 | 188 | 595.48 | 597.0 | 1507.65 | 219.2 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 496.4 | 496.55 | 1166.79 | 214.3 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 347.43 | 350.77 | 1072.0 | 213.7 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 598.52 | 604.52 | 1498.16 | 215.2 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 519.02 | 520.13 | 1250.0 | 214.5 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 428.46 | 454.49 | 1244.0 | 213.9 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 754.64 | 772.54 | 1590.73 | 220.1 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 629.56 | 646.75 | 1356.45 | 216.1 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 30.27 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 12.59 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 29.73 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 13.67 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 64.42 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 60.58 | — | — | — | Reported |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 7 | 19 | 18.16 | 19.65 | 7.03 | 1.0 | 1/1 files |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 54.16 | 56.51 | 47.66 | 47.7 | 0/1 files |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 458 | 470 | 17.46 | 18.33 | 14.84 | 4.7 | 100% |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 29.48 | 31.9 | 23.44 | 4.7 | 100% |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 10 | 24 | 118.6 | 127.24 | 145.31 | 2.4 | 200/200 files |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 407.95 | 457.04 | 235.94 | 5.1 | 200/200 files |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1057.06 | 1547.62 | 3707.81 | 136.8 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 243 | 387 | 2277.61 | 2738.88 | 4112.5 | 153.5 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 829.1 | 881.23 | 3525.0 | 123.6 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 377 | 464 | 3111.98 | 3164.58 | 4520.31 | 128.5 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 814.29 | 872.88 | 3264.06 | 126.2 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 290 | 376 | 2316.49 | 2385.18 | 4596.88 | 152.2 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 859.77 | 925.01 | 3400.0 | 155.9 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 284 | 371 | 2387.4 | 2625.36 | 4745.31 | 152.3 | 100% |

## macOS · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 730.28 | 748.88 | 1425.78 | 202.6 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 242 | 386 | 2402.08 | 2424.88 | 2191.51 | 192.9 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 468.79 | 487.16 | 1219.42 | 200.0 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 375 | 462 | 2813.25 | 2833.23 | 2518.56 | 192.9 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 483.27 | 520.68 | 1284.3 | 203.7 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 289 | 375 | 2094.0 | 2113.44 | 2283.85 | 196.1 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 472.14 | 497.9 | 1207.25 | 203.4 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 283 | 370 | 2115.56 | 2138.3 | 2304.64 | 196.5 | 100% |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| What changed? (60 modified files) | bykit diff | 3 | 681 | 684 | 13.6 | 14.41 | 21.31 | 6.6 | 100% |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 9.15 | 9.91 | 10.59 | 5.6 | 100% |
| What changed? (60 modified files) | tokf run git diff --stat | 7 | 968 | 975 | 30.21 | 31.84 | 14.91 | 13.3 | 100% |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 42.71 | 44.44 | 25.17 | 10.3 | 100% |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 111 | 122 | 266.98 | 287.75 | 272.04 | 37.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 392 | 400 | 290.31 | 303.33 | 290.65 | 37.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 209 | 219 | 337.31 | 340.25 | 301.88 | 37.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 191 | 200 | 308.27 | 316.2 | 283.38 | 36.3 | 100% |
