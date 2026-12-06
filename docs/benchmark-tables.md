# Bykit benchmark tables

Windows 11 x64, macOS 27.0.1 (Apple M5 Pro) and Linux (Debian trixie in Docker on WSL2) · 2026-12-06 · 693 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Times are milliseconds. CPU ms is the user + kernel time of the whole process tree a call started; Peak MB is the largest peak memory of one of its processes (private commit on Windows, resident set on Linux and macOS). Token counts include the command and its output. Blank measurements mean the harness did not report that value. Compare arms within the same workload, scale and suite.

## Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 14.4 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 10.3 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 34.0 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 40.6 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 47.7 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 24.9 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 238.0 | — | — | — | Reported |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 178.41 | 187.71 | 103.91 | 1.3 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 183.49 | 198.96 | 95.31 | 1.3 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 331.9 | 376.31 | 257.81 | 5.9 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 427.1 | 462.66 | 373.44 | 19.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 22.54 | 24.02 | 12.5 | 1.3 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 86.63 | 98.05 | 66.41 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 59.24 | 67.81 | 44.53 | 6.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 22.79 | 26.21 | 14.06 | 1.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 84.64 | 97.51 | 65.62 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 106.04 | 120.02 | 75.78 | 9.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 61.25 | 69.49 | 42.97 | 6.2 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 32.97 | 35.34 | 35.94 | 2.4 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 41 | 90 | 1269.39 | 1293.83 | 809.38 | 103.1 | PID found |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 60.41 | 65.37 | 51.56 | 6.8 | PID found |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 29 | 37 | 185.34 | 195.96 | 74.22 | 2.4 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1381.72 | 1406.44 | 835.94 | 102.9 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 39 | 48 | 49.85 | 67.34 | 14.06 | 1.3 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 221.02 | 233.16 | 159.38 | 14.0 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 92.65 | 113.37 | 64.06 | 52.8 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 1128.05 | 1133.73 | 10.94 | 1.3 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1228.25 | 1232.42 | 185.94 | 6.2 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 936.74 | 958.66 | 356.25 | 6.2 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1369.2 | 1375.96 | 118.75 | 12.7 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1271.91 | 1276.14 | 110.94 | 12.6 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 143 | 185 | 1005.0 | 1023.66 | 3787.5 | 133.9 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2434.67 | 2516.97 | 4787.5 | 155.7 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 702.69 | 705.11 | 3409.38 | 111.0 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1209.79 | 1221.41 | 3053.12 | 114.1 | 100% |
| Floor: process startup alone | bykit --version | — | — | — | 5.3 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 4.6 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 8.0 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 23.9 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 42.2 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 4.5 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 80.71 | 86.44 | 32.95 | 5.0 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 79.45 | 86.85 | 31.63 | 5.1 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 191.07 | 197.27 | 165.74 | 14.4 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 352.41 | 361.62 | 334.31 | 39.0 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 10.36 | 10.97 | 4.18 | 5.5 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 32.17 | 34.96 | 29.68 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 23.23 | 25.42 | 20.64 | 14.2 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 10.3 | 11.09 | 4.29 | 5.4 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 26.3 | 28.15 | 22.88 | 14.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 38.67 | 42.19 | 36.28 | 18.4 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 23.26 | 25.75 | 20.64 | 14.2 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 77 | 83 | 44.04 | 47.86 | 34.69 | 4.7 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 66 | 83 | 33.72 | 34.38 | 29.24 | 2.1 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 94 | 102 | 103.34 | 105.83 | 86.77 | 4.8 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 39.0 | 39.85 | 36.25 | 2.4 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 56 | 65 | 6.91 | 7.13 | 4.0 | 4.7 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 79.3 | 80.51 | 55.23 | 24.3 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 64.86 | 75.2 | 52.52 | 43.6 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 836.15 | 839.98 | 6.58 | 4.6 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1070.66 | 1075.83 | 46.86 | 4.5 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 763.84 | 768.44 | 107.1 | 4.6 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 887.05 | 892.94 | 66.42 | 26.5 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 797.68 | 803.35 | 68.69 | 26.4 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 160 | 202 | 714.88 | 720.19 | 661.89 | 202.8 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1663.79 | 1673.2 | 2611.92 | 194.5 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 465.66 | 474.97 | 595.56 | 200.5 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1049.88 | 1061.17 | 1492.9 | 190.0 | 100% |
| Floor: process startup alone | bykit --version | — | — | — | 2.3 | — | — | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 1.2 | — | — | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 1.3 | — | — | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 9.7 | — | — | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 21.5 | — | — | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 1.6 | — | — | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 75.75 | 86.2 | 24.96 | 7.3 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 74.06 | 84.06 | 24.73 | 7.4 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 84.01 | 94.18 | 79.7 | 8.3 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 210.78 | 226.21 | 211.19 | 44.5 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 9.62 | 10.55 | 3.42 | 7.7 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 27.44 | 34.51 | 28.27 | 11.4 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 16.69 | 19.16 | 15.92 | 9.9 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 9.92 | 11.53 | 3.33 | 7.5 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 21.9 | 26.07 | 22.03 | 11.2 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 34.73 | 39.5 | 34.68 | 13.3 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 15.14 | 20.76 | 16.1 | 9.9 | 100% (no damage) |
| Who is listening on a busy port? | bykit port | 6 | 68 | 74 | 8.46 | 9.23 | 8.08 | 6.7 | PID found |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 6.86 | 7.42 | 6.63 | 3.4 | PID found |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 85 | 93 | 125.94 | 126.8 | 22.73 | 6.9 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 37.21 | 42.31 | 8.92 | 3.2 | freed 9/9 |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 31 | 40 | 11.15 | 11.36 | 2.46 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 37.48 | 39.81 | 36.98 | — | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 33.35 | 36.44 | 34.12 | — | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 805.51 | 806.33 | 3.67 | 6.7 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1027.5 | 1029.41 | 21.21 | 12.1 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 768.13 | 776.48 | 52.55 | 12.1 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 851.1 | 856.76 | 49.93 | 22.2 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 751.19 | 755.77 | 50.52 | 22.2 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 134 | 176 | 648.63 | 649.44 | 801.27 | 216.9 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1542.23 | 1558.82 | 2243.48 | 217.2 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 400.98 | 771.88 | 651.16 | 210.2 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 880.49 | 911.37 | 1214.98 | 211.3 | 100% |

## Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 25.22 | 28.22 | 38.28 | 3.8 | Partial: 76% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 24.8 | 29.78 | 56.25 | 3.8 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 2,026 | 2,031 | 21.42 | 23.91 | 54.69 | 3.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 45.25 | 52.01 | 100.78 | 4.8 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 55.57 | 68.64 | 48.44 | 6.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 52.78 | 70.55 | 42.97 | 6.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 769 | 778 | 21.4 | 23.43 | 16.41 | 4.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 775 | 786 | 21.68 | 23.75 | 19.53 | 4.7 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 18.4 | 21.18 | 13.28 | 5.8 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 19.0 | 20.76 | 10.94 | 5.9 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 12.99 | 14.62 | 7.03 | 1.2 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 22.21 | 23.4 | 17.97 | 4.7 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 38.73 | 43.81 | 28.91 | 5.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 528 | 588 | 60.54 | 66.07 | 52.34 | 6.2 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 13.83 | 16.32 | 7.81 | 1.3 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 19.82 | 26.95 | 14.84 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 14.01 | 15.58 | 10.94 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 65.24 | 72.6 | 45.31 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 54.73 | 63.49 | 49.22 | 19.1 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 13.75 | 17.67 | 7.81 | 1.3 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 61.54 | 73.43 | 44.53 | 7.3 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 55.82 | 64.24 | 48.44 | 19.5 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 93.4 | 111.91 | 44.53 | 1.9 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 132.83 | 161.22 | 61.72 | 7.5 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 108.37 | 120.57 | 59.38 | 18.3 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 14.88 | 17.53 | 7.81 | 1.3 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 17.78 | 21.36 | 14.06 | 1.4 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 60.53 | 66.02 | 41.41 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 17.27 | 20.34 | 11.72 | 1.3 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 37.15 | 49.7 | 28.91 | 1.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 66.27 | 84.42 | 55.47 | 6.2 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 518 | 528 | 118.4 | 130.03 | 144.53 | 2.9 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 150.46 | 158.64 | 100.78 | 7.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 282.86 | 312.43 | 221.88 | 6.1 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 123.48 | 146.25 | 142.97 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 222.83 | 250.95 | 222.66 | 6.1 | all files identical |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 75.12 | 80.59 | 107.03 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 47.58 | 56.65 | 40.62 | 2.2 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 49.84 | 53.05 | 46.88 | 3.2 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 688 | 696 | 97.35 | 131.24 | 77.34 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 43.41 | 55.09 | 36.72 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 101.86 | 132.97 | 117.19 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 101.99 | 122.42 | 102.34 | 6.1 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 451 | 459 | 100.4 | 119.7 | 89.06 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 43.75 | 60.31 | 37.5 | 5.8 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 98.42 | 115.49 | 96.09 | 6.1 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 103.92 | 121.6 | 106.25 | 6.1 | Partial: 86% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 9.18 | 10.82 | 23.72 | 7.5 | Partial: 76% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 9.59 | 10.56 | 23.37 | 7.5 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 10.16 | 11.02 | 19.52 | 6.5 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 10.55 | 11.74 | 27.63 | 9.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 10.41 | 11.08 | 8.51 | 1.7 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 9.73 | 10.49 | 7.85 | 1.7 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 769 | 778 | 9.69 | 10.62 | 7.92 | 8.9 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 775 | 786 | 10.02 | 10.52 | 7.89 | 8.9 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 3.49 | 3.97 | 1.63 | 1.4 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 4.23 | 4.91 | 2.53 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 5.65 | 5.95 | 3.65 | 5.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 10.33 | 10.98 | 8.08 | 8.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 8.19 | 8.83 | 4.06 | 1.5 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 24.09 | 25.22 | 20.99 | 14.3 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 5.75 | 6.3 | 3.46 | 4.8 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 3.78 | 4.34 | 1.72 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.15 | 5.54 | 3.17 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 25.29 | 27.09 | 22.35 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.39 | 46.83 | 42.48 | 39.8 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 5.92 | 6.59 | 3.55 | 4.9 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 25.11 | 27.21 | 22.27 | 14.6 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 43.83 | 46.15 | 42.34 | 40.0 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 29.35 | 32.58 | 14.46 | 5.9 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 26.74 | 29.05 | 23.7 | 14.8 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 42.17 | 43.79 | 40.08 | 37.9 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 5.79 | 6.48 | 3.55 | 5.6 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 6.36 | 7.33 | 3.0 | 2.9 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 25.83 | 27.72 | 23.07 | 15.5 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 5.84 | 6.4 | 3.58 | 5.7 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 11.89 | 13.21 | 5.74 | 3.0 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 24.99 | 27.66 | 22.73 | 15.5 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 518 | 528 | 115.3 | 127.93 | 90.69 | 7.8 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 35.56 | 38.28 | 32.54 | 15.0 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 23.6 | 25.7 | 22.34 | 2.4 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 24.69 | 25.7 | 37.34 | 6.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 18.18 | 19.37 | 20.82 | 9.0 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 9.67 | 11.21 | 7.61 | 8.2 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 9.93 | 11.21 | 7.75 | 8.3 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 702 | 710 | 37.4 | 41.64 | 31.23 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 25.39 | 26.26 | 21.52 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 26.91 | 29.66 | 25.29 | 14.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 27.34 | 30.03 | 25.83 | 14.3 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 466 | 474 | 37.18 | 38.5 | 30.84 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 23.87 | 25.66 | 20.88 | 14.3 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 26.46 | 29.18 | 25.35 | 14.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 27.56 | 28.91 | 25.63 | 14.3 | Partial: 86% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 6.35 | 7.67 | 9.05 | 7.9 | Partial: 76% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 6.18 | 6.92 | 8.95 | 8.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 1,858 | 1,863 | 6.44 | 6.9 | 13.17 | 4.8 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 16.51 | 18.32 | 32.95 | 5.0 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 4.54 | 4.82 | 3.32 | 1.9 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 4.1 | 4.23 | 2.86 | 2.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 769 | 778 | 7.35 | 8.1 | 7.11 | 10.0 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 775 | 786 | 7.39 | 8.27 | 7.29 | 10.2 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 1.97 | 2.19 | 0.77 | 1.6 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.43 | 2.6 | 1.26 | 2.2 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.23 | 2.69 | 2.0 | 4.6 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 7.73 | 8.8 | 7.71 | 10.0 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 3.63 | 3.96 | 2.15 | 1.9 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 527 | 587 | 14.24 | 16.4 | 14.03 | 9.6 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 2.48 | 3.08 | 2.26 | 7.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 2.0 | 2.28 | 0.78 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.36 | 3.08 | 1.8 | 3.3 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 16.07 | 19.64 | 16.1 | 10.0 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 24.77 | 32.88 | 26.51 | 44.6 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 2.61 | 3.23 | 2.35 | 6.7 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 17.34 | 21.06 | 16.81 | 10.1 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 25.94 | 29.14 | 26.52 | 46.3 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 17.83 | 20.9 | 10.63 | 7.1 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 18.28 | 24.53 | 18.8 | 10.0 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 23.45 | 30.57 | 25.0 | 42.7 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 2.62 | 3.14 | 2.46 | 8.2 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 2.08 | 2.56 | 1.9 | 4.2 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 14.73 | 16.01 | 13.82 | 11.0 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 2.58 | 3.2 | 2.42 | 8.2 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 3.91 | 4.94 | 3.55 | 4.3 | 100% |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 14.31 | 17.6 | 14.2 | 11.0 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 518 | 528 | 75.72 | 85.26 | 40.32 | 8.0 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 25.29 | 31.83 | 26.18 | 10.5 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 10.6 | 14.61 | 9.58 | 3.2 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 15.19 | 17.52 | 22.52 | 4.8 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 8.86 | 10.92 | 11.14 | 7.0 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 3.89 | 4.91 | 3.62 | 4.8 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 3.96 | 5.53 | 3.79 | 4.8 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 679 | 687 | 26.54 | 29.83 | 22.6 | 11.2 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.56 | 13.8 | 10.38 | 8.1 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 12.72 | 15.5 | 11.09 | 8.2 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 12.45 | 15.71 | 11.98 | 8.1 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 441 | 449 | 21.45 | 24.89 | 20.5 | 11.5 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 9.14 | 10.78 | 9.34 | 8.1 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 10.84 | 13.27 | 10.17 | 7.9 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 10.2 | 12.71 | 9.58 | 8.2 | Partial: 86% |

## Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 65.2 | 71.84 | 500.78 | 5.5 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 63.52 | 72.58 | 486.72 | 5.6 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 41,732 | 41,737 | 61.55 | 76.75 | 485.94 | 3.9 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 100.03 | 125.69 | 864.84 | 36.0 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 648.5 | 729.47 | 584.38 | 6.1 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 549.0 | 614.54 | 546.09 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 1,164 | 1,173 | 23.71 | 26.44 | 17.97 | 5.0 | Partial: 18% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,435 | 4,446 | 23.64 | 27.66 | 21.09 | 5.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 21.08 | 24.16 | 11.72 | 5.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 19.48 | 22.38 | 10.94 | 6.1 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 13.71 | 16.67 | 9.38 | 1.3 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 24.12 | 30.39 | 18.75 | 5.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 40.55 | 46.39 | 28.12 | 6.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 562 | 622 | 61.63 | 67.12 | 52.34 | 7.6 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 12.41 | 14.06 | 7.81 | 1.3 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 19.19 | 21.12 | 19.53 | 5.8 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 13.82 | 15.67 | 6.25 | 1.6 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 65.1 | 73.64 | 48.44 | 6.2 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 52.7 | 58.33 | 49.22 | 19.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 17.2 | 19.47 | 11.72 | 3.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 65.22 | 73.78 | 57.81 | 7.9 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 57.62 | 62.53 | 52.34 | 20.9 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 102.13 | 111.04 | 48.44 | 6.5 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 131.58 | 136.72 | 66.41 | 8.0 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 116.91 | 122.47 | 66.41 | 26.5 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 14.6 | 17.22 | 10.94 | 1.3 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 16.17 | 17.66 | 12.5 | 1.5 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 58.61 | 68.92 | 46.88 | 6.2 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 29.58 | 31.89 | 27.34 | 3.3 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 52.03 | 53.96 | 41.41 | 3.7 | 100% |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 68.93 | 77.73 | 59.38 | 8.4 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 1,458 | 1,468 | 1296.82 | 1479.93 | 2570.31 | 8.7 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 3547.91 | 3676.69 | 998.05 | 7.7 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 8388.56 | 8537.72 | 2404.3 | 6.1 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 287.31 | 331.97 | 812.5 | 6.1 | MISMATCH (no-op) |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 3985.01 | 4710.08 | 2027.34 | 6.1 | all files identical |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 93.3 | 97.56 | 194.53 | 13.2 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 66.48 | 71.26 | 98.44 | 12.6 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 75.98 | 80.2 | 104.69 | 12.9 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 752 | 760 | 98.79 | 103.71 | 75.78 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 42.93 | 47.3 | 38.28 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 111.67 | 120.65 | 94.53 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 154.93 | 171.78 | 94.53 | 6.1 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 496 | 504 | 104.11 | 109.86 | 94.53 | 5.9 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 46.81 | 50.27 | 31.25 | 5.8 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 115.21 | 125.73 | 110.94 | 6.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 159.11 | 171.49 | 102.34 | 6.1 | Partial: 86% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 42.36 | 43.47 | 423.54 | 8.8 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 41.63 | 42.48 | 424.93 | 8.6 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 41.85 | 43.29 | 373.27 | 6.7 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 44.43 | 46.53 | 458.45 | 40.9 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 426.81 | 446.84 | 427.92 | 1.8 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 428.55 | 447.01 | 426.77 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 1,164 | 1,173 | 11.95 | 12.69 | 9.88 | 9.2 | Partial: 18% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,435 | 4,446 | 12.03 | 12.97 | 9.86 | 9.2 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 3.78 | 4.33 | 1.7 | 1.4 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 7.62 | 8.33 | 5.66 | 1.6 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 6.0 | 6.4 | 3.8 | 5.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 12.15 | 13.08 | 9.91 | 9.2 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 9.4 | 10.06 | 4.96 | 1.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 24.02 | 25.62 | 21.3 | 15.3 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.01 | 6.56 | 3.4 | 4.8 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 3.82 | 4.25 | 1.69 | 1.4 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.06 | 5.75 | 3.11 | 3.0 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 24.51 | 26.97 | 21.81 | 14.5 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 43.83 | 45.42 | 41.8 | 39.8 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 8.0 | 8.9 | 5.44 | 7.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 26.84 | 28.8 | 23.75 | 15.8 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 46.41 | 47.96 | 43.95 | 41.1 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 32.27 | 34.94 | 19.36 | 10.7 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 33.18 | 35.18 | 30.08 | 16.1 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 50.96 | 53.64 | 48.78 | 42.5 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 6.2 | 6.53 | 3.59 | 5.7 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 6.6 | 7.26 | 3.05 | 3.0 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 25.75 | 28.71 | 23.03 | 15.6 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 10.41 | 11.25 | 7.92 | 8.1 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 24.02 | 25.63 | 17.44 | 11.4 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 31.68 | 32.89 | 28.0 | 17.9 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 116 | 126 | 440.57 | 452.93 | 680.08 | 14.6 | MISMATCH (no-op) |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 187.85 | 191.71 | 183.92 | 15.2 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 288.83 | 302.12 | 288.37 | 2.4 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 231.98 | 235.32 | 628.92 | 6.8 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 41.64 | 43.75 | 199.74 | 10.0 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 16.07 | 17.1 | 31.94 | 9.6 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 16.09 | 17.27 | 32.66 | 9.6 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 767 | 775 | 42.52 | 46.52 | 35.84 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 25.82 | 28.64 | 22.49 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 33.43 | 34.79 | 33.27 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 31.01 | 33.83 | 31.21 | 14.5 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 509 | 517 | 41.4 | 47.18 | 35.52 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 26.64 | 28.5 | 22.8 | 14.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 32.84 | 34.16 | 32.56 | 14.4 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 31.06 | 34.35 | 31.51 | 14.4 | Partial: 86% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 13.75 | 18.46 | 63.93 | 8.3 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 12.16 | 14.52 | 61.79 | 8.5 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 38,270 | 38,275 | 24.95 | 27.04 | 94.34 | 5.3 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 230.79 | 246.73 | 478.31 | 36.4 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 60.53 | 66.6 | 59.25 | 2.2 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 56.28 | 64.7 | 55.63 | 2.2 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 1,164 | 1,173 | 9.34 | 12.04 | 9.4 | 10.2 | Partial: 18% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,435 | 4,446 | 9.68 | 11.87 | 9.81 | 10.0 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.47 | 2.82 | 1.06 | 1.8 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.24 | 3.71 | 2.05 | 2.2 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.45 | 2.84 | 2.3 | 4.6 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 9.39 | 11.02 | 9.37 | 10.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 4.08 | 4.53 | 2.37 | 2.0 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 561 | 621 | 14.37 | 16.73 | 14.77 | 10.1 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 2.37 | 2.75 | 2.1 | 7.0 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 2.02 | 2.35 | 0.82 | 1.6 | 100% |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.23 | 2.49 | 1.65 | 3.3 | 100% |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 14.31 | 19.04 | 15.01 | 10.0 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 23.6 | 26.49 | 24.23 | 44.5 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.66 | 5.84 | 4.59 | 8.1 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 17.44 | 20.53 | 17.14 | 11.2 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 25.51 | 29.17 | 26.66 | 47.5 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 27.98 | 34.19 | 23.95 | 12.9 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 26.87 | 30.47 | 26.83 | 11.2 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 40.89 | 49.83 | 43.23 | 46.9 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 2.42 | 3.5 | 2.26 | 8.2 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.84 | 2.35 | 1.61 | 4.2 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 12.9 | 16.41 | 12.84 | 11.0 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 8.22 | 10.63 | 8.3 | 9.7 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 14.93 | 16.37 | 15.01 | 6.3 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 20.36 | 23.31 | 20.28 | 12.8 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 1,458 | 1,468 | 858.21 | 883.02 | 653.16 | 11.4 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 139.57 | 174.05 | 144.37 | 10.6 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 122.35 | 129.08 | 126.61 | 3.2 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 114.73 | 122.78 | 205.37 | 5.6 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 13.55 | 18.97 | 23.96 | 6.9 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 8.98 | 10.47 | 9.91 | 5.5 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 11.5 | 12.79 | 12.6 | 5.6 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 742 | 750 | 24.57 | 29.33 | 22.95 | 11.5 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 11.54 | 12.6 | 10.88 | 8.1 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 12.96 | 13.67 | 11.99 | 8.2 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 12.27 | 14.21 | 11.67 | 8.2 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 486 | 494 | 27.74 | 31.45 | 24.97 | 11.5 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 11.55 | 15.13 | 11.84 | 8.4 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 13.43 | 16.84 | 12.8 | 8.1 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 13.79 | 16.71 | 13.89 | 8.1 | Partial: 86% |

## Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 21.53 | 22.69 | 41.67 | 3.8 | Partial: 76% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 21.42 | 23.04 | 32.29 | 3.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 45.12 | 48.12 | 38.54 | 3.1 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 147.1 | 155.42 | 123.96 | 5.9 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 122.43 | 127.02 | 115.62 | 5.9 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 19.11 | 20.57 | 18.75 | 3.0 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 769 | 778 | 20.87 | 21.84 | 15.62 | 4.8 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 775 | 786 | 20.6 | 21.89 | 17.71 | 4.7 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 25.53 | 27.87 | 19.79 | 2.9 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 27.57 | 28.8 | 26.04 | 2.7 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 25.58 | 26.99 | 18.75 | 2.5 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 11.74 | 13.22 | 8.33 | 1.3 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 24.81 | 26.54 | 19.79 | 2.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 24.48 | 27.04 | 22.92 | 2.5 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 65.2 | 69.21 | 101.04 | 3.9 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 115.76 | 121.52 | 101.04 | 3.2 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 87.93 | 90.55 | 68.75 | 3.9 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 42.99 | 47.43 | 40.62 | 2.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 687 | 695 | 91.66 | 99.58 | 65.62 | 5.8 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 74.99 | 76.99 | 52.08 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 74.77 | 78.19 | 63.54 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 112.72 | 118.68 | 102.08 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 38.9 | 41.57 | 29.17 | 5.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 9.96 | 11.24 | 23.87 | 7.5 | Partial: 76% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 9.66 | 11.15 | 23.56 | 7.5 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 17.33 | 18.01 | 26.38 | 12.1 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 31.46 | 32.9 | 28.08 | 13.2 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 26.34 | 27.49 | 23.54 | 12.2 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 10.41 | 11.7 | 19.72 | 6.5 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 769 | 778 | 10.59 | 11.36 | 8.23 | 8.9 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 775 | 786 | 10.51 | 11.36 | 8.13 | 8.9 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 9.07 | 10.03 | 6.63 | 12.2 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.06 | 10.31 | 6.53 | 12.3 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 8.67 | 9.41 | 6.05 | 10.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.46 | 6.06 | 3.27 | 4.8 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.23 | 9.56 | 5.88 | 11.0 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.86 | 9.06 | 5.79 | 11.0 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 18.92 | 19.14 | 20.24 | 8.9 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 22.27 | 23.95 | 19.22 | 11.8 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 23.16 | 25.31 | 20.0 | 11.2 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 9.72 | 10.59 | 7.33 | 8.2 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 702 | 710 | 38.18 | 38.44 | 30.98 | 14.3 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 30.83 | 32.75 | 27.13 | 14.3 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 31.94 | 35.76 | 29.1 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 120 | 127 | 43.88 | 47.12 | 40.47 | 14.3 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 23.74 | 26.51 | 20.87 | 14.4 | 100% |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 6.92 | 7.93 | 9.84 | 8.0 | Partial: 76% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 6.32 | 7.94 | 9.74 | 7.8 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 16.28 | 16.74 | 18.35 | 10.3 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 53.84 | 62.76 | 17.81 | 11.3 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 17.07 | 20.92 | 10.36 | 10.5 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 6.7 | 7.8 | 13.34 | 4.8 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 769 | 778 | 7.73 | 8.36 | 7.44 | 10.0 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 775 | 786 | 7.65 | 8.99 | 7.57 | 10.1 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 11.29 | 12.78 | 5.43 | 10.4 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 11.0 | 13.06 | 5.61 | 10.7 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 9.52 | 11.02 | 4.41 | 8.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.47 | 2.85 | 2.15 | 7.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 9.49 | 12.73 | 4.37 | 9.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 9.71 | 10.61 | 4.34 | 9.3 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 8.26 | 9.19 | 8.75 | 6.9 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 16.98 | 18.25 | 8.3 | 10.2 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 15.97 | 17.87 | 7.23 | 9.3 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 3.6 | 4.04 | 3.17 | 4.7 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 679 | 687 | 22.86 | 27.8 | 21.63 | 11.4 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 27.26 | 29.48 | 18.64 | 10.6 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 28.29 | 29.74 | 21.06 | 11.0 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 111 | 118 | 32.35 | 35.48 | 25.71 | 10.5 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.49 | 12.84 | 10.4 | 8.1 | 100% |

## Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 58.11 | 61.46 | 491.67 | 5.7 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 57.67 | 59.75 | 516.67 | 5.7 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 95.97 | 101.74 | 477.08 | 4.4 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1211.69 | 1310.07 | 1133.33 | 8.6 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 1081.62 | 1095.03 | 1053.12 | 6.0 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 60.19 | 63.8 | 472.92 | 4.2 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 1,164 | 1,173 | 22.69 | 24.43 | 18.75 | 5.1 | Partial: 18% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,435 | 4,446 | 23.16 | 25.83 | 16.67 | 5.0 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 28.31 | 29.68 | 23.96 | 3.4 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 28.58 | 30.81 | 21.88 | 3.6 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 26.44 | 29.42 | 21.88 | 2.5 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 12.9 | 14.48 | 7.29 | 1.3 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 26.64 | 28.3 | 19.79 | 2.5 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 26.08 | 28.44 | 20.83 | 2.6 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 90.16 | 97.15 | 195.83 | 13.3 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 173.48 | 192.37 | 188.54 | 13.0 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 103.51 | 105.31 | 151.04 | 12.7 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 66.68 | 70.27 | 85.42 | 12.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 752 | 760 | 99.45 | 105.49 | 78.12 | 5.8 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 78.59 | 88.78 | 69.79 | 5.8 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 86.45 | 93.14 | 84.38 | 5.9 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 432.39 | 477.53 | 422.92 | 5.8 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 42.65 | 46.58 | 23.96 | 5.8 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 42.68 | 43.53 | 424.4 | 8.8 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 41.73 | 42.41 | 428.35 | 8.6 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 53.72 | 54.87 | 392.68 | 13.8 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 151.23 | 156.84 | 164.4 | 18.0 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 125.68 | 167.02 | 128.12 | 13.5 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 42.13 | 42.73 | 377.83 | 6.7 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 1,164 | 1,173 | 11.83 | 12.3 | 9.73 | 9.2 | Partial: 18% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,435 | 4,446 | 11.68 | 12.84 | 9.74 | 9.2 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.93 | 10.23 | 6.68 | 12.8 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.19 | 10.38 | 6.78 | 13.0 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.14 | 9.72 | 5.8 | 11.1 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.37 | 5.84 | 3.2 | 4.8 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.12 | 9.05 | 5.83 | 11.1 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.18 | 9.31 | 5.73 | 11.0 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 37.71 | 42.83 | 196.21 | 10.1 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 35.81 | 37.14 | 69.81 | 12.1 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 47.87 | 51.1 | 82.97 | 11.2 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 15.64 | 16.79 | 32.2 | 9.6 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 764 | 772 | 41.08 | 46.89 | 35.61 | 14.4 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 35.83 | 38.38 | 31.92 | 14.4 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 39.22 | 41.4 | 39.41 | 14.4 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 130 | 137 | 244.37 | 245.92 | 238.89 | 14.4 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 26.44 | 28.05 | 22.81 | 14.5 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 13.3 | 15.43 | 65.69 | 8.5 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 13.04 | 17.11 | 66.42 | 8.5 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 49.86 | 56.07 | 115.82 | 11.7 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 145.07 | 164.86 | 113.96 | 17.2 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 97.02 | 124.18 | 96.42 | 11.8 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 27.46 | 30.44 | 103.92 | 5.1 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 1,164 | 1,173 | 11.56 | 12.36 | 10.54 | 10.0 | Partial: 18% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,435 | 4,446 | 11.07 | 11.78 | 10.17 | 10.2 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 11.84 | 13.07 | 6.03 | 10.9 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 12.96 | 15.14 | 6.84 | 11.7 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 10.29 | 11.19 | 4.45 | 9.1 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.44 | 2.76 | 2.17 | 7.0 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 10.01 | 11.6 | 4.61 | 9.3 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 9.85 | 11.21 | 4.51 | 9.3 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 18.61 | 19.43 | 27.78 | 7.0 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 33.93 | 36.63 | 28.6 | 10.2 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 32.99 | 34.55 | 28.87 | 9.4 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 10.33 | 10.93 | 12.69 | 5.5 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 742 | 750 | 28.92 | 31.89 | 25.42 | 11.6 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 30.1 | 35.4 | 23.03 | 11.9 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 39.13 | 41.01 | 34.85 | 12.7 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 195.01 | 200.36 | 187.61 | 12.0 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 13.06 | 14.75 | 12.62 | 8.1 | 100% |

## Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 122 | 130 | 1393.58 | 1439.04 | 1133.93 | 46.2 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 193 | 196 | 1371.7 | 1381.14 | 1162.95 | 46.3 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 448 | 452 | 1326.26 | 1350.58 | 1104.91 | 45.8 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 136 | 142 | 152.53 | 159.21 | 171.88 | 13.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 216 | 220 | 129.96 | 133.34 | 140.62 | 4.3 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 93.64 | 94.48 | 107.14 | 3.2 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 121 | 130 | 691.7 | 705.71 | 1312.5 | 229.0 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 658.74 | 662.56 | 1312.5 | 228.8 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 628.9 | 638.32 | 1343.75 | 228.7 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 120 | 126 | 347.75 | 349.55 | 383.93 | 87.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 325.07 | 341.69 | 372.77 | 87.8 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 163 | 165 | 298.99 | 305.14 | 337.05 | 87.0 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 154 | 161 | 854.0 | 889.83 | 6200.89 | 140.1 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 51 | 56 | 821.8 | 856.21 | 6075.89 | 140.8 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 720 | 723 | 814.82 | 823.35 | 6033.48 | 138.9 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 161 | 167 | 1898.83 | 1933.69 | 19209.82 | 118.7 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 546 | 550 | 1894.81 | 1910.34 | 19531.25 | 118.1 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 1865.29 | 1923.98 | 19071.43 | 118.7 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,697 | 1,700 | 1530.27 | 1556.09 | 18953.12 | 118.1 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 558 | 560 | 1811.36 | 1870.14 | 19037.95 | 118.7 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 142 | 184 | 1053.69 | 1088.48 | 3943.75 | 137.0 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 180 | 293 | 1415.82 | 1520.43 | 4531.25 | 158.2 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 180 | 299 | 1190.58 | 1249.61 | 4150.0 | 157.1 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 711.81 | 714.58 | 3453.12 | 102.5 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 952.37 | 958.63 | 3834.38 | 115.5 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 888.54 | 932.48 | 3953.12 | 128.7 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 828.15 | 854.0 | 3790.62 | 115.8 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 133.36 | 136.34 | 37.5 | 3.4 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 757.54 | 761.57 | 3418.75 | 100.6 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 922.74 | 934.79 | 4087.5 | 126.3 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 159 | 193 | 870.08 | 874.28 | 3918.75 | 125.8 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 679.43 | 955.96 | 3290.62 | 100.3 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1085.46 | 1119.99 | 4040.63 | 126.2 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1005.61 | 1188.01 | 3903.12 | 125.8 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 945.83 | 991.26 | 3634.38 | 166.4 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1243.12 | 1260.37 | 4300.0 | 160.5 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1177.15 | 1192.87 | 4318.75 | 147.8 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 22.83 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 25.6 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 20.67 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 25.74 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 41.66 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 46.6 | — | — | — | Reported |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 134 | 142 | 340.49 | 347.16 | 332.8 | 49.7 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 319.58 | 325.1 | 315.4 | 49.1 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 416 | 420 | 321.54 | 325.63 | 316.41 | 49.7 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 150 | 156 | 53.36 | 54.09 | 47.56 | 20.9 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 216 | 220 | 41.85 | 42.71 | 41.72 | 20.8 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,034 | 3,036 | 32.76 | 35.94 | 31.91 | 20.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 134 | 143 | 440.05 | 442.42 | 918.92 | 205.6 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 430.96 | 434.39 | 911.26 | 205.3 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 422.88 | 428.17 | 907.54 | 206.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 131 | 137 | 168.65 | 169.3 | 200.36 | 82.2 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 156.06 | 157.34 | 188.94 | 81.6 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 202 | 204 | 148.26 | 149.16 | 182.74 | 81.0 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 166 | 173 | 570.33 | 585.5 | 4340.15 | 107.7 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 67 | 72 | 554.6 | 564.5 | 4292.82 | 106.8 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 740 | 743 | 545.09 | 574.43 | 4313.08 | 107.4 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 175 | 181 | 826.02 | 835.89 | 6511.38 | 90.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 800.24 | 832.13 | 6470.12 | 90.8 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 109 | 114 | 829.54 | 868.67 | 6485.71 | 90.9 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,699 | 1,702 | 749.9 | 773.13 | 6522.67 | 90.9 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 832.23 | 847.74 | 6522.61 | 90.5 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 156 | 198 | 709.23 | 711.68 | 657.63 | 202.7 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 236 | 349 | 845.7 | 863.32 | — | — | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 236 | 355 | 784.76 | 800.94 | — | — | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 453.12 | 461.65 | 595.52 | 200.5 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 573.14 | 580.22 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 668.8 | 676.76 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 630.44 | 634.33 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 115.61 | 116.31 | — | — | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 432.29 | 438.77 | 594.1 | 201.0 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 157 | 189 | 651.27 | 653.03 | — | — | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 631.54 | 638.55 | — | — | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 438.19 | 472.26 | 592.56 | 204.0 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 667.68 | 667.87 | — | — | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 624.24 | 633.9 | — | — | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 446.46 | 506.57 | 629.72 | 203.8 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 672.39 | 673.87 | — | — | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 644.27 | 648.14 | — | — | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 8.27 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 16.01 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 7.24 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 15.9 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 38.42 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 63.94 | — | — | — | Reported |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 112 | 120 | 383.02 | 446.54 | 402.22 | 36.8 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 189 | 192 | 395.02 | 424.45 | 393.57 | 36.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 388 | 392 | 411.83 | 430.36 | 403.75 | 36.8 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 126 | 132 | 61.41 | 62.3 | 73.98 | 18.1 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 212 | 216 | 63.85 | 65.12 | 67.66 | 18.0 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,994 | 2,996 | 47.08 | 48.21 | 52.83 | 18.0 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 112 | 121 | 869.85 | 888.36 | 1629.63 | 245.3 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 876.33 | 906.13 | 1621.59 | 248.6 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 882.33 | 911.12 | 1657.95 | 245.2 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 109 | 115 | 252.57 | 257.41 | 310.84 | 86.5 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 238.63 | 251.44 | 286.93 | 86.2 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 121 | 123 | 215.9 | 229.54 | 281.09 | 86.5 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 145 | 152 | 627.28 | 683.49 | 5427.75 | 123.9 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 40 | 45 | 678.52 | 701.3 | 5645.06 | 125.9 | 0% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 709 | 712 | 609.28 | 661.8 | 5419.43 | 127.3 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 153 | 159 | 1219.22 | 1296.29 | 18976.91 | 96.5 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 551 | 555 | 1137.07 | 1501.49 | 18156.34 | 96.3 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 105 | 110 | 1175.99 | 1272.49 | 18289.49 | 96.3 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,302 | 1,305 | 1052.13 | 1376.96 | 18741.51 | 96.3 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 563 | 565 | 1088.82 | 1235.65 | 17474.58 | 96.7 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 131 | 173 | 761.95 | 790.99 | 790.8 | 217.0 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 136 | 249 | 1287.11 | 1290.15 | — | — | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 136 | 255 | 889.73 | 898.46 | — | — | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 386.11 | 406.71 | 570.76 | 211.7 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 446.94 | 448.28 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 753.84 | 888.93 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 547.25 | 662.93 | — | — | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 138.43 | 141.85 | — | — | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 338.57 | 343.69 | 518.6 | 209.5 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 154 | 186 | 652.64 | 653.22 | — | — | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 161 | 195 | 539.35 | 544.61 | — | — | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 445.45 | 451.9 | 613.96 | 210.4 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 834.16 | 848.45 | — | — | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 739.87 | 748.82 | — | — | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 475.85 | 492.14 | 624.49 | 211.8 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 836.79 | 841.27 | — | — | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 729.61 | 732.38 | — | — | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 39.1 | — | — | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 15.43 | — | — | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 33.93 | — | — | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 16.16 | — | — | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 67.01 | — | — | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 60.66 | — | — | — | Reported |

## Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 7 | 19 | 21.63 | 23.11 | 13.28 | 1.3 | 1/1 files |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 56.68 | 59.54 | 49.22 | 47.8 | 0/1 files |

## Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 458 | 470 | 21.63 | 22.89 | 17.19 | 4.7 | 100% |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 33.46 | 35.01 | 25.0 | 4.7 | 100% |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 518 | 532 | 133.33 | 142.43 | 165.62 | 2.7 | 200/200 files |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 485.87 | 574.45 | 251.56 | 5.2 | 200/200 files |

## Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1123.81 | 1192.13 | 4078.12 | 135.5 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 243 | 387 | 2511.22 | 2690.05 | 4687.5 | 153.6 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 877.71 | 960.58 | 3626.56 | 114.5 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 377 | 464 | 3346.06 | 3407.09 | 5243.75 | 128.7 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 904.17 | 914.4 | 3573.44 | 114.2 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 290 | 376 | 2550.65 | 2655.17 | 5054.69 | 152.1 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 930.47 | 964.61 | 3718.75 | 150.0 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 284 | 371 | 2557.78 | 2620.06 | 5079.69 | 152.6 | 100% |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 701.82 | 739.08 | 660.88 | 202.9 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 242 | 386 | 2142.82 | 2160.74 | — | — | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 462.54 | 470.34 | 607.82 | 200.5 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 375 | 462 | 2812.75 | 2826.34 | — | — | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 481.95 | 620.02 | 660.61 | 204.2 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 289 | 375 | 2091.58 | 2697.98 | — | — | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 436.6 | 483.83 | 605.07 | 203.2 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 283 | 370 | 2098.04 | 2120.92 | — | — | 100% |

## tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 18.42 | 18.85 | 26.33 | 7.0 | 100% |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 9.35 | 9.82 | 10.73 | 5.4 | 100% |
| What changed? (60 modified files) | tokf run git diff --stat | 7 | 968 | 975 | 30.91 | 33.15 | 16.91 | 13.1 | 100% |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 43.77 | 45.69 | 30.03 | 10.0 | 100% |

## tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 112 | 123 | 353.68 | 361.36 | 346.52 | 36.8 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 391 | 399 | 343.56 | 357.2 | 345.48 | 36.8 | 100% |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 209 | 219 | 398.61 | 419.13 | 364.2 | 36.9 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 192 | 201 | 382.62 | 393.42 | 355.86 | 35.9 | 100% |
