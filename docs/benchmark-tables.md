# Bykit benchmark tables

Bykit 0.4.24 · Windows x64 locally, Linux x64 and macOS arm64 on GitHub Actions · 2026-12-14 · 827 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 17.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 15.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 43.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 39.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 55.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 29.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 237.0 | — | — | — | Reported | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 209.59 | 281.07 | 98.21 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 282.82 | 291.97 | 113.84 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 329.47 | 416.35 | 263.39 | 5.9 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 536.57 | 562.28 | 439.73 | 19.1 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 28.48 | 31.16 | 15.62 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 71.13 | 71.73 | 58.04 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 56.01 | 96.61 | 46.88 | 6.3 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 23.88 | 106.45 | 13.39 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 57.94 | 58.9 | 49.11 | 7.8 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 73.73 | 76.32 | 64.73 | 9.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 48.0 | 49.05 | 44.64 | 6.2 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 39.49 | 39.86 | 31.25 | 2.5 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 1403.9 | 1432.0 | 799.11 | 112.6 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 58.1 | 64.21 | 64.73 | 6.9 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 197.75 | 212.04 | 82.59 | 2.6 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1525.5 | 1641.43 | 850.45 | 112.6 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only | Release port | Reference |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 39 | 48 | 34.85 | 57.24 | 13.39 | 1.3 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 174.89 | 190.37 | 140.62 | 14.1 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 104.08 | 114.79 | 62.5 | 52.9 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 797.21 | 800.47 | 13.39 | 1.3 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1205.16 | 1283.84 | 194.2 | 6.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 876.41 | 984.03 | 419.64 | 6.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1342.88 | 1359.02 | 118.3 | 12.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1246.05 | 1263.42 | 120.54 | 12.6 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 143 | 185 | 1013.49 | 1015.22 | 2765.62 | 119.1 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 2114.56 | 2148.55 | 4428.12 | 131.5 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 524.46 | 602.99 | 1759.38 | 43.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1135.97 | 1228.46 | 2368.75 | 107.4 | 100% | Page probe | Reference |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 25.93 | 31.31 | 35.71 | 2.2 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 27.26 | 30.19 | 33.48 | 3.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 2,026 | 2,032 | 25.74 | 29.57 | 84.82 | 3.1 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 49.69 | 56.65 | 122.77 | 4.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 46.13 | 50.37 | 40.18 | 6.1 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 49.74 | 50.92 | 42.41 | 6.1 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 25.59 | 27.86 | 17.86 | 4.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 26.1 | 29.26 | 22.32 | 4.9 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 23.22 | 23.52 | 15.62 | 5.9 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 24.61 | 25.44 | 20.09 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 18.41 | 19.17 | 11.16 | 1.3 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 26.8 | 28.78 | 20.09 | 4.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 26.96 | 28.09 | 20.09 | 4.9 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 24.31 | 25.31 | 15.62 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 399 | 459 | 50.12 | 51.08 | 40.18 | 6.3 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 17.32 | 21.79 | 11.16 | 1.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 17.66 | 18.59 | 11.16 | 1.7 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 49.65 | 50.59 | 42.41 | 6.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 58.81 | 60.22 | 55.8 | 19.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 18.0 | 18.05 | 11.16 | 1.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 50.32 | 50.97 | 40.18 | 7.3 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 63.95 | 67.49 | 44.64 | 19.5 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 39.79 | 41.74 | 29.02 | 2.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 59.32 | 130.88 | 51.34 | 7.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 63.08 | 73.16 | 60.27 | 18.4 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 16.7 | 18.05 | 6.7 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 24.06 | 24.59 | 22.32 | 1.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 45.15 | 134.0 | 37.95 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 15.93 | 21.19 | 11.16 | 1.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 41.16 | 139.91 | 29.02 | 1.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 47.6 | 54.33 | 37.95 | 6.3 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 218 | 228 | 84.79 | 87.84 | 93.75 | 3.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 81.89 | 88.52 | 102.68 | 3.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 84.46 | 88.8 | 82.59 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 269.72 | 270.18 | 147.32 | 7.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 196.76 | 272.53 | 241.07 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 115.72 | 203.9 | 205.36 | 6.2 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 177.6 | 256.97 | 236.61 | 6.2 | all files identical | File edits | Matched |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 73.52 | 83.57 | 87.05 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 55.98 | 61.54 | 51.34 | 2.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 79.63 | 84.37 | 131.7 | 2.8 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 58.33 | 141.97 | 49.11 | 2.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 66.69 | 151.09 | 125.0 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 47.29 | 130.83 | 62.5 | 3.2 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 142 | 150 | 60.77 | 64.05 | 49.11 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 38.98 | 40.76 | 33.48 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 106.24 | 187.93 | 131.7 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 108.17 | 169.71 | 104.91 | 6.2 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 143 | 151 | 54.95 | 60.71 | 53.57 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 36.83 | 40.63 | 29.02 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 107.66 | 191.75 | 129.46 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 109.02 | 120.81 | 129.46 | 6.2 | Partial: 86% | Log excerpt | Reference |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 69.53 | 149.86 | 390.62 | 6.2 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 59.24 | 61.23 | 448.66 | 6.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 41,732 | 41,738 | 60.3 | 61.53 | 428.57 | 4.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 113.62 | 116.35 | 729.91 | 35.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 533.04 | 541.99 | 515.62 | 6.2 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 508.45 | 531.97 | 493.3 | 6.2 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 28.71 | 30.37 | 17.86 | 5.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 88.08 | 115.52 | 20.09 | 5.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 26.55 | 107.11 | 15.62 | 5.9 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 25.39 | 26.29 | 22.32 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 17.36 | 18.29 | 8.93 | 1.3 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 26.52 | 27.62 | 17.86 | 5.2 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 28.04 | 31.6 | 22.32 | 5.2 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 22.99 | 24.81 | 13.39 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 425 | 485 | 48.35 | 50.86 | 40.18 | 7.7 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 18.4 | 19.67 | 11.16 | 1.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 17.44 | 20.14 | 13.39 | 1.7 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 56.0 | 59.31 | 49.11 | 6.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 60.57 | 68.41 | 62.5 | 19.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 20.99 | 21.63 | 8.93 | 3.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 52.66 | 56.16 | 44.64 | 7.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 63.73 | 66.15 | 55.8 | 21.5 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 47.28 | 51.86 | 24.55 | 7.1 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 68.62 | 70.58 | 60.27 | 8.1 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 72.17 | 133.92 | 64.73 | 26.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 18.34 | 19.61 | 13.39 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 22.65 | 23.74 | 13.39 | 1.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 52.01 | 139.06 | 42.41 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 38.07 | 38.14 | 29.02 | 3.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 73.03 | 80.11 | 51.34 | 3.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 73.91 | 74.96 | 69.2 | 8.5 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 229 | 239 | 900.94 | 1033.17 | 1718.75 | 10.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 930.08 | 947.9 | 1475.45 | 10.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 592.01 | 624.92 | 546.88 | 7.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 4099.85 | 4244.09 | 1437.5 | 8.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 1634.85 | 1755.3 | 1613.84 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 275.03 | 340.52 | 678.57 | 6.2 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 1270.47 | 1564.52 | 1584.82 | 6.2 | all files identical | File edits | Matched |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 71.92 | 121.23 | 100.45 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 52.45 | 53.77 | 51.34 | 12.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 126.42 | 168.85 | 203.12 | 13.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 71.6 | 150.17 | 84.82 | 12.5 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 61.51 | 63.72 | 107.14 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 42.79 | 44.24 | 60.27 | 5.8 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 62.94 | 66.86 | 55.8 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 36.68 | 38.74 | 29.02 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 120.64 | 192.47 | 120.54 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 154.4 | 158.44 | 116.07 | 6.2 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 154 | 162 | 61.97 | 101.94 | 60.27 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 39.24 | 41.14 | 35.71 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 107.16 | 115.14 | 113.84 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 156.38 | 233.61 | 149.55 | 6.2 | Partial: 86% | Log excerpt | Reference |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 25.73 | 111.17 | 35.71 | 2.2 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 24.82 | 26.31 | 24.55 | 3.3 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 56.96 | 59.77 | 62.5 | 3.1 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 140.52 | 226.04 | 142.86 | 6.0 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 124.13 | 128.56 | 122.77 | 6.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 22.85 | 24.53 | 29.02 | 3.1 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 24.54 | 26.7 | 26.79 | 4.9 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 25.81 | 26.71 | 15.62 | 4.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 34.19 | 35.4 | 33.48 | 2.8 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 32.12 | 34.92 | 26.79 | 3.0 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 32.01 | 35.41 | 24.55 | 2.5 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 16.41 | 18.99 | 8.93 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 35.65 | 38.27 | 24.55 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 35.73 | 36.15 | 22.32 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 72.52 | 164.65 | 80.36 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 55.08 | 57.79 | 42.41 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 100.47 | 170.38 | 73.66 | 2.6 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 147.1 | 182.11 | 145.09 | 2.8 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 66.85 | 155.2 | 66.96 | 2.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 101.38 | 107.57 | 102.68 | 2.6 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 87.17 | 164.61 | 145.09 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 67.92 | 134.64 | 51.34 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 141.06 | 147.06 | 149.55 | 3.2 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 61.05 | 62.68 | 53.57 | 5.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 81.15 | 85.11 | 75.89 | 5.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 83.34 | 147.37 | 87.05 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 117.5 | 214.58 | 118.3 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 41.9 | 42.2 | 31.25 | 5.9 | 100% | Full runner output | Reference |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 63.3 | 70.47 | 348.21 | 5.9 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 54.34 | 67.97 | 395.09 | 6.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 121.84 | 143.44 | 401.79 | 4.4 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1148.05 | 1292.54 | 1031.25 | 8.7 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 989.79 | 1152.6 | 953.12 | 6.1 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 57.69 | 71.4 | 350.45 | 4.6 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 26.85 | 27.56 | 17.86 | 5.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 25.95 | 27.43 | 17.86 | 5.1 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 39.63 | 39.95 | 26.79 | 3.4 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 42.41 | 44.74 | 26.79 | 3.5 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 38.43 | 39.79 | 20.09 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 16.26 | 16.7 | 6.7 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 39.36 | 40.4 | 24.55 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 39.51 | 41.46 | 17.86 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 79.05 | 120.49 | 84.82 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 68.24 | 162.03 | 98.21 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 120.33 | 122.89 | 127.23 | 12.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 140.03 | 208.26 | 276.79 | 13.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 100.49 | 224.17 | 120.54 | 12.5 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 143.19 | 257.18 | 136.16 | 12.5 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 75.61 | 175.88 | 129.46 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 48.41 | 53.5 | 33.48 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 151.85 | 238.51 | 149.55 | 5.8 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 152 | 160 | 70.33 | 152.79 | 66.96 | 5.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 111.98 | 124.08 | 100.45 | 5.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 111.71 | 122.83 | 91.52 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 454.92 | 467.24 | 437.5 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 41.82 | 46.02 | 42.41 | 5.9 | 100% | Full runner output | Reference |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 134 | 142 | 1239.67 | 1324.88 | 1228.12 | 45.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 190 | 193 | 1328.33 | 1334.42 | 1225.0 | 45.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 448 | 452 | 1260.99 | 1275.44 | 1196.88 | 45.7 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 134 | 140 | 184.41 | 206.78 | 156.25 | 3.2 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 216 | 220 | 173.59 | 177.29 | 143.75 | 4.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 113.7 | 175.99 | 143.75 | 3.2 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 773.82 | 794.26 | 1509.38 | 228.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 753.88 | 758.98 | 1506.25 | 229.6 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 697.43 | 702.66 | 1443.75 | 228.6 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 331.67 | 332.27 | 384.38 | 87.6 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 439.7 | 457.45 | 450.0 | 87.3 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 163 | 165 | 308.7 | 323.02 | 346.88 | 87.8 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 154 | 161 | 980.66 | 984.71 | 5846.88 | 140.3 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 51 | 56 | 919.05 | 988.7 | 5965.62 | 139.1 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 720 | 723 | 798.61 | 958.5 | 6006.25 | 138.8 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 174 | 180 | 1921.31 | 2121.8 | 19559.38 | 118.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 546 | 550 | 2026.33 | 2211.16 | 19456.25 | 118.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 108 | 113 | 1979.76 | 2024.04 | 19406.25 | 118.1 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,700 | 1,703 | 1537.47 | 1589.87 | 19500.0 | 118.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 558 | 560 | 1842.12 | 1849.55 | 19731.25 | 118.5 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 142 | 184 | 1166.0 | 1176.22 | 2959.38 | 116.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 180 | 293 | 1671.63 | 1684.96 | 3925.0 | 127.7 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 180 | 299 | 1389.73 | 1498.13 | 3731.25 | 124.8 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 758.1 | 788.86 | 2096.88 | 90.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1000.74 | 1061.86 | 2703.12 | 103.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1153.16 | 1180.68 | 3412.5 | 109.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1009.22 | 1032.66 | 3275.0 | 106.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 144.58 | 229.84 | 90.62 | 3.5 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 749.53 | 749.97 | 2093.75 | 80.3 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 158 | 190 | 1075.51 | 1083.3 | 3450.0 | 111.8 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 157 | 191 | 982.71 | 992.73 | 3006.25 | 107.2 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 889.43 | 945.88 | 2587.5 | 100.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1169.74 | 1305.29 | 3690.62 | 108.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1068.52 | 1069.8 | 3425.0 | 107.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 925.48 | 948.22 | 2312.5 | 119.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1064.84 | 1470.52 | 3493.75 | 110.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 974.26 | 1008.97 | 3009.38 | 99.7 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 29.61 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 31.45 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 29.31 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 32.46 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 50.88 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 55.94 | — | — | — | Reported | Timing only | Reference |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.4 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 1.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 1.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 10.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 19.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 1.4 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 18.62 | 18.9 | 13.83 | 8.4 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 18.59 | 18.68 | 13.44 | 8.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 82.08 | 82.32 | 79.02 | 9.4 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 197.63 | 198.96 | 198.33 | 45.2 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 2.53 | 2.72 | 1.95 | 8.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 31.79 | 32.04 | 31.43 | 11.8 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 16.21 | 16.32 | 15.8 | 10.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 2.84 | 2.91 | 2.21 | 8.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 25.01 | 25.45 | 24.75 | 11.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 38.77 | 39.06 | 38.21 | 13.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 16.32 | 16.53 | 15.9 | 10.3 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 73 | 79 | 3.45 | 3.58 | 3.29 | 7.4 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 8.48 | 15.73 | 8.11 | 4.0 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 18.61 | 18.66 | 8.15 | 7.3 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 24.15 | 26.56 | 11.19 | 3.6 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 31 | 40 | 2.05 | 2.06 | 1.99 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 45.31 | 45.51 | 46.11 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 32.6 | 36.16 | 37.91 | — | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 755.16 | 755.26 | 4.07 | 7.5 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1024.92 | 1025.19 | 24.24 | 12.5 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 764.89 | 765.36 | 64.61 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 855.11 | 855.78 | 54.05 | 23.3 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 756.85 | 757.03 | 55.26 | 23.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 135 | 177 | 704.52 | 736.0 | 932.0 | 232.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1486.0 | 1507.28 | 2447.19 | 223.2 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 440.76 | 442.09 | 792.0 | 231.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 770.17 | 781.91 | 1114.0 | 220.1 | 100% | Page probe | Reference |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.19 | 3.23 | 4.4 | 9.4 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.48 | 3.55 | 3.32 | 9.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 4.81 | 5.84 | 5.27 | 5.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 2.49 | 2.67 | 3.86 | 5.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 3.83 | 3.85 | 2.7 | 2.5 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 3.76 | 3.79 | 2.61 | 2.5 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 7.99 | 8.1 | 7.8 | 11.2 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 7.91 | 7.95 | 7.7 | 11.3 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 2.24 | 2.33 | 2.06 | 7.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.39 | 2.43 | 1.26 | 2.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.38 | 2.41 | 2.19 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 7.95 | 8.06 | 7.79 | 10.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 7.98 | 8.05 | 7.76 | 11.0 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 1.31 | 1.36 | 1.13 | 2.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 15.76 | 15.85 | 15.51 | 10.5 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.8 | 1.84 | 1.56 | 8.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.27 | 2.48 | 2.05 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 17.57 | 17.65 | 17.21 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 24.19 | 25.17 | 24.74 | 45.0 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.94 | 2.06 | 1.68 | 7.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 17.45 | 17.83 | 17.29 | 10.6 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 25.46 | 26.22 | 26.05 | 47.2 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 4.59 | 4.63 | 4.26 | 8.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 20.52 | 20.96 | 19.44 | 10.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 23.56 | 24.9 | 23.16 | 43.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 1.74 | 1.75 | 1.52 | 8.7 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.45 | 1.49 | 1.27 | 4.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 14.72 | 15.14 | 14.59 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 1.73 | 1.82 | 1.54 | 8.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 2.77 | 2.83 | 2.4 | 4.6 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 14.42 | 14.49 | 14.23 | 11.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 218 | 228 | 12.29 | 18.34 | 10.35 | 9.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 12.88 | 13.51 | 10.06 | 9.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 32.68 | 33.47 | 28.25 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 48.95 | 49.66 | 35.32 | 12.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 13.06 | 13.22 | 9.79 | 3.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 15.17 | 15.67 | 13.27 | 5.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 3.83 | 3.85 | 3.33 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 2.22 | 2.24 | 2.02 | 5.3 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 5.0 | 5.03 | 5.73 | 7.8 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 2.65 | 2.72 | 2.46 | 5.4 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.96 | 3.96 | 4.45 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.58 | 1.63 | 1.38 | 5.4 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 133 | 141 | 14.72 | 14.83 | 13.93 | 9.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.46 | 10.65 | 10.27 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 12.12 | 12.44 | 14.37 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 11.83 | 11.98 | 12.83 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 130 | 138 | 14.48 | 14.53 | 13.59 | 9.4 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 10.34 | 10.46 | 10.14 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 11.95 | 12.1 | 14.1 | 9.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 11.62 | 11.74 | 12.61 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 19.07 | 19.76 | 44.53 | 11.1 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 15.28 | 15.43 | 40.16 | 9.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 16.22 | 17.37 | 46.8 | 5.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 34.29 | 34.46 | 58.57 | 36.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 55.17 | 55.72 | 54.07 | 2.8 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 52.6 | 53.15 | 51.42 | 2.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 10.36 | 10.39 | 10.14 | 11.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 10.32 | 10.35 | 10.16 | 11.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.31 | 2.39 | 2.09 | 7.2 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.28 | 3.29 | 2.13 | 2.6 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.44 | 2.52 | 2.27 | 4.9 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 10.44 | 10.69 | 10.27 | 11.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 10.44 | 10.5 | 10.18 | 11.0 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 1.62 | 1.64 | 1.44 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 16.63 | 17.02 | 16.54 | 11.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.75 | 1.89 | 1.57 | 7.8 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.21 | 2.25 | 2.03 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 17.55 | 17.68 | 17.25 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 24.5 | 25.4 | 24.67 | 45.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.76 | 4.8 | 4.47 | 8.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 19.63 | 19.79 | 19.29 | 11.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 27.48 | 27.91 | 27.66 | 48.7 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 14.42 | 14.78 | 12.89 | 13.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 32.7 | 33.19 | 31.59 | 11.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 37.07 | 38.53 | 36.64 | 47.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 1.76 | 1.82 | 1.55 | 8.9 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.48 | 1.5 | 1.28 | 4.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 14.55 | 14.67 | 14.33 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 9.03 | 9.28 | 8.84 | 10.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 17.94 | 18.18 | 17.59 | 6.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 21.85 | 22.13 | 21.67 | 13.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 229 | 239 | 137.74 | 200.4 | 128.75 | 13.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 134.71 | 173.9 | 128.41 | 13.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 247.9 | 250.7 | 163.81 | 11.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 490.76 | 496.44 | 224.84 | 12.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 182.43 | 184.37 | 103.28 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 174.34 | 177.45 | 132.07 | 5.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 8.27 | 8.34 | 11.7 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 6.12 | 6.18 | 10.2 | 6.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 11.89 | 12.93 | 22.76 | 7.6 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 9.53 | 9.76 | 13.75 | 6.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.05 | 4.08 | 6.06 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.35 | 2.37 | 2.43 | 6.2 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 142 | 150 | 20.25 | 20.32 | 19.25 | 10.0 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 13.3 | 13.37 | 13.05 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 15.02 | 15.14 | 17.29 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 14.65 | 14.74 | 15.95 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 146 | 154 | 19.2 | 20.16 | 18.98 | 9.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 13.37 | 13.43 | 13.15 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 14.74 | 14.88 | 17.02 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 14.63 | 14.79 | 16.04 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.76 | 4.21 | 4.98 | 9.2 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.74 | 4.11 | 3.64 | 8.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 12.38 | 13.13 | 11.07 | 10.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 23.11 | 24.39 | 17.26 | 14.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 13.55 | 14.88 | 11.76 | 10.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 5.56 | 6.07 | 6.13 | 5.4 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 9.13 | 9.36 | 8.87 | 11.1 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 8.41 | 8.56 | 8.3 | 11.3 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 6.93 | 7.32 | 5.56 | 10.5 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 6.22 | 7.23 | 4.77 | 10.7 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 5.08 | 5.29 | 3.51 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.93 | 3.28 | 1.7 | 7.9 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.67 | 6.33 | 3.54 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 4.86 | 5.25 | 3.63 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 6.5 | 6.67 | 5.61 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 3.83 | 4.57 | 3.78 | 5.4 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 10.19 | 10.67 | 8.51 | 9.4 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 7.29 | 7.79 | 8.22 | 7.7 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 4.16 | 4.58 | 4.09 | 5.3 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 9.6 | 10.6 | 8.77 | 9.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.44 | 4.57 | 5.12 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.67 | 1.7 | 1.51 | 5.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 9.38 | 10.22 | 7.48 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 135 | 143 | 14.77 | 14.88 | 14.25 | 9.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 20.38 | 21.72 | 19.2 | 14.7 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 21.76 | 23.17 | 21.65 | 11.5 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 32.92 | 34.59 | 31.86 | 14.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 11.01 | 11.25 | 10.77 | 9.2 | 100% | Full runner output | Reference |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 18.82 | 19.76 | 43.91 | 11.2 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 14.74 | 15.24 | 39.69 | 10.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 35.43 | 36.92 | 62.44 | 15.5 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 97.77 | 100.13 | 94.65 | 21.5 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 72.9 | 74.49 | 69.88 | 15.7 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 16.74 | 17.48 | 47.76 | 5.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 11.44 | 11.59 | 11.15 | 11.6 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 10.89 | 11.03 | 10.67 | 11.1 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.1 | 8.65 | 6.06 | 10.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 7.93 | 8.91 | 6.93 | 11.7 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 6.39 | 6.47 | 4.69 | 9.4 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.05 | 2.16 | 1.77 | 7.9 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.64 | 6.73 | 4.28 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 5.39 | 6.49 | 4.02 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 9.02 | 9.06 | 13.03 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 5.7 | 6.26 | 10.61 | 6.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 13.16 | 13.56 | 16.33 | 9.4 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 14.09 | 15.07 | 25.34 | 7.6 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 9.24 | 9.48 | 14.0 | 6.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 17.81 | 18.07 | 21.0 | 13.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 5.51 | 5.54 | 6.65 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.47 | 2.58 | 2.55 | 6.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 11.03 | 11.69 | 10.51 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 20.36 | 20.61 | 19.72 | 9.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 29.14 | 29.92 | 28.54 | 16.1 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 38.58 | 39.46 | 44.54 | 16.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 239.42 | 240.34 | 238.49 | 16.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 13.89 | 14.1 | 13.56 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 124 | 132 | 321.68 | 321.83 | 323.55 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 190 | 193 | 354.09 | 358.48 | 329.4 | 31.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 405 | 409 | 312.98 | 314.14 | 313.31 | 31.6 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 127 | 133 | 26.25 | 26.37 | 35.65 | 17.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 215 | 219 | 81.2 | 81.97 | 48.11 | 17.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,006 | 3,008 | 23.06 | 23.39 | 34.34 | 17.4 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 790.37 | 790.79 | 1586.44 | 246.9 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 820.89 | 824.43 | 1577.05 | 249.3 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 775.09 | 783.67 | 1566.95 | 247.8 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 174.77 | 174.86 | 224.55 | 86.2 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 108 | 113 | 178.35 | 180.55 | 223.62 | 85.1 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 121 | 123 | 169.66 | 170.83 | 220.33 | 86.6 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 724 | 731 | 1555.13 | 1577.86 | 4458.56 | 125.5 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 40 | 45 | 1548.47 | 1553.88 | 4438.58 | 124.1 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,403 | 1,406 | 1540.8 | 1560.23 | 4443.07 | 125.3 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 166 | 172 | 893.72 | 899.47 | 2205.23 | 136.5 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 903.83 | 903.97 | 2206.95 | 137.2 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 108 | 113 | 890.72 | 914.78 | 2189.94 | 135.8 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,500 | 1,503 | 811.97 | 820.26 | 2128.7 | 134.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 877.6 | 897.01 | 2188.19 | 135.0 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 131 | 173 | 672.11 | 703.55 | 966.0 | 232.5 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 136 | 249 | 806.58 | 821.18 | 1401.44 | 235.5 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 136 | 255 | 779.71 | 780.75 | 1396.3 | 234.9 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 441.42 | 442.56 | 781.29 | 231.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 483.04 | 616.66 | 859.28 | 230.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 656.12 | 735.49 | 1197.48 | 233.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 621.08 | 629.48 | 1132.53 | 232.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 104.33 | 104.35 | 2.3 | 7.3 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 458.28 | 470.56 | 740.0 | 231.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 158 | 190 | 637.36 | 657.81 | 1111.18 | 233.3 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 157 | 191 | 660.66 | 670.13 | 1047.0 | 231.9 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 431.79 | 442.35 | 782.0 | 232.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 641.91 | 642.81 | 1165.36 | 231.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 653.41 | 660.01 | 1156.49 | 231.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 447.89 | 499.27 | 758.0 | 231.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 658.17 | 672.17 | 1189.68 | 232.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 653.92 | 656.5 | 1205.07 | 232.8 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 3.64 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 10.06 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 3.05 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 11.52 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 34.83 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 50.25 | — | — | — | Reported | Timing only | Reference |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 8.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 7.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 13.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 29.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 55.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 5.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 72.83 | 84.06 | 41.38 | 4.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 65.75 | 74.29 | 40.8 | 4.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 203.41 | 224.61 | 170.15 | 13.1 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 424.5 | 449.37 | 378.15 | 42.1 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 8.1 | 10.15 | 5.09 | 4.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 46.4 | 48.17 | 41.7 | 15.6 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 29.5 | 29.76 | 26.34 | 14.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 8.51 | 9.05 | 5.18 | 4.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 38.99 | 40.75 | 34.79 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 52.35 | 54.43 | 48.85 | 17.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 29.08 | 29.86 | 25.86 | 14.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 69 | 75 | 7.88 | 8.8 | 5.66 | 3.5 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 63 | 80 | 24.99 | 27.99 | 21.27 | 1.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 75.01 | 103.03 | 8.84 | 3.6 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 35.95 | 37.44 | 33.53 | 1.9 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 54 | 63 | 12.07 | 20.51 | 9.03 | 3.6 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 0 | 11 | 20008.4 | 20020.81 | 79.27 | 22.7 | FAILED in 8 of 8 runs | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 108.64 | 111.46 | 83.84 | 45.5 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 936.89 | 958.78 | 7.5 | 3.8 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1310.33 | 1354.99 | 58.54 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 869.22 | 991.97 | 102.43 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 977.62 | 1024.98 | 98.22 | 25.1 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 999.45 | 1073.37 | 98.59 | 25.1 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 158 | 200 | 2611.54 | 2773.72 | 2732.29 | 192.5 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 4435.16 | 4704.71 | 4725.93 | 184.6 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1474.35 | 1675.93 | 2150.0 | 192.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 2084.22 | 2129.03 | 2233.23 | 180.3 | 100% | Page probe | Reference |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 20.8 | 21.67 | 10.36 | 6.1 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 19.89 | 20.09 | 9.29 | 5.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 18.11 | 24.28 | 8.63 | 4.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 26.47 | 27.68 | 13.54 | 8.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 14.99 | 15.78 | 10.86 | 1.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 14.45 | 18.13 | 10.57 | 1.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 15.14 | 19.12 | 11.33 | 8.3 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 15.6 | 16.94 | 11.16 | 8.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 6.95 | 7.06 | 2.77 | 1.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 8.51 | 8.9 | 4.36 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 9.43 | 9.91 | 5.38 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 458 | 470 | 12.02 | 12.6 | 10.07 | 8.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 13.67 | 14.2 | 9.98 | 8.3 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 5.9 | 8.72 | 3.49 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 28.33 | 30.76 | 24.66 | 14.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 5.76 | 6.5 | 4.01 | 3.9 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 6.03 | 6.74 | 4.5 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 30.31 | 32.41 | 26.62 | 14.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 45.2 | 49.7 | 46.87 | 43.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 8.33 | 8.67 | 4.4 | 3.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 30.62 | 33.79 | 26.28 | 14.4 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 56.6 | 57.86 | 48.52 | 43.2 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 12.4 | 15.81 | 9.48 | 5.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 36.03 | 39.54 | 33.3 | 14.5 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 50.48 | 53.34 | 46.62 | 41.0 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 104 | 127 | 9.53 | 9.98 | 5.38 | 4.6 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 23.76 | 27.73 | 14.15 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 36.13 | 45.18 | 28.25 | 14.9 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 8.98 | 12.04 | 5.48 | 4.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 35.27 | 40.53 | 25.12 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 38.87 | 39.43 | 29.78 | 14.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 218 | 228 | 29.05 | 35.69 | 20.78 | 6.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 30.19 | 32.79 | 22.44 | 6.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 45.73 | 51.44 | 40.19 | 15.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 66.04 | 83.22 | 53.95 | 16.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 29.08 | 55.82 | 26.78 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 61.28 | 67.19 | 28.49 | 4.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 37.42 | 42.48 | 18.22 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 26.92 | 31.58 | 13.48 | 7.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 35.35 | 66.25 | 35.52 | 8.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 22.0 | 32.96 | 17.21 | 8.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 43.41 | 48.55 | 40.43 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 20.66 | 23.93 | 16.36 | 7.9 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 156 | 164 | 35.71 | 40.39 | 30.6 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 27.11 | 29.11 | 24.66 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 29.89 | 39.7 | 35.11 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 33.43 | 43.95 | 32.66 | 12.9 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 153 | 161 | 41.07 | 54.27 | 33.65 | 12.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 32.95 | 40.86 | 29.22 | 12.9 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 36.49 | 40.55 | 30.97 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 35.16 | 44.26 | 35.02 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 59.78 | 70.88 | 109.23 | 7.9 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 56.92 | 60.88 | 103.03 | 6.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 49.11 | 60.25 | 87.37 | 5.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 55.57 | 81.59 | 115.59 | 39.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 690.35 | 756.9 | 693.69 | 1.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 658.24 | 693.89 | 666.57 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 16.34 | 17.6 | 14.11 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 15.87 | 17.1 | 14.09 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 4.32 | 6.48 | 2.94 | 1.4 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 8.37 | 10.73 | 7.46 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 7.15 | 8.5 | 5.12 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 514 | 526 | 13.47 | 14.22 | 12.32 | 8.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 13.3 | 14.7 | 11.76 | 8.7 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 7.23 | 7.9 | 5.6 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 26.08 | 28.77 | 24.92 | 14.7 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 5.2 | 5.85 | 3.81 | 3.9 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 5.59 | 5.98 | 4.06 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 24.67 | 26.14 | 22.7 | 14.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 40.11 | 41.48 | 39.8 | 43.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 7.08 | 7.45 | 5.47 | 6.1 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 25.64 | 25.99 | 22.65 | 15.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 41.48 | 42.08 | 40.44 | 44.3 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 16.6 | 18.62 | 15.28 | 8.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 41.07 | 44.19 | 37.84 | 15.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 49.47 | 55.39 | 49.67 | 45.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 120 | 143 | 6.06 | 7.18 | 4.26 | 4.6 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 13.92 | 15.51 | 10.86 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 26.13 | 26.7 | 23.17 | 14.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 9.54 | 9.65 | 7.73 | 7.0 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 33.34 | 33.45 | 27.69 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 26.27 | 27.15 | 23.78 | 16.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 229 | 239 | 423.43 | 449.32 | 525.9 | 12.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 345.94 | 388.69 | 477.97 | 12.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 265.96 | 301.22 | 251.18 | 15.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 518.3 | 770.63 | 458.22 | 16.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 371.2 | 467.11 | 367.38 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 356.0 | 387.73 | 414.75 | 5.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 56.13 | 59.14 | 52.16 | 8.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 38.07 | 48.77 | 45.71 | 8.7 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 74.56 | 87.25 | 96.35 | 9.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 47.58 | 77.64 | 50.6 | 8.8 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 28.74 | 30.37 | 28.22 | 8.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 16.34 | 18.89 | 13.19 | 8.6 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 165 | 173 | 61.81 | 64.65 | 45.43 | 12.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 43.79 | 54.3 | 37.85 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 43.99 | 46.67 | 49.16 | 12.9 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 47.23 | 49.89 | 47.06 | 12.9 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 167 | 175 | 47.29 | 51.75 | 36.77 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 26.72 | 29.97 | 24.12 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 36.83 | 46.44 | 43.72 | 12.7 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 39.49 | 42.26 | 42.24 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 19.1 | 21.71 | 10.7 | 6.1 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 18.78 | 31.62 | 8.86 | 5.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 25.52 | 33.77 | 16.66 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 38.34 | 51.04 | 34.18 | 12.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 28.28 | 28.63 | 25.32 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 16.04 | 20.04 | 9.06 | 4.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 11.79 | 11.99 | 9.64 | 8.3 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 11.24 | 13.63 | 10.28 | 8.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 9.8 | 10.95 | 7.55 | 12.0 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.94 | 10.87 | 7.58 | 12.1 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 9.65 | 10.53 | 7.15 | 10.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.3 | 5.73 | 3.58 | 3.9 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 9.55 | 10.28 | 7.24 | 10.9 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.73 | 10.18 | 6.78 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 20.4 | 31.66 | 15.41 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 11.97 | 14.09 | 11.81 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 18.09 | 19.22 | 16.48 | 11.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 20.62 | 29.11 | 23.66 | 8.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 12.95 | 13.48 | 11.25 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 20.48 | 21.33 | 18.12 | 11.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 22.58 | 28.68 | 23.04 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 9.89 | 14.85 | 9.65 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 29.12 | 38.07 | 26.58 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 156 | 164 | 31.6 | 33.81 | 25.29 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 36.31 | 47.2 | 29.2 | 12.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 28.66 | 34.54 | 28.03 | 12.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 47.14 | 65.4 | 49.11 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 20.86 | 29.05 | 20.25 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 52.66 | 57.79 | 98.09 | 7.8 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 46.99 | 62.24 | 95.74 | 6.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 65.63 | 84.3 | 114.91 | 13.2 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 280.54 | 347.22 | 284.19 | 17.2 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 209.39 | 245.95 | 213.08 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 43.2 | 63.91 | 84.45 | 5.0 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 12.44 | 12.93 | 10.92 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.55 | 12.85 | 11.0 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.9 | 9.21 | 6.79 | 12.5 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.04 | 9.54 | 7.04 | 12.8 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.39 | 8.61 | 6.12 | 10.9 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 4.65 | 4.7 | 3.19 | 3.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 7.67 | 7.77 | 6.14 | 10.9 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.79 | 8.17 | 5.98 | 10.8 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 26.88 | 30.86 | 22.66 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 13.8 | 13.94 | 18.54 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 20.18 | 25.22 | 26.71 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 27.61 | 29.94 | 43.79 | 9.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 18.2 | 18.43 | 23.22 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 23.8 | 25.31 | 28.3 | 10.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 17.37 | 17.99 | 17.57 | 8.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 8.22 | 8.5 | 6.86 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 20.08 | 20.34 | 18.23 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 165 | 173 | 29.58 | 32.51 | 23.4 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 29.46 | 30.99 | 26.97 | 12.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 32.17 | 33.57 | 33.93 | 13.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 245.08 | 249.41 | 245.6 | 13.4 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 18.66 | 19.95 | 16.97 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 147 | 155 | 285.46 | 288.59 | 279.99 | 36.2 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 248.41 | 262.85 | 256.22 | 36.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 432 | 436 | 271.77 | 278.62 | 250.94 | 36.6 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 148 | 154 | 47.44 | 58.68 | 48.06 | 20.7 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 213 | 217 | 50.29 | 51.6 | 55.02 | 20.7 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,037 | 3,039 | 39.51 | 40.37 | 39.33 | 20.7 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 794.37 | 825.82 | 1748.4 | 258.0 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 689.08 | 704.2 | 1596.09 | 258.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 722.88 | 729.08 | 1618.03 | 252.3 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 205.18 | 207.59 | 274.18 | 79.5 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 112 | 117 | 209.5 | 258.98 | 287.12 | 78.5 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 199 | 201 | 192.74 | 195.47 | 268.12 | 78.9 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 797 | 804 | 2371.75 | 2381.13 | 5049.29 | 104.6 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 66 | 71 | 2226.72 | 2293.8 | 4952.13 | 102.6 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,509 | 1,512 | 2308.45 | 2452.01 | 5019.6 | 103.2 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 186 | 192 | 1015.47 | 1112.0 | 2000.69 | 126.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 1031.16 | 1115.55 | 1920.69 | 125.5 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 107 | 112 | 1124.36 | 1130.6 | 1952.21 | 126.1 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,576 | 1,579 | 817.15 | 822.74 | 1698.99 | 126.4 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 1128.32 | 1218.55 | 2093.21 | 126.0 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 155 | 197 | 2541.38 | 2551.04 | 2431.17 | 191.8 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 232 | 345 | 2895.88 | 3000.17 | 2959.11 | 192.3 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 232 | 351 | 2901.51 | 3094.31 | 2983.07 | 192.5 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1261.92 | 1285.93 | 1698.09 | 190.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1561.78 | 1653.87 | 1835.91 | 189.8 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1737.36 | 2122.73 | 2244.05 | 191.9 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1825.98 | 1835.65 | 2006.97 | 191.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 229.13 | 237.66 | 14.15 | 7.8 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 1521.82 | 1785.66 | 2295.76 | 190.4 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 157 | 189 | 2346.71 | 2391.45 | 2962.32 | 189.8 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 160 | 194 | 2322.08 | 2588.28 | 2835.64 | 190.2 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 997.31 | 1115.53 | 1554.31 | 190.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1818.81 | 1843.19 | 2139.07 | 191.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1809.96 | 1842.35 | 1986.94 | 190.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1631.11 | 1692.22 | 2223.28 | 190.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 2286.72 | 2356.28 | 2754.57 | 190.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 2171.65 | 2200.8 | 2751.86 | 191.1 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 14.3 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 14.41 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 9.1 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 12.49 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 156.3 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 212.63 | — | — | — | Reported | Timing only | Reference |

## Windows · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 28.04 | 123.21 | 41.67 | 3.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 2,026 | 2,032 | 24.59 | 27.57 | 21.88 | 3.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 2,026 | 2,033 | 22.58 | 119.15 | 36.46 | 28.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 28.61 | 130.96 | 33.33 | 3.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,107 | 1,124 | 24.75 | 121.19 | 25.0 | 3.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,107 | 1,125 | 23.62 | 118.46 | 34.38 | 29.0 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 26.89 | 126.69 | 23.96 | 3.4 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 512 | 518 | 25.83 | 122.65 | 32.29 | 3.1 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 512 | 519 | 23.31 | 119.17 | 40.62 | 28.7 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 29.44 | 31.04 | 37.5 | 3.4 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 592 | 598 | 27.01 | 38.08 | 43.75 | 3.1 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 592 | 599 | 23.29 | 29.31 | 29.17 | 28.7 | 17/17 runs | Matching line counts | Matched |

## Windows · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 57.4 | 65.12 | 421.88 | 6.3 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 41,732 | 41,738 | 61.63 | 171.14 | 386.46 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 41,732 | 41,739 | 58.83 | 147.74 | 443.75 | 29.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 55.63 | 67.39 | 390.62 | 6.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 23,333 | 23,350 | 57.77 | 70.82 | 370.83 | 4.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 23,333 | 23,351 | 57.03 | 59.48 | 408.33 | 29.5 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 53.74 | 59.25 | 387.5 | 5.9 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 10,865 | 10,871 | 55.84 | 57.84 | 362.5 | 4.5 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 10,865 | 10,872 | 55.37 | 59.67 | 418.75 | 29.0 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 57.18 | 63.25 | 370.83 | 6.1 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 12,465 | 12,471 | 55.49 | 59.61 | 345.83 | 4.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 12,465 | 12,472 | 57.16 | 63.08 | 366.67 | 29.3 | 17/17 runs | Matching line counts | Matched |

## Windows · Log summary · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Generic test log (5,000 tests, 3 failures) | bykit run -- | 8 | 154 | 162 | 71.57 | 181.1 | — | — | 9/9 runs | Failure summary | Reference |
| Generic test log (5,000 tests, 3 failures) | raw output | 4 | 108,040 | 108,044 | 45.95 | 54.39 | — | — | 9/9 runs | Full runner output | Reference |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 19 | 31 | 24.2 | 24.45 | 8.93 | 1.2 | 1/1 files | File edits | Reference |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 65.07 | 68.0 | 64.73 | 47.9 | 0/1 files | File edits | Reference |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 458 | 470 | 24.51 | 25.74 | 15.62 | 4.9 | 9/9 runs | Method body | Matched |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 38.25 | 40.76 | 26.79 | 4.7 | 9/9 runs | Method body | Matched |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 218 | 232 | 78.88 | 83.49 | 118.3 | 2.9 | 200/200 files | File edits | Matched |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 262.13 | 268.86 | 261.16 | 5.2 | 200/200 files | File edits | Matched |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1070.47 | 1085.29 | 2750.0 | 118.9 | 4/4 files | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 245 | 389 | 2578.87 | 2582.43 | 3743.75 | 129.4 | 4/4 files | Screenshots | Reference |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 772.78 | 779.82 | 1962.5 | 84.0 | 100% | Page probe | Reference |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 459 | 546 | 3462.99 | 3491.51 | 4925.0 | 129.1 | 100% | Page probe | Reference |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 641.42 | 721.33 | 1721.88 | 59.5 | 100% | Network trace | Reference |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 292 | 378 | 2582.49 | 2665.23 | 4490.62 | 136.4 | 100% | Network trace | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 739.97 | 778.11 | 1996.88 | 102.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 286 | 373 | 2571.86 | 2580.03 | 4346.88 | 136.1 | 100% | Accessibility tree | Reference |

## Linux · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 3.67 | 3.8 | 3.5 | 9.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 5.75 | 5.99 | 5.35 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 2.16 | 2.37 | 3.57 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 4.26 | 4.39 | 4.07 | 9.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 5.17 | 6.18 | 5.71 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 2.61 | 3.24 | 3.78 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 3.6 | 3.74 | 3.41 | 9.1 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 4.98 | 5.98 | 5.61 | 5.2 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 2.11 | 2.15 | 3.52 | 4.9 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 3.58 | 3.63 | 3.38 | 9.1 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 4.96 | 5.99 | 5.6 | 5.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 2.11 | 2.16 | 3.55 | 4.9 | 17/17 runs | Matching line counts | Matched |

## Linux · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 14.28 | 15.13 | 39.35 | 10.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 16.24 | 17.63 | 45.74 | 5.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 9.53 | 9.88 | 31.6 | 5.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 15.53 | 16.13 | 40.41 | 10.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 17.05 | 17.85 | 47.05 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 10.26 | 10.55 | 33.72 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 13.64 | 14.58 | 37.27 | 9.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 18.37 | 19.08 | 50.15 | 5.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 9.34 | 9.52 | 30.75 | 5.3 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 14.53 | 14.73 | 38.01 | 9.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 18.03 | 18.72 | 50.94 | 5.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 9.62 | 9.91 | 32.12 | 5.4 | 17/17 runs | Matching line counts | Matched |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 7.78 | 8.57 | 12.38 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 5.76 | 5.81 | 10.04 | 6.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 13.74 | 13.85 | 16.43 | 9.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | tokf run git diff --name-only | 8 | 450 | 458 | 13.64 | 14.1 | 17.18 | 14.0 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 13.51 | 15.46 | 24.33 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 9.12 | 10.09 | 13.65 | 6.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 16.92 | 17.54 | 20.17 | 14.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | tokf run git diff --numstat | 8 | 819 | 827 | 19.9 | 51.18 | 19.95 | 13.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.28 | 5.47 | 6.47 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.38 | 2.43 | 2.42 | 6.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 11.56 | 21.88 | 10.36 | 10.2 | 0/9 runs | Unified patch | Reference |
| Unified patch (one changed file) | tokf run git diff -- src/features/badge0/Table107.tsx | 15 | 54 | 69 | 10.67 | 10.71 | 9.0 | 14.0 | 0/9 runs | Unified patch | Reference |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 122 | 133 | 327.23 | 330.41 | 328.38 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 407 | 415 | 317.93 | 321.96 | 318.6 | 31.7 | 100% | Full runner output | Reference |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 215 | 225 | 324.52 | 338.97 | 324.71 | 31.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 192 | 201 | 327.83 | 329.87 | 327.62 | 31.6 | 100% | Filtered diagnostics | Reference |

## macOS · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 18.23 | 24.24 | 8.69 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 17.71 | 23.86 | 9.0 | 4.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 7.12 | 9.95 | 9.23 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 18.95 | 26.52 | 9.1 | 6.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 18.91 | 27.59 | 9.1 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 7.2 | 11.52 | 8.96 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 17.5 | 26.21 | 8.45 | 5.7 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 16.83 | 21.44 | 8.54 | 4.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 6.36 | 8.41 | 7.57 | 4.1 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 17.81 | 27.53 | 7.36 | 5.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 16.73 | 22.54 | 9.01 | 4.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 5.95 | 9.14 | 7.86 | 4.1 | 17/17 runs | Matching line counts | Matched |

## macOS · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 41.12 | 45.58 | 69.64 | 6.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 43.75 | 51.13 | 75.36 | 5.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 29.54 | 35.5 | 65.07 | 4.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 48.01 | 58.83 | 71.1 | 6.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 53.41 | 70.24 | 83.7 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 25.75 | 46.51 | 73.92 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 50.1 | 60.86 | 82.23 | 6.4 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 60.08 | 73.77 | 116.01 | 5.0 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 28.77 | 35.62 | 76.26 | 4.4 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 74.44 | 78.42 | 127.25 | 6.4 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 81.62 | 95.31 | 159.98 | 5.0 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 46.13 | 67.21 | 120.72 | 4.6 | 17/17 runs | Matching line counts | Matched |
