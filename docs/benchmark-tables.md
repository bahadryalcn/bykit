# Bykit benchmark tables

Windows 11 x64 and separate WSL2 Ubuntu 26.04 runs · 2026-12-05 · 277 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Times are milliseconds. Token counts include the command and its output. Blank measurements mean the harness did not report that value. Compare arms within the same workload, scale and suite.

## Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Floor: process startup alone | bykit --version | — | — | — | 12.5 | — | Reported |
| Floor: process startup alone | rg --version | — | — | — | 10.5 | — | Reported |
| Floor: process startup alone | git --version | — | — | — | 18.3 | — | Reported |
| Floor: process startup alone | python -c pass | — | — | — | 39.7 | — | Reported |
| Floor: process startup alone | node -e 0 | — | — | — | 50.3 | — | Reported |
| Floor: process startup alone | bash -c : | — | — | — | 23.2 | — | Reported |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 234.0 | — | Reported |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 97 | 672 | 165.26 | 251.83 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 97 | 945 | 170.78 | 325.67 | 8/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 392.5 | 688.02 | Partial: 7/8 (1 EOL damage) |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 452.62 | 787.31 | Partial: 7/8 |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | Partial: 7/8 |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 7 | 19 | 17.93 | 27.98 | 100% (no damage) |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 92.59 | 106.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 59.98 | 91.1 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 8 | 21 | 20.93 | 25.51 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 75.56 | 92.73 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 104.42 | 119.95 | 100% (no damage) |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 60.36 | 77.06 | 100% (no damage) |
| Who is listening on port 58591? | bykit port | 6 | 11 | 17 | 34.28 | 42.25 | PID found |
| Who is listening on port 58591? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 1302.08 | 1334.22 | PID found |
| Who is listening on port 58591? | netstat -ano &#124; findstr | 10 | 104 | 114 | 60.04 | 86.1 | PID found |
| Who is listening on port 58591? | lsof -i | — | — | — | — | — | skipped: Linux/macOS only |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 29 | 37 | 180.21 | 189.81 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1345.05 | 1456.69 | freed 9/9 |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | skipped: Linux/macOS only |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 40 | 49 | 42.33 | 53.88 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 211.39 | 223.28 | 200 OK |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 80.61 | 85.85 | 200 OK |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 1122.65 | 1132.48 | 200 OK |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1203.22 | 1261.26 | 200 OK |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 948.61 | 1012.17 | 200 OK |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1368.44 | 1398.96 | 200 OK |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1276.84 | 1292.54 | 200 OK |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 144 | 186 | 1131.31 | 1144.26 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2098.76 | 2215.06 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 723.1 | 872.81 | 100% |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1263.65 | 1313.12 | 100% |

## Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 24.34 | 29.51 | Partial: 76% |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 23.78 | 26.46 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 5 | 2,026 | 2,031 | 22.92 | 27.92 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 27.08 | 31.47 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 55.67 | 58.89 | 100% |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 49.06 | 59.22 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 769 | 778 | 20.57 | 24.47 | 100% |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 775 | 786 | 20.74 | 25.4 | 100% |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 19.32 | 23.73 | 100% |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 19.47 | 21.88 | 100% |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 13.39 | 16.22 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 21.08 | 24.74 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | grep -n + sed -n (2 calls) | 24 | 546 | 570 | 36.46 | 43.77 | 100% |
| Read one method (Engine.method15, 31 lines) of that file | python script | 60 | 528 | 588 | 55.46 | 61.09 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 12.31 | 34.02 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 19.73 | 56.21 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 14.43 | 50.41 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 69.44 | 89.22 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 57.1 | 68.23 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 12.86 | 37.47 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 62.18 | 77.23 | 100% |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 57.53 | 89.08 | 100% |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 69.28 | 91.86 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 105.69 | 136.9 | 8/8 files |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 83.67 | 113.51 | 8/8 files |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 12.43 | 53.19 | 100% |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 13.8 | 26.33 | 100% |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 49.29 | 59.58 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 11.09 | 13.72 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 29.25 | 37.02 | 100% |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 47.49 | 52.92 | 100% |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 518 | 528 | 116.1 | 151.84 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 128.96 | 167.01 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 281.14 | 324.86 | all files identical |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 115.41 | 134.8 | MISMATCH (no-op) |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 227.33 | 255.5 | all files identical |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 47.16 | 58.32 | 100% files named |
| What changed? (8 modified files) | git diff --stat | 4 | 140 | 144 | 28.87 | 33.82 | 100% files named |
| What changed? (8 modified files) | git diff | 2 | 2,759 | 2,761 | 30.87 | 40.86 | 100% files named |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 690 | 698 | 87.09 | 95.63 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 37.6 | 44.99 | 100% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 85.24 | 99.89 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 94.32 | 122.98 | Partial: 86% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 452 | 460 | 89.67 | 96.58 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 37.83 | 42.28 | 100% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 93.43 | 107.3 | Partial: 14% |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 91.33 | 123.93 | Partial: 86% |

## Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 57.07 | 65.33 | Partial: 4% |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 55.78 | 60.27 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 5 | 41,732 | 41,737 | 54.23 | 59.29 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 76.95 | 83.56 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 522.67 | 545.23 | 100% |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 458.66 | 492.88 | 100% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 1,164 | 1,173 | 19.41 | 49.1 | Partial: 18% |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,435 | 4,446 | 20.46 | 23.15 | 100% |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 15.67 | 18.75 | 100% |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 16.88 | 18.36 | 100% |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 10.7 | 14.02 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 18.89 | 21.29 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | grep -n + sed -n (2 calls) | 26 | 581 | 607 | 31.18 | 42.5 | 100% |
| Read one method (Engine.method85, 31 lines) of that file | python script | 60 | 562 | 622 | 44.94 | 53.72 | 100% |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 9.85 | 12.53 | 100% |
| Read scripts from package.json | cat | 3 | 1,333 | 1,336 | 14.78 | 18.55 | 100% |
| Read scripts from package.json | jq | 5 | 60 | 65 | 10.51 | 13.93 | 100% |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 49.96 | 55.74 | 100% |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.85 | 71.52 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 12.82 | 15.03 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 52.57 | 82.68 | 100% |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 46.84 | 54.65 | 100% |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 79.83 | 94.33 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 100.1 | 116.21 | 8/8 files |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 94.53 | 105.66 | 8/8 files |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 10.58 | 13.16 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 12.75 | 14.5 | 100% |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 47.32 | 52.37 | 100% |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 24.51 | 29.73 | 100% |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 46.49 | 49.9 | 100% |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 58.41 | 64.96 | 100% |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 1,458 | 1,468 | 1673.2 | 1878.49 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 3523.68 | 3631.55 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 9198.49 | 10176.69 | all files identical |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 309.99 | 345.47 | MISMATCH (no-op) |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 4590.19 | 5203.08 | all files identical |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 80.49 | 85.44 | 100% files named |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 54.44 | 60.0 | 100% files named |
| What changed? (60 modified files) | git diff | 2 | 22,011 | 22,013 | 64.12 | 69.04 | 100% files named |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 753 | 761 | 104.11 | 119.79 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 43.49 | 51.18 | 100% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 119.53 | 160.53 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 169.48 | 186.76 | Partial: 86% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 497 | 505 | 108.02 | 114.79 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 45.52 | 52.34 | 100% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 111.69 | 149.95 | Partial: 14% |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 156.64 | 177.91 | Partial: 86% |

## Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,236 | 1,242 | 20.12 | 23.76 | Partial: 76% |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,562 | 1,570 | 20.55 | 23.82 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 46.62 | 50.74 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 140.5 | 159.48 | 0% |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 120.2 | 128.41 | 100% |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 20.33 | 23.29 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 769 | 778 | 19.43 | 22.3 | 100% |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 775 | 786 | 18.99 | 22.2 | 100% |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 29.19 | 42.69 | Partial: 22% |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 27.6 | 46.59 | 0% |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 28.53 | 47.9 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.91 | 12.42 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 45.58 | 80.37 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 54.74 | 80.67 | 0% |
| What changed? (8 modified files) | bykit diff | 3 | 141 | 144 | 47.53 | 56.53 | 100% files named |
| What changed? (8 modified files) | rtk git diff | 4 | 2,372 | 2,376 | 95.97 | 104.31 | 100% files named |
| What changed? (8 modified files) | rtk git status | 4 | 90 | 94 | 78.74 | 94.37 | 100% files named |
| What changed? (8 modified files) | git diff --stat (no wrapper) | 4 | 140 | 144 | 28.74 | 32.56 | 100% files named |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 689 | 697 | 90.97 | 135.18 | 100% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 100.79 | 126.23 | Partial: 14% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 96.96 | 128.21 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 115.05 | 156.46 | Partial: 57% |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 38.94 | 70.42 | 100% |

## Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,254 | 1,260 | 62.99 | 66.17 | Partial: 4% |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 31,549 | 31,557 | 62.13 | 68.6 | 100% |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 121.88 | 164.1 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1212.06 | 1257.74 | 0% |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 1067.59 | 1130.52 | Partial: 12% |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 61.41 | 64.45 | 100% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 1,164 | 1,173 | 21.16 | 25.21 | Partial: 18% |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,435 | 4,446 | 21.43 | 24.48 | 100% |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 39.45 | 70.92 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 39.11 | 72.02 | 0% |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 34.7 | 44.53 | 100% |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.37 | 11.78 | 100% |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 34.1 | 36.21 | 100% |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 36.43 | 42.83 | 0% |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 75.81 | 79.6 | 100% files named |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 149.59 | 163.85 | 100% files named |
| What changed? (60 modified files) | rtk git status | 4 | 702 | 706 | 94.23 | 105.21 | 100% files named |
| What changed? (60 modified files) | git diff --stat (no wrapper) | 4 | 968 | 972 | 50.94 | 55.06 | 100% files named |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 753 | 761 | 102.6 | 124.69 | 100% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 101.7 | 110.94 | Partial: 14% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 108.2 | 132.12 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 427.46 | 457.85 | Partial: 57% |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 42.26 | 78.89 | 100% |

## Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 123 | 131 | 1515.21 | 1658.26 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 1619.64 | 1657.0 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 448 | 452 | 1508.5 | 1518.98 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 138 | 144 | 168.32 | 198.2 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 219 | 223 | 175.11 | 196.86 | 100% |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 99.16 | 104.9 | 100% |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 121 | 130 | 816.56 | 841.89 | 100% |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 804.47 | 834.83 | 100% |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 761.76 | 768.14 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 121 | 127 | 347.68 | 369.67 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 363.23 | 374.49 | 100% |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 163 | 165 | 291.05 | 301.22 | 100% |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 154 | 161 | 1081.82 | 1225.17 | 100% |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 1,245 | 1,250 | 1056.08 | 1171.02 | 100% |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 730 | 733 | 996.72 | 1107.3 | 100% |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 162 | 168 | 2426.15 | 2517.73 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 546 | 550 | 2251.57 | 2315.7 | 100% |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 107 | 112 | 2094.27 | 2142.4 | Partial: 57% |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 2,362 | 2,365 | 1752.86 | 2066.3 | 100% |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 558 | 560 | 2049.38 | 2327.58 | 100% |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 142 | 184 | 1137.04 | 1161.59 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 180 | 293 | 1601.43 | 1667.47 | 4/4 PNGs |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 180 | 299 | 1337.95 | 1388.17 | 4/4 PNGs |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 983.2 | 990.71 | 100% |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1258.58 | 1293.33 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1307.09 | 1325.02 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1265.84 | 1289.06 | 100% |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 141.57 | 143.41 | Partial: 50% |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 983.63 | 1050.13 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 157 | 189 | 1277.76 | 1329.72 | 100% |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 1282.71 | 1313.9 | 100% |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1047.17 | 1060.94 | 100% |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1342.88 | 1352.76 | 100% |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1312.81 | 1325.84 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 992.5 | 1004.36 | 100% |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1309.89 | 1378.63 | 100% |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1256.51 | 1282.9 | 100% |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 20.66 | — | Reported |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 20.64 | — | Reported |
| Warm browser: console | agent-browser · console | — | — | — | 16.4 | — | Reported |
| Warm browser: console | bykit --session · console | — | — | — | 18.97 | — | Reported |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 39.82 | — | Reported |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 42.82 | — | Reported |

## Specialized CLI tools (Windows) · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 7 | 19 | 20.2 | 21.57 | 1/1 files |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 57.73 | 57.96 | 0/1 files |

## Specialized CLI tools (Windows) · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 458 | 470 | 19.86 | 20.75 | 100% |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 33.05 | 37.89 | 100% |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 518 | 532 | 134.29 | 141.8 | 200/200 files |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 450.19 | 461.93 | 200/200 files |

## Playwright CLI (Windows) · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1252.4 | 1256.05 | 4/4 files |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 314 | 458 | 2595.95 | 2736.22 | 4/4 files |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 903.9 | 909.64 | 100% |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 377 | 464 | 3247.52 | 3270.04 | 100% |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 980.15 | 989.03 | 100% |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 290 | 376 | 2732.98 | 2773.19 | 100% |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1025.04 | 1040.57 | 100% |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 284 | 371 | 2673.25 | 2846.92 | 100% |

## tokf (WSL2) · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| What changed? (60 modified files) | bykit diff | 3 | 1,065 | 1,068 | 12.39 | 12.45 | 100% |
| What changed? (60 modified files) | git diff --stat | 4 | 968 | 972 | 6.71 | 7.75 | 100% |
| What changed? (60 modified files) | tokf run git diff --stat | 7 | 968 | 975 | 11.3 | 11.44 | 100% |
| What changed? (60 modified files) | rtk git diff | 4 | 7,929 | 7,933 | 19.0 | 19.32 | 100% |

## tokf (WSL2) · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 111 | 122 | 324.6 | 331.47 | 100% |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 391 | 399 | 341.63 | 352.21 | 100% |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 209 | 219 | 340.27 | 341.35 | 100% |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 192 | 201 | 309.21 | 321.82 | 100% |

## Bykit workflows & performance (Windows) · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Locate and read one project symbol | bykit 0.3.5 (find + read --symbol, 2 calls) | — | — | 396 | 86.77 | 120.99 | 100% matched |
| Locate and read one project symbol | bykit symbol NAME src --body (1 call) | — | — | 57 | 56.6 | 71.01 | 100% matched |
| Extract diagnostics from saved log | bykit 0.3.5 (find on saved log) | — | — | 132 | 32.1 | 46.02 | 100% matched |
| Extract diagnostics from saved log | bykit log PATH --match REGEX | — | — | 87 | 32.83 | 46.76 | 100% matched |
| Read line range in 150,000-line file | bykit 0.3.5 | — | — | 997 | 58.47 | 69.73 | 100% identical |
| Read line range in 150,000-line file | bykit (optimized) | — | — | 997 | 42.38 | 54.59 | 100% identical |
| List matching files across 4,096 files | bykit 0.3.5 | — | — | 7,509 | 79.24 | 117.52 | 100% identical |
| List matching files across 4,096 files | bykit (optimized) | — | — | 7,509 | 74.36 | 80.19 | 100% identical |
| Count matches across 4,096 files | bykit 0.3.5 | — | — | 10,010 | 79.15 | 81.84 | 100% identical |
| Count matches across 4,096 files | bykit (optimized) | — | — | 10,010 | 74.43 | 124.55 | 100% identical |
| Count 560,000 dense matches | bykit 0.3.5 | — | — | 201 | 66.34 | 86.75 | 100% identical |
| Count 560,000 dense matches | bykit (optimized) | — | — | 201 | 57.47 | 89.04 | 100% identical |
| Return all matches across 4,096 files | bykit 0.3.5 | — | — | 31,640 | 87.14 | 132.11 | 100% identical |
| Return all matches across 4,096 files | bykit (optimized) | — | — | 31,640 | 81.03 | 110.14 | 100% identical |
| Summarize 5,000-line failing test log | bykit 0.3.5 | — | — | 714 | 121.13 | 150.21 | 100% identical |
| Summarize 5,000-line failing test log | bykit (optimized) | — | — | 714 | 115.0 | 131.07 | 100% identical |
| Summarize 100,000-line failing test log | bykit 0.3.5 | — | — | 714 | 277.65 | 314.11 | 100% identical |
| Summarize 100,000-line failing test log | bykit (optimized) | — | — | 714 | 256.39 | 279.66 | 100% identical |
| Summarize 100,000-line passing test log | bykit 0.3.5 | — | — | 187 | 291.19 | 322.91 | 100% identical |
| Summarize 100,000-line passing test log | bykit (optimized) | — | — | 187 | 274.02 | 315.31 | 100% identical |
| Saved log scan · 5,000 lines | bykit log (baseline) | — | — | 122 | 35.84 | 48.85 | 100% identical |
| Saved log scan · 5,000 lines | bykit log (SIMD + byte ANSI) | — | — | 122 | 29.85 | 42.11 | 100% identical |
| Saved log scan · 50,000 ANSI lines | bykit log (baseline) | — | — | 131 | 64.23 | 68.68 | 100% identical |
| Saved log scan · 50,000 ANSI lines | bykit log (SIMD + byte ANSI) | — | — | 131 | 35.46 | 40.65 | 100% identical |
| Saved log scan · 200,000 plain lines | bykit log (baseline) | — | — | 410 | 122.41 | 128.29 | 100% identical |
| Saved log scan · 200,000 plain lines | bykit log (SIMD + byte ANSI) | — | — | 410 | 38.82 | 51.63 | 100% identical |
| Saved log scan · 200,000 ANSI lines | bykit log (baseline) | — | — | 460 | 155.7 | 174.05 | 100% identical |
| Saved log scan · 200,000 ANSI lines | bykit log (SIMD + byte ANSI) | — | — | 460 | 43.85 | 57.37 | 100% identical |
| Saved log scan · 200,000 ANSI lines with --match | bykit log (baseline) | — | — | 245 | 173.98 | 181.59 | 100% identical |
| Saved log scan · 200,000 ANSI lines with --match | bykit log (SIMD + byte ANSI) | — | — | 245 | 46.97 | 61.37 | 100% identical |
| Saved log scan · 50,000 UTF-16 ANSI lines | bykit log (baseline) | — | — | 145 | 86.57 | 93.94 | 100% identical |
| Saved log scan · 50,000 UTF-16 ANSI lines | bykit log (SIMD + byte ANSI) | — | — | 145 | 43.11 | 60.18 | 100% identical |

## Bykit workflows & performance (Windows) · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Collect warm browser evidence (a11y + console + network + PNG) | bykit 0.3.5 (page + shot, 2 calls) | — | — | 250 | 192.65 | 206.57 | 100% matched |
| Collect warm browser evidence (a11y + console + network + PNG) | bykit page --session S --evidence proof.png (1 call) | — | — | 196 | 147.82 | 173.98 | 100% matched |
