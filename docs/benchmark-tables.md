# Bykit benchmark tables

Bykit 0.4.40 · Windows x64, Linux x64 and macOS arm64 on GitHub Actions · 2027-01-02 · 865 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 7.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 5.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 18.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 19.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 43.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 21.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 142.0 | — | — | — | Reported | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 142.62 | 183.74 | 62.5 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 127.15 | 134.61 | 73.66 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 163.62 | 166.12 | 149.55 | 5.6 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 389.7 | 390.15 | 392.86 | 15.8 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 14.85 | 15.84 | 15.62 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 46.71 | 48.56 | 46.88 | 7.4 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 28.63 | 29.81 | 31.25 | 6.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 15.63 | 16.81 | 8.93 | 1.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 38.44 | 38.74 | 44.64 | 7.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 54.94 | 55.8 | 49.11 | 9.3 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 28.58 | 28.99 | 26.79 | 6.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 10.54 | 11.16 | 8.93 | 1.3 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 923.91 | 928.98 | 928.57 | 148.0 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 22.17 | 23.11 | 24.55 | 3.4 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 118.7 | 121.56 | 15.62 | 1.3 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1051.12 | 1072.67 | 928.57 | 147.5 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only | Release port | Reference |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 44 | 53 | 40.76 | 47.21 | 6.7 | 1.2 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 126.23 | 127.07 | 91.52 | 12.9 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 76.64 | 82.17 | 62.5 | 48.4 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 797.66 | 810.42 | 17.86 | 1.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1121.02 | 1126.25 | 154.02 | 6.4 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 875.77 | 881.47 | 305.8 | 6.4 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1395.38 | 1399.21 | 185.27 | 15.5 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1298.92 | 1307.33 | 185.27 | 15.4 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 148 | 190 | 1689.86 | 1794.47 | 1668.75 | 40.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2234.55 | 2330.42 | 3743.75 | 115.0 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1547.66 | 1692.05 | 1406.25 | 39.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 23 | 166 | 2035.24 | 2093.99 | 1971.88 | 106.6 | 100% | Page probe | Reference |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 14.63 | 14.87 | 17.86 | 1.7 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 14.74 | 15.24 | 11.16 | 1.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 2,026 | 2,032 | 13.2 | 13.93 | 26.79 | 1.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 24.16 | 24.58 | 24.55 | 3.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 38.97 | 40.86 | 35.71 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 37.97 | 39.84 | 35.71 | 6.4 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 9.12 | 9.3 | 4.46 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 8.84 | 9.41 | 13.39 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 11.44 | 11.61 | 2.23 | 5.8 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 22.41 | 23.87 | 15.62 | 6.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 7.97 | 8.25 | 4.46 | 1.1 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 9.4 | 9.82 | 8.93 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 8.89 | 9.27 | 8.93 | 1.7 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 8.82 | 9.27 | 11.16 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 11.76 | 12.54 | 8.93 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 399 | 459 | 27.12 | 28.83 | 20.09 | 6.0 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.97 | 8.19 | 6.7 | 1.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 8.15 | 8.7 | 4.46 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 28.5 | 28.83 | 31.25 | 6.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 47.13 | 48.0 | 46.88 | 15.9 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 8.42 | 8.68 | 2.23 | 1.1 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 30.06 | 31.26 | 24.55 | 6.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 48.96 | 49.84 | 55.8 | 15.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 62.15 | 73.13 | 17.86 | 1.5 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 33.62 | 34.05 | 31.25 | 6.3 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 48.32 | 48.57 | 49.11 | 15.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 8.77 | 9.12 | 6.7 | 1.1 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 6.55 | 7.06 | 2.23 | 0.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 28.27 | 29.3 | 26.79 | 6.0 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 8.61 | 8.79 | 4.46 | 1.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 12.79 | 13.12 | 4.46 | 0.8 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 27.28 | 28.36 | 29.02 | 6.0 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 371.72 | 500.93 | 69.2 | 1.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 389.73 | 490.22 | 98.21 | 1.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 58.24 | 58.98 | 58.04 | 7.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 322.57 | 396.16 | 102.68 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 252.78 | 298.62 | 149.55 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 76.37 | 76.95 | 104.91 | 6.4 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 283.42 | 379.05 | 142.86 | 6.4 | all files identical | File edits | Matched |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 34.26 | 35.5 | 31.25 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 34.36 | 34.64 | 35.71 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 25.85 | 25.9 | 20.09 | 3.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 44.21 | 45.05 | 71.43 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 27.43 | 27.83 | 24.55 | 3.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 30.45 | 31.11 | 33.48 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 29.91 | 30.65 | 24.55 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 21.17 | 21.61 | 20.09 | 4.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 128 | 136 | 31.92 | 33.26 | 31.25 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 20.23 | 22.17 | 22.32 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 55.33 | 57.46 | 73.66 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 53.35 | 55.24 | 80.36 | 6.4 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 126 | 134 | 33.29 | 34.03 | 35.71 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 20.92 | 21.07 | 15.62 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 62.4 | 75.59 | 69.2 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 54.11 | 58.85 | 75.89 | 6.4 | Partial: 86% | Log excerpt | Reference |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 58.35 | 59.04 | 180.8 | 2.9 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 55.75 | 58.2 | 169.64 | 2.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 41,732 | 41,738 | 65.43 | 72.41 | 203.12 | 2.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 100.93 | 107.38 | 301.34 | 34.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 344.26 | 348.48 | 341.52 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 328.76 | 342.27 | 319.2 | 6.4 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 10.59 | 10.66 | 6.7 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 10.37 | 10.47 | 11.16 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 12.39 | 12.54 | 13.39 | 5.8 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 23.19 | 23.54 | 24.55 | 6.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 8.31 | 8.41 | 6.7 | 1.1 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 10.37 | 10.69 | 8.93 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 10.14 | 10.65 | 6.7 | 2.3 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 9.92 | 10.03 | 8.93 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 12.4 | 12.44 | 6.7 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 425 | 485 | 27.52 | 28.25 | 24.55 | 7.4 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.89 | 8.06 | 11.16 | 1.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 8.31 | 8.87 | 4.46 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 28.85 | 29.52 | 35.71 | 6.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 46.75 | 47.62 | 46.88 | 15.8 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 11.67 | 11.73 | 11.16 | 2.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 31.37 | 33.12 | 29.02 | 7.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 50.64 | 51.97 | 53.57 | 16.9 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 79.35 | 82.66 | 29.02 | 4.1 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 49.47 | 51.72 | 49.11 | 7.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 64.17 | 68.43 | 62.5 | 22.9 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 8.77 | 9.3 | 13.39 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 6.27 | 6.65 | 0.0 | 0.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 26.73 | 27.22 | 31.25 | 6.0 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 23.1 | 23.6 | 22.32 | 3.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 34.89 | 35.13 | 31.25 | 3.0 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 41.5 | 42.04 | 37.95 | 8.2 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 7101.42 | 9933.39 | 1279.02 | 4.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 7852.62 | 13288.54 | 1341.52 | 4.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 519.5 | 699.39 | 506.7 | 7.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 8018.44 | 10273.19 | 1169.64 | 7.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 5055.97 | 6688.78 | 1470.98 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 300.52 | 304.09 | 477.68 | 6.4 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 4934.45 | 5758.09 | 1395.09 | 6.4 | all files identical | File edits | Matched |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 45.1 | 45.4 | 64.73 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 44.95 | 45.24 | 58.04 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 36.67 | 37.64 | 53.57 | 13.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 68.92 | 72.24 | 138.39 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 48.01 | 48.62 | 71.43 | 13.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 32.74 | 33.68 | 29.02 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 32.5 | 32.95 | 40.18 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 23.59 | 23.98 | 22.32 | 6.4 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 138 | 146 | 39.95 | 40.79 | 49.11 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 23.98 | 24.36 | 17.86 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 87.06 | 94.63 | 80.36 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 96.73 | 110.9 | 89.29 | 6.4 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 140 | 148 | 39.54 | 40.41 | 51.34 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 23.74 | 24.21 | 15.62 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 93.41 | 100.73 | 75.89 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 95.96 | 110.15 | 91.52 | 6.4 | Partial: 86% | Log excerpt | Reference |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 18.76 | 19.2 | 26.79 | 1.7 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 20.07 | 21.92 | 24.55 | 1.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 60.25 | 62.92 | 51.34 | 2.7 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 261.3 | 271.59 | 142.86 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 151.28 | 161.01 | 131.7 | 6.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 18.7 | 20.29 | 15.62 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 13.14 | 13.18 | 11.16 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 12.54 | 12.82 | 8.93 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 46.81 | 53.91 | 22.32 | 2.9 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 48.02 | 51.83 | 22.32 | 2.9 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 45.59 | 47.3 | 24.55 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.84 | 11.2 | 13.39 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 41.44 | 43.75 | 31.25 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 45.72 | 48.78 | 20.09 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 45.5 | 45.71 | 42.41 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 45.18 | 45.34 | 42.41 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 33.68 | 34.31 | 35.71 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 79.58 | 84.97 | 55.8 | 3.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 57.14 | 58.67 | 91.52 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 36.79 | 38.17 | 35.71 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 80.47 | 80.98 | 64.73 | 3.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 41.89 | 42.74 | 29.02 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 41.58 | 41.91 | 37.95 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 29.57 | 29.95 | 24.55 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 109.95 | 115.11 | 89.29 | 4.0 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 128 | 136 | 43.89 | 46.47 | 31.25 | 5.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 99.9 | 104.59 | 58.04 | 5.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 104.62 | 115.18 | 62.5 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 123 | 130 | 128.97 | 137.08 | 118.3 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 27.12 | 29.47 | 20.09 | 5.6 | 100% | Full runner output | Reference |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 86.32 | 129.53 | 279.02 | 2.9 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 80.35 | 86.83 | 256.7 | 2.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 195.27 | 213.33 | 399.55 | 3.4 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1245.62 | 1287.38 | 1107.14 | 8.8 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 1128.82 | 1152.01 | 1062.5 | 6.7 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 105.07 | 114.51 | 337.05 | 2.2 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 13.92 | 14.27 | 11.16 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 13.6 | 14.32 | 13.39 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 50.12 | 59.35 | 24.55 | 3.4 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 45.9 | 54.4 | 29.02 | 3.6 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 48.47 | 50.63 | 22.32 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.04 | 10.33 | 8.93 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 42.69 | 47.04 | 20.09 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 46.45 | 51.33 | 15.62 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 61.0 | 61.5 | 93.75 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 61.36 | 62.38 | 87.05 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 49.95 | 50.47 | 91.52 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 94.96 | 99.69 | 109.38 | 13.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 95.42 | 96.63 | 189.73 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 70.42 | 70.75 | 109.38 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 113.26 | 116.42 | 142.86 | 13.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 42.48 | 42.55 | 46.88 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 43.57 | 43.78 | 37.95 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 30.7 | 31.12 | 33.48 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 104.14 | 118.0 | 82.59 | 6.5 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 138 | 146 | 52.56 | 53.19 | 42.41 | 5.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 133.02 | 155.33 | 107.14 | 5.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 129.4 | 139.96 | 104.91 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 133 | 140 | 656.26 | 703.5 | 625.0 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 31.57 | 32.19 | 29.02 | 5.6 | 100% | Full runner output | Reference |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 118 | 126 | 694.98 | 706.29 | 693.75 | 26.9 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 755.68 | 764.76 | 725.0 | 27.0 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 434 | 438 | 688.95 | 693.59 | 665.62 | 26.7 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 121 | 127 | 138.72 | 138.78 | 146.88 | 3.2 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 217 | 221 | 212.95 | 221.4 | 196.88 | 4.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,014 | 3,016 | 122.39 | 122.9 | 131.25 | 3.2 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 218.36 | 221.88 | 262.5 | 112.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 207.73 | 216.48 | 243.75 | 111.4 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 1583.08 | 1592.2 | 3696.88 | 128.2 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 1625.79 | 1643.67 | 3590.62 | 127.4 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 1569.01 | 1575.98 | 3721.88 | 127.9 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 428.11 | 432.9 | 506.25 | 77.8 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 488.18 | 489.8 | 531.25 | 77.3 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 172 | 174 | 413.81 | 415.66 | 503.13 | 77.7 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 741 | 748 | 3221.84 | 3231.92 | 9068.75 | 126.4 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 52 | 57 | 3228.14 | 3248.29 | 9031.25 | 126.2 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,462 | 1,465 | 3183.78 | 3214.82 | 8987.5 | 126.4 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 159 | 165 | 2096.55 | 2104.72 | 4800.0 | 114.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 735 | 739 | 2136.68 | 2149.09 | 4725.0 | 112.4 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 107 | 112 | 2168.38 | 2169.58 | 4737.5 | 112.8 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,662 | 1,665 | 1765.88 | 1767.95 | 4262.5 | 112.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 747 | 749 | 2063.01 | 2064.77 | 4746.88 | 113.0 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 145 | 187 | 1753.87 | 1761.05 | 2559.38 | 39.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 192 | 305 | 2274.2 | 2397.84 | 4012.5 | 52.1 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 192 | 311 | 2166.34 | 2184.51 | 3809.38 | 53.6 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1457.81 | 1540.64 | 2306.25 | 38.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1812.31 | 1813.77 | 2518.75 | 38.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 2141.04 | 2141.59 | 3693.75 | 51.9 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 2032.28 | 2043.73 | 3571.88 | 52.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 123.87 | 124.2 | 34.38 | 2.0 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 142 | 169 | 1451.93 | 4083.9 | 2446.88 | 39.0 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 158 | 190 | 2199.84 | 2735.97 | 3718.75 | 52.2 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 156 | 190 | 2196.97 | 2359.75 | 3631.25 | 54.7 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1363.13 | 1501.99 | 2293.75 | 38.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 2117.79 | 2195.47 | 3671.88 | 52.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 2057.99 | 2058.5 | 3656.25 | 54.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1494.79 | 1506.8 | 2340.62 | 38.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 2077.69 | 2098.74 | 3865.62 | 52.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 2134.89 | 2228.24 | 3612.5 | 51.7 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 18.18 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 18.31 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 17.29 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 19.7 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 49.38 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 55.56 | — | — | — | Reported | Timing only | Reference |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 1.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 1.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 9.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 19.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 1.4 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 19.94 | 33.63 | 15.15 | 8.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 19.98 | 23.85 | 14.59 | 8.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 81.73 | 82.6 | 79.06 | 9.4 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 196.97 | 198.86 | 196.74 | 45.2 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 2.75 | 2.79 | 2.13 | 9.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 31.66 | 31.83 | 31.35 | 11.9 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 16.25 | 16.4 | 15.79 | 10.3 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 2.9 | 2.95 | 2.3 | 8.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 24.82 | 24.99 | 24.41 | 11.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 37.92 | 38.54 | 37.53 | 13.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 16.2 | 16.63 | 15.89 | 10.4 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 73 | 79 | 3.57 | 3.63 | 3.39 | 6.9 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 8.45 | 14.56 | 8.24 | 3.9 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 18.47 | 18.52 | 8.04 | 7.1 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 14.02 | 16.53 | 11.35 | 3.6 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 33 | 42 | 2.03 | 2.1 | 2.06 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 45.02 | 45.57 | 45.94 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 29.9 | 30.85 | 33.07 | — | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 755.26 | 755.31 | 4.19 | 7.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1024.58 | 1024.64 | 23.88 | 12.5 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 765.22 | 765.4 | 64.55 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 854.43 | 854.64 | 53.16 | 23.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 755.87 | 755.96 | 54.37 | 23.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 137 | 179 | 622.44 | 680.15 | 862.0 | 223.0 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1478.36 | 1481.1 | 2330.0 | 216.0 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 372.84 | 418.08 | 683.34 | 221.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 752.81 | 760.69 | 1110.0 | 212.8 | 100% | Page probe | Reference |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.63 | 3.64 | 3.43 | 9.4 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.51 | 3.55 | 3.33 | 9.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 4.8 | 4.99 | 5.45 | 5.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 2.51 | 2.57 | 3.83 | 5.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 4.01 | 4.1 | 2.85 | 2.5 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 3.86 | 3.89 | 2.69 | 2.5 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 2.71 | 2.74 | 2.51 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 2.66 | 2.69 | 2.48 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 2.22 | 2.24 | 2.03 | 7.2 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.41 | 2.49 | 1.27 | 2.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.37 | 2.41 | 2.2 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 2.78 | 2.83 | 2.58 | 8.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 2.7 | 2.75 | 2.5 | 8.5 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 2.68 | 2.69 | 2.49 | 8.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 1.28 | 1.29 | 1.11 | 2.6 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 15.92 | 16.09 | 15.76 | 10.5 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.8 | 1.83 | 1.58 | 7.8 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.15 | 2.26 | 1.99 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 17.57 | 17.71 | 17.25 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 23.83 | 24.72 | 24.24 | 45.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.92 | 2.01 | 1.71 | 7.5 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 17.87 | 18.09 | 17.58 | 10.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 24.65 | 25.87 | 25.14 | 47.2 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 4.42 | 4.44 | 4.19 | 8.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 20.82 | 21.05 | 19.42 | 10.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 23.1 | 24.28 | 22.78 | 43.1 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 1.86 | 1.91 | 1.66 | 8.0 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.44 | 1.45 | 1.25 | 4.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 14.43 | 14.6 | 14.19 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 1.88 | 1.93 | 1.65 | 8.0 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 2.85 | 2.87 | 2.47 | 4.5 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 14.61 | 14.73 | 14.39 | 11.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 13.6 | 28.06 | 9.91 | 9.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 12.49 | 13.46 | 9.75 | 9.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 32.75 | 33.31 | 28.26 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 63.86 | 127.71 | 36.1 | 12.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 13.37 | 20.41 | 10.12 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 15.16 | 16.69 | 13.42 | 5.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 3.73 | 3.75 | 3.56 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 3.72 | 3.81 | 3.57 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 2.23 | 2.27 | 2.02 | 5.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 4.35 | 4.45 | 5.85 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 2.67 | 2.68 | 2.44 | 5.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.21 | 3.24 | 3.18 | 7.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.21 | 3.22 | 3.17 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.6 | 1.62 | 1.38 | 5.2 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 126 | 134 | 15.14 | 15.17 | 14.24 | 9.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.29 | 10.33 | 10.05 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 11.95 | 12.14 | 14.15 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 11.66 | 11.7 | 12.63 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 124 | 132 | 15.12 | 15.16 | 14.32 | 10.0 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 10.36 | 10.5 | 10.11 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 12.04 | 12.11 | 14.12 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 11.68 | 11.78 | 12.65 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 15.92 | 16.95 | 37.81 | 10.9 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 13.73 | 14.04 | 34.28 | 10.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 17.45 | 18.82 | 47.38 | 5.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 31.24 | 31.53 | 55.57 | 36.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 53.62 | 54.05 | 52.45 | 2.8 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 51.33 | 51.4 | 50.02 | 2.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 4.06 | 4.1 | 3.88 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 3.98 | 4.02 | 3.79 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.28 | 2.31 | 2.07 | 7.2 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.3 | 3.3 | 2.15 | 2.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.45 | 2.53 | 2.3 | 4.9 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 3.98 | 3.99 | 3.76 | 9.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 3.9 | 4.15 | 3.77 | 8.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 3.92 | 3.97 | 3.73 | 8.6 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 1.57 | 1.59 | 1.4 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 16.6 | 16.66 | 16.4 | 11.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.84 | 1.87 | 1.61 | 7.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.26 | 3.27 | 2.02 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 17.39 | 17.78 | 17.27 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 23.87 | 24.79 | 24.42 | 45.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.48 | 4.53 | 4.22 | 8.4 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 19.43 | 19.69 | 19.13 | 11.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 26.51 | 28.44 | 27.51 | 48.6 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 10.1 | 10.24 | 9.79 | 10.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 33.64 | 34.07 | 31.96 | 12.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 36.62 | 36.94 | 35.57 | 47.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 1.89 | 1.94 | 1.67 | 8.1 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.48 | 1.51 | 1.28 | 4.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 14.68 | 14.75 | 14.51 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 8.67 | 8.68 | 8.4 | 9.5 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 17.52 | 17.7 | 17.1 | 6.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 21.71 | 21.89 | 21.45 | 13.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 125.67 | 315.65 | 110.64 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 123.98 | 255.9 | 112.81 | 11.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 252.02 | 305.26 | 164.46 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 744.26 | 2528.52 | 232.28 | 12.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 191.74 | 197.84 | 104.29 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 186.21 | 213.05 | 132.33 | 5.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 14.27 | 14.42 | 18.71 | 7.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 13.91 | 14.64 | 18.89 | 7.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 12.97 | 13.08 | 17.23 | 6.0 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 19.13 | 19.21 | 29.15 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 15.86 | 16.36 | 20.22 | 6.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.97 | 4.0 | 4.67 | 7.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.98 | 4.0 | 4.65 | 7.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.33 | 2.37 | 2.43 | 6.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 136 | 144 | 20.98 | 21.05 | 19.97 | 9.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 13.18 | 13.21 | 12.86 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 14.86 | 15.23 | 17.18 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 14.66 | 14.79 | 15.95 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 138 | 146 | 21.01 | 21.05 | 19.97 | 9.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 13.27 | 13.45 | 12.96 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 15.12 | 15.23 | 17.52 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 14.6 | 14.69 | 15.92 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 4.06 | 4.3 | 3.88 | 9.5 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.62 | 3.85 | 3.5 | 9.2 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 12.06 | 16.47 | 11.27 | 10.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 22.78 | 23.55 | 17.26 | 15.0 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 12.96 | 13.46 | 11.24 | 10.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 6.07 | 6.31 | 6.01 | 5.3 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 3.28 | 3.35 | 2.99 | 8.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 2.87 | 2.98 | 2.67 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 6.74 | 7.02 | 5.17 | 10.5 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 6.59 | 7.28 | 5.19 | 10.7 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 4.91 | 5.28 | 3.28 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.01 | 2.17 | 1.8 | 7.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.05 | 5.44 | 3.72 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 5.03 | 5.5 | 3.9 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 4.69 | 4.74 | 4.45 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 4.45 | 4.51 | 4.29 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 2.89 | 2.92 | 2.67 | 5.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 8.53 | 9.43 | 7.42 | 9.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 5.76 | 5.81 | 7.21 | 8.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 3.38 | 3.49 | 3.15 | 5.3 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 9.3 | 9.46 | 7.76 | 9.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.6 | 3.63 | 3.45 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.33 | 3.54 | 3.38 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.64 | 1.69 | 1.42 | 5.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 8.87 | 10.56 | 7.63 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 126 | 134 | 15.28 | 15.31 | 14.75 | 9.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 20.31 | 28.21 | 18.52 | 14.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 20.39 | 21.19 | 21.13 | 11.5 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 31.19 | 31.89 | 29.76 | 14.7 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.87 | 11.03 | 10.58 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 15.37 | 16.4 | 36.88 | 10.8 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 12.82 | 13.29 | 33.67 | 9.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 61.98 | 117.92 | 62.48 | 15.6 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 137.27 | 177.2 | 97.35 | 21.5 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 74.75 | 150.52 | 70.2 | 15.6 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 16.92 | 17.54 | 47.89 | 5.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 4.74 | 4.83 | 4.47 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 4.3 | 4.32 | 4.13 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 7.25 | 15.57 | 6.02 | 10.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 7.66 | 8.79 | 6.63 | 11.7 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 6.26 | 6.67 | 4.76 | 9.4 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.08 | 2.12 | 1.84 | 7.7 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.43 | 5.65 | 3.95 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 5.15 | 5.49 | 3.8 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 8.13 | 9.3 | 12.68 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 7.35 | 8.19 | 12.26 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 5.63 | 5.84 | 10.23 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 13.44 | 13.99 | 16.06 | 9.4 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 14.44 | 14.9 | 25.29 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 9.11 | 10.56 | 14.14 | 6.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 17.32 | 18.96 | 20.68 | 13.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.74 | 5.22 | 5.36 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.14 | 4.27 | 4.87 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.38 | 2.43 | 2.45 | 5.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 11.87 | 17.46 | 10.19 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 136 | 144 | 21.16 | 21.22 | 20.36 | 10.0 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 27.21 | 28.5 | 27.44 | 16.1 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 37.64 | 39.79 | 43.81 | 16.7 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 242.68 | 245.02 | 240.68 | 16.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 13.82 | 13.97 | 14.19 | 9.2 | 100% | Full runner output | Reference |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 116 | 124 | 326.07 | 327.92 | 328.45 | 31.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 190 | 193 | 325.02 | 326.9 | 326.07 | 31.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 407 | 411 | 314.87 | 322.87 | 317.3 | 31.7 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 119 | 125 | 26.34 | 27.32 | 35.84 | 17.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 217 | 221 | 37.92 | 39.82 | 47.65 | 17.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,006 | 3,008 | 23.37 | 23.41 | 34.0 | 17.3 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 96.23 | 96.8 | 112.95 | 50.0 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 95.02 | 95.91 | 108.29 | 50.0 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 788.23 | 809.82 | 1594.54 | 246.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 792.99 | 793.31 | 1577.58 | 247.9 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 771.81 | 777.39 | 1569.31 | 246.8 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 173.55 | 175.4 | 224.24 | 85.3 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 184.0 | 186.41 | 227.04 | 85.4 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 127 | 129 | 168.93 | 169.13 | 214.61 | 86.1 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 723 | 730 | 1559.17 | 1563.67 | 4429.29 | 127.2 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 42 | 47 | 1551.95 | 1571.69 | 4423.55 | 125.4 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,411 | 1,414 | 1539.08 | 1551.14 | 4422.19 | 126.3 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 157 | 163 | 890.87 | 894.98 | 2183.42 | 132.4 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 881.43 | 888.37 | 2159.38 | 134.5 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 108 | 113 | 881.85 | 889.75 | 2169.08 | 135.3 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,505 | 1,508 | 794.59 | 795.24 | 2052.17 | 135.5 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 879.1 | 887.73 | 2134.21 | 135.4 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 133 | 175 | 678.47 | 694.23 | 876.0 | 222.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 144 | 257 | 771.51 | 790.15 | 1303.41 | 225.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 144 | 263 | 758.18 | 762.76 | 1249.24 | 224.9 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 407.22 | 433.22 | 702.95 | 221.9 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 564.72 | 607.6 | 807.53 | 221.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 621.66 | 686.62 | 1090.69 | 223.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 592.99 | 605.19 | 1032.47 | 223.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 104.33 | 104.41 | 2.37 | 7.2 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 418.46 | 518.62 | 686.0 | 220.6 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 153 | 185 | 618.62 | 676.19 | 1079.09 | 221.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 159 | 193 | 588.87 | 672.32 | 985.79 | 222.9 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 396.44 | 399.11 | 704.0 | 221.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 620.47 | 625.6 | 1111.23 | 222.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 597.61 | 613.46 | 1079.18 | 222.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 410.12 | 411.68 | 728.0 | 221.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 608.57 | 656.45 | 1087.18 | 223.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 597.99 | 612.39 | 1074.42 | 224.1 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 3.44 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 7.77 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 2.59 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 7.96 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 32.7 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 33.84 | — | — | — | Reported | Timing only | Reference |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 5.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 5.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 9.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 22.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 42.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 5.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 65.39 | 67.16 | 40.65 | 4.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 66.84 | 68.11 | 40.51 | 4.6 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 183.43 | 191.97 | 156.02 | 12.9 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 376.78 | 380.95 | 358.27 | 42.3 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 8.12 | 8.79 | 4.93 | 5.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 40.4 | 42.42 | 37.2 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 27.57 | 28.81 | 24.12 | 14.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 8.04 | 8.63 | 5.11 | 5.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 35.96 | 36.53 | 32.01 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 48.45 | 49.77 | 45.04 | 17.6 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 26.44 | 28.81 | 23.91 | 14.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 69 | 75 | 9.59 | 12.43 | 7.36 | 3.6 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 63 | 80 | 26.6 | 26.95 | 21.05 | 1.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 13.86 | 14.95 | 9.62 | 3.8 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 36.86 | 47.69 | 33.48 | 1.9 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 53 | 62 | 18.18 | 43.54 | 11.19 | 3.8 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 0 | 11 | 20011.8 | 20022.03 | 112.08 | 22.6 | FAILED in 8 of 8 runs | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 172.18 | 244.75 | 113.3 | 45.6 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 918.34 | 994.58 | 8.97 | 3.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1233.87 | 1257.39 | 54.88 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 927.52 | 1000.13 | 96.23 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 990.39 | 1014.0 | 106.08 | 25.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 951.01 | 996.26 | 111.85 | 25.4 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 157 | 199 | 2148.67 | 2278.35 | 2206.8 | 190.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 3769.11 | 4127.25 | 4411.97 | 187.5 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1385.77 | 1389.34 | 1868.28 | 188.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1854.92 | 1887.92 | 2075.32 | 182.3 | 100% | Page probe | Reference |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 9.82 | 9.9 | 8.32 | 6.0 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 9.58 | 10.0 | 7.67 | 5.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 12.83 | 14.86 | 9.05 | 4.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 13.74 | 14.23 | 15.29 | 8.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 11.53 | 13.69 | 10.93 | 1.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 11.63 | 12.31 | 9.69 | 1.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 6.13 | 6.9 | 4.62 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 6.34 | 6.56 | 4.77 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 4.24 | 4.52 | 2.4 | 1.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 4.66 | 5.47 | 3.36 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 5.86 | 6.24 | 4.24 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 7.26 | 7.42 | 5.33 | 5.6 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 7.06 | 7.36 | 5.12 | 5.6 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 7.16 | 7.4 | 5.16 | 5.6 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 5.25 | 5.44 | 3.34 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 26.96 | 28.17 | 24.23 | 14.0 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.06 | 6.23 | 4.05 | 4.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 6.16 | 6.24 | 4.17 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 27.78 | 28.83 | 24.89 | 14.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 46.26 | 47.33 | 45.2 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 7.27 | 16.82 | 5.2 | 4.1 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 44.29 | 46.39 | 34.18 | 14.5 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 52.37 | 69.72 | 49.89 | 43.5 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 12.53 | 13.89 | 10.68 | 5.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 34.77 | 56.14 | 32.11 | 14.4 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 51.2 | 57.61 | 46.6 | 41.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 9.2 | 12.46 | 6.28 | 4.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 19.23 | 20.42 | 14.48 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 42.45 | 43.25 | 34.11 | 14.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 10.2 | 11.15 | 6.74 | 4.8 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 39.44 | 41.71 | 31.0 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 37.97 | 43.14 | 34.27 | 14.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 30.29 | 40.99 | 27.04 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 30.88 | 42.79 | 30.13 | 6.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 54.04 | 61.16 | 49.68 | 15.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 83.18 | 92.73 | 70.28 | 16.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 36.67 | 73.43 | 34.02 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 41.02 | 43.12 | 33.98 | 4.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 17.13 | 20.85 | 14.68 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 17.66 | 21.26 | 14.73 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 12.14 | 18.42 | 10.31 | 8.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 22.06 | 24.67 | 27.25 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 13.09 | 15.74 | 11.74 | 8.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 22.36 | 60.26 | 18.88 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 21.13 | 25.37 | 17.5 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 14.56 | 16.87 | 10.84 | 8.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 126 | 134 | 37.73 | 45.3 | 31.78 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 26.97 | 34.06 | 25.57 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 34.11 | 42.14 | 33.4 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 29.44 | 41.48 | 32.88 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 124 | 132 | 43.38 | 52.03 | 35.94 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 26.35 | 37.64 | 23.86 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 35.12 | 41.1 | 31.18 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 32.91 | 37.54 | 30.23 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 51.33 | 64.38 | 107.74 | 7.8 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 51.11 | 53.82 | 109.2 | 6.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 52.04 | 57.13 | 111.01 | 5.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 66.03 | 81.99 | 135.22 | 39.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 778.71 | 805.27 | 761.95 | 1.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 775.03 | 809.83 | 778.04 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 13.08 | 15.96 | 8.79 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.28 | 14.16 | 8.24 | 6.1 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 7.81 | 8.36 | 3.31 | 1.4 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 14.74 | 20.37 | 10.63 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 10.06 | 11.71 | 6.1 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 12.46 | 14.24 | 8.96 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 12.74 | 15.5 | 9.01 | 6.0 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 10.67 | 14.85 | 8.58 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 10.85 | 12.81 | 7.27 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 36.59 | 37.78 | 29.94 | 15.0 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 11.58 | 12.93 | 7.52 | 4.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 13.04 | 14.51 | 8.62 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 45.33 | 49.91 | 39.24 | 14.3 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 72.16 | 82.55 | 65.22 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 14.48 | 16.75 | 10.36 | 6.0 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 43.37 | 47.88 | 39.56 | 15.4 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 62.79 | 73.35 | 57.19 | 44.5 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 19.39 | 26.77 | 17.71 | 8.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 48.46 | 56.81 | 46.6 | 15.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 69.33 | 78.59 | 63.71 | 45.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 6.8 | 10.05 | 5.05 | 4.9 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 15.14 | 19.91 | 12.98 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 31.39 | 44.29 | 29.78 | 14.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 16.94 | 19.49 | 13.27 | 7.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 48.32 | 52.78 | 41.06 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 41.24 | 46.5 | 37.12 | 16.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 347.07 | 383.45 | 503.56 | 8.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 396.61 | 439.69 | 504.84 | 8.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 318.43 | 351.23 | 297.48 | 15.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 700.61 | 792.54 | 531.14 | 16.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 419.21 | 505.4 | 391.18 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 348.61 | 375.42 | 410.51 | 5.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 31.41 | 35.53 | 40.88 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 36.73 | 39.15 | 44.34 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 31.15 | 32.4 | 37.82 | 8.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 46.62 | 59.02 | 85.83 | 8.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 31.46 | 35.16 | 40.17 | 8.8 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 17.92 | 20.41 | 17.31 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 19.49 | 21.69 | 18.6 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 13.21 | 14.65 | 11.27 | 8.6 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 136 | 144 | 50.74 | 57.35 | 45.58 | 12.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 33.35 | 36.98 | 28.39 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 41.46 | 50.04 | 46.81 | 12.7 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 40.43 | 42.75 | 46.07 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 138 | 146 | 51.59 | 57.7 | 44.65 | 12.7 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 34.75 | 41.85 | 30.06 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 39.14 | 47.49 | 43.8 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 40.8 | 42.23 | 43.7 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 9.42 | 9.59 | 7.38 | 6.0 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 9.38 | 9.92 | 8.24 | 5.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 27.32 | 29.32 | 18.91 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 33.87 | 40.86 | 31.54 | 12.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 26.45 | 32.23 | 25.88 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 15.46 | 17.34 | 8.1 | 4.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 6.65 | 8.32 | 5.56 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 6.63 | 7.97 | 5.01 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 10.02 | 11.65 | 7.78 | 12.0 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.88 | 11.03 | 7.58 | 12.1 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 9.02 | 9.63 | 6.74 | 10.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.27 | 5.39 | 3.63 | 4.0 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.95 | 9.12 | 6.74 | 11.0 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 9.27 | 9.37 | 6.73 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 13.49 | 20.55 | 12.72 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 13.57 | 20.32 | 12.66 | 7.8 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 9.39 | 9.77 | 7.61 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 15.79 | 21.82 | 14.61 | 11.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 16.73 | 18.94 | 27.74 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 10.46 | 12.94 | 10.45 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 16.85 | 17.24 | 15.11 | 11.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 14.54 | 14.89 | 12.21 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 14.45 | 14.67 | 12.32 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 9.42 | 9.98 | 7.56 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 25.26 | 25.33 | 21.77 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 126 | 134 | 33.81 | 39.58 | 25.65 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 30.43 | 32.89 | 27.35 | 12.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 32.44 | 33.23 | 30.3 | 12.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 45.61 | 49.28 | 44.19 | 12.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 21.29 | 23.63 | 19.66 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 60.18 | 64.78 | 101.97 | 7.8 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 54.04 | 57.62 | 94.55 | 6.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 70.36 | 70.52 | 116.94 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 235.33 | 243.03 | 231.94 | 17.3 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 208.19 | 210.54 | 200.51 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 55.9 | 61.05 | 105.13 | 5.0 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 7.54 | 7.78 | 5.79 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 6.82 | 7.35 | 5.45 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 9.42 | 10.45 | 7.12 | 12.6 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.96 | 10.9 | 7.5 | 12.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.93 | 9.8 | 6.63 | 10.9 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.17 | 5.36 | 3.71 | 4.0 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.93 | 9.14 | 6.59 | 11.0 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.96 | 9.61 | 6.76 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 20.92 | 21.5 | 28.6 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 20.69 | 22.55 | 30.29 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 16.54 | 17.54 | 26.42 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 22.9 | 24.31 | 31.71 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 32.49 | 33.84 | 57.31 | 8.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 21.24 | 21.73 | 29.19 | 8.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 27.86 | 28.37 | 34.92 | 11.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 15.08 | 16.9 | 14.37 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 16.8 | 22.09 | 16.5 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 11.15 | 11.43 | 9.07 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 26.32 | 28.78 | 24.44 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 136 | 144 | 42.51 | 51.62 | 34.78 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 43.18 | 46.38 | 37.41 | 12.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 48.92 | 53.66 | 50.65 | 14.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 326.31 | 337.87 | 318.73 | 13.5 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 25.96 | 33.16 | 23.04 | 12.7 | 100% | Full runner output | Reference |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 116 | 124 | 287.02 | 362.16 | 316.21 | 36.4 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 286.89 | 341.63 | 307.24 | 36.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 433 | 437 | 279.09 | 309.98 | 296.7 | 36.3 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 119 | 125 | 55.76 | 56.27 | 52.32 | 20.7 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 214 | 218 | 52.65 | 55.97 | 59.26 | 20.7 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,038 | 3,040 | 46.36 | 47.92 | 47.58 | 20.7 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 130.88 | 135.72 | 140.32 | 42.1 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 115.32 | 124.46 | 127.77 | 42.2 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 728.77 | 739.14 | 1624.46 | 264.7 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 712.68 | 714.7 | 1586.24 | 258.9 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 732.8 | 734.16 | 1625.85 | 255.7 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 205.8 | 210.04 | 265.13 | 79.0 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 198.76 | 201.47 | 281.07 | 78.8 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 202 | 204 | 186.02 | 192.45 | 257.52 | 79.2 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 772 | 779 | 2169.22 | 2305.06 | 4722.09 | 104.7 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 67 | 72 | 2544.72 | 2576.24 | 5232.74 | 102.6 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,513 | 1,516 | 2249.53 | 2308.01 | 4911.88 | 103.6 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 157 | 163 | 1107.39 | 1153.88 | 1878.18 | 126.7 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 967.15 | 1058.32 | 1783.04 | 123.0 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 108 | 113 | 961.55 | 989.07 | 1811.22 | 126.3 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,579 | 1,582 | 807.67 | 840.7 | 1665.85 | 126.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 979.23 | 1097.97 | 1826.36 | 127.3 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 156 | 198 | 2309.97 | 2466.37 | 2325.51 | 190.9 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 236 | 349 | 2711.4 | 2929.39 | 2656.31 | 189.7 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 236 | 355 | 2952.23 | 3127.83 | 2714.12 | 190.4 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1247.79 | 1265.64 | 1791.15 | 190.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1500.24 | 1517.73 | 1892.56 | 187.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 2125.02 | 2487.22 | 2535.53 | 189.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1849.19 | 1865.9 | 2188.92 | 189.3 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 217.57 | 262.47 | 17.06 | 7.8 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 1156.0 | 1257.34 | 1664.19 | 188.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 160 | 192 | 1878.01 | 1934.11 | 2165.95 | 189.1 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 159 | 193 | 1881.62 | 1922.9 | 2105.36 | 188.0 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1152.13 | 1198.03 | 1653.17 | 188.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1917.84 | 1935.0 | 2360.92 | 190.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1859.94 | 1930.42 | 2098.92 | 188.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1477.54 | 1846.46 | 2063.76 | 190.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1933.63 | 1938.51 | 2284.66 | 188.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1691.44 | 1703.94 | 2133.41 | 187.8 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 11.74 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 14.01 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 16.36 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 21.76 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 142.42 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 199.15 | — | — | — | Reported | Timing only | Reference |

## Windows · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 13.56 | 14.49 | 14.58 | 1.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 2,026 | 2,032 | 12.38 | 13.19 | 16.67 | 1.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 2,026 | 2,033 | 10.9 | 11.19 | 23.96 | 11.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 14.22 | 15.07 | 17.71 | 1.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,107 | 1,124 | 12.58 | 13.51 | 16.67 | 1.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,107 | 1,125 | 11.83 | 13.49 | 16.67 | 11.4 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 13.45 | 14.97 | 26.04 | 1.7 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 512 | 518 | 12.34 | 14.38 | 25.0 | 1.6 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 512 | 519 | 10.24 | 11.04 | 18.75 | 11.2 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 13.25 | 13.81 | 16.67 | 1.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 592 | 598 | 12.19 | 13.45 | 14.58 | 1.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 592 | 599 | 10.58 | 11.75 | 19.79 | 11.6 | 17/17 runs | Matching line counts | Matched |

## Windows · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 53.83 | 58.4 | 177.08 | 2.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 41,732 | 41,738 | 63.67 | 73.92 | 200.0 | 2.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 41,732 | 41,739 | 63.12 | 64.91 | 215.62 | 12.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 55.05 | 59.89 | 169.79 | 2.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 23,333 | 23,350 | 63.89 | 71.91 | 209.38 | 2.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 23,333 | 23,351 | 64.05 | 66.76 | 229.17 | 12.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 53.7 | 64.7 | 159.38 | 2.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 10,865 | 10,871 | 63.82 | 70.65 | 216.67 | 2.4 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 10,865 | 10,872 | 53.82 | 56.87 | 179.17 | 11.7 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 55.47 | 66.26 | 167.71 | 2.5 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 12,465 | 12,471 | 65.31 | 97.22 | 226.04 | 2.3 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 12,465 | 12,472 | 57.91 | 73.57 | 196.88 | 12.0 | 17/17 runs | Matching line counts | Matched |

## Windows · Log summary · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Generic test log (5,000 tests, 3 failures) | bykit run -- | 8 | 138 | 146 | 39.34 | 43.29 | — | — | 9/9 runs | Failure summary | Reference |
| Generic test log (5,000 tests, 3 failures) | raw output | 4 | 108,040 | 108,044 | 23.39 | 23.62 | — | — | 9/9 runs | Full runner output | Reference |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 19 | 31 | 16.17 | 16.7 | 2.23 | 1.2 | 1/1 files | File edits | Reference |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 18.11 | 18.66 | 13.39 | 47.2 | 0/1 files | File edits | Reference |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 402 | 414 | 10.45 | 10.56 | 4.46 | 1.8 | 9/9 runs | Method body | Matched |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 30.94 | 31.11 | 20.09 | 4.1 | 9/9 runs | Method body | Matched |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 10 | 24 | 351.08 | 380.92 | 87.05 | 1.8 | 200/200 files | File edits | Matched |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 880.04 | 884.06 | 191.96 | 2.2 | 200/200 files | File edits | Matched |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1480.22 | 1545.98 | 2293.75 | 40.2 | 4/4 files | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 245 | 389 | 3396.11 | 3490.69 | 4784.38 | 123.4 | 4/4 files | Screenshots | Reference |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 1267.2 | 1288.5 | 1953.12 | 39.6 | 100% | Page probe | Reference |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 459 | 546 | 4633.74 | 4645.89 | 5521.88 | 123.1 | 100% | Page probe | Reference |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 1370.46 | 1379.41 | 2000.0 | 38.6 | 100% | Network trace | Reference |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 292 | 378 | 3614.11 | 3637.15 | 5021.88 | 122.6 | 100% | Network trace | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1224.48 | 1303.34 | 2109.38 | 39.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 286 | 373 | 3503.39 | 3575.09 | 5078.12 | 123.8 | 100% | Accessibility tree | Reference |

## Linux · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 3.62 | 3.85 | 3.45 | 9.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 5.47 | 5.92 | 5.45 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 2.06 | 2.36 | 3.29 | 6.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 3.84 | 4.09 | 3.67 | 9.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 5.75 | 6.17 | 5.7 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 2.27 | 2.43 | 3.54 | 6.4 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 3.67 | 3.8 | 3.43 | 9.3 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 5.25 | 6.26 | 5.83 | 5.2 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 2.12 | 2.43 | 3.56 | 6.0 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 3.63 | 3.68 | 3.4 | 9.3 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 4.91 | 5.78 | 5.68 | 5.3 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 2.26 | 2.28 | 4.05 | 6.3 | 17/17 runs | Matching line counts | Matched |

## Linux · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 13.32 | 14.43 | 34.32 | 9.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 16.59 | 17.92 | 46.73 | 5.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 8.6 | 9.02 | 28.0 | 6.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 13.39 | 14.19 | 34.64 | 9.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 16.92 | 18.09 | 46.37 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 8.93 | 9.19 | 28.98 | 7.4 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 12.4 | 13.47 | 32.67 | 9.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 18.16 | 19.01 | 50.61 | 5.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 9.19 | 9.36 | 30.49 | 6.9 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 12.55 | 13.46 | 33.0 | 9.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 18.02 | 19.08 | 51.63 | 5.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 11.12 | 11.26 | 38.0 | 7.3 | 17/17 runs | Matching line counts | Matched |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 7.36 | 7.69 | 12.47 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 7.42 | 7.48 | 11.89 | 7.3 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 5.78 | 5.87 | 10.0 | 6.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 13.15 | 14.91 | 15.84 | 9.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | tokf run git diff --name-only | 8 | 450 | 458 | 13.81 | 14.95 | 17.38 | 14.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 12.54 | 16.01 | 24.24 | 7.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 9.36 | 9.47 | 13.63 | 6.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 18.08 | 19.33 | 20.79 | 14.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | tokf run git diff --numstat | 8 | 819 | 827 | 15.64 | 15.93 | 19.34 | 13.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.29 | 4.35 | 5.0 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.14 | 4.2 | 4.79 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.35 | 2.38 | 2.42 | 5.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 11.09 | 11.25 | 10.15 | 10.2 | 0/9 runs | Unified patch | Reference |
| Unified patch (one changed file) | tokf run git diff -- src/features/badge0/Table107.tsx | 15 | 54 | 69 | 10.57 | 10.78 | 8.92 | 13.9 | 0/9 runs | Unified patch | Reference |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 116 | 127 | 328.51 | 340.91 | 333.01 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 409 | 417 | 318.62 | 320.89 | 319.02 | 31.7 | 100% | Full runner output | Reference |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 215 | 225 | 327.01 | 335.44 | 328.83 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 190 | 199 | 327.9 | 329.87 | 329.06 | 31.6 | 100% | Filtered diagnostics | Reference |

## macOS · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 10.64 | 13.39 | 8.74 | 6.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 17.21 | 27.19 | 11.14 | 4.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 8.81 | 13.96 | 9.94 | 4.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 12.03 | 17.43 | 10.4 | 6.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 16.87 | 23.04 | 10.06 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 8.52 | 12.16 | 9.44 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 13.9 | 17.59 | 11.67 | 5.9 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 20.1 | 24.67 | 14.58 | 4.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 9.54 | 13.93 | 11.27 | 4.2 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 11.59 | 15.54 | 9.92 | 5.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 13.2 | 21.76 | 11.34 | 4.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 8.64 | 11.52 | 9.89 | 4.6 | 17/17 runs | Matching line counts | Matched |

## macOS · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 56.49 | 67.12 | 89.44 | 6.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 55.18 | 76.26 | 107.28 | 5.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 29.46 | 41.94 | 80.5 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 59.7 | 72.24 | 102.89 | 7.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 61.86 | 75.28 | 115.92 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 40.02 | 53.38 | 104.39 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 57.81 | 88.68 | 97.53 | 6.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 67.61 | 85.95 | 126.26 | 5.0 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 35.86 | 48.23 | 97.02 | 4.9 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 44.85 | 71.89 | 86.0 | 6.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 57.63 | 80.27 | 117.62 | 5.0 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 33.26 | 55.03 | 86.04 | 5.1 | 17/17 runs | Matching line counts | Matched |
