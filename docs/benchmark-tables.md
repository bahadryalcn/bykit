# Bykit benchmark tables

Bykit 0.4.39 · Windows x64, Linux x64 and macOS arm64 on GitHub Actions · 2026-12-31 · 865 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 7.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 5.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 17.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 18.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 38.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 19.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 128.0 | — | — | — | Reported | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 121.45 | 123.31 | 37.95 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 121.09 | 135.28 | 49.11 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 150.11 | 153.92 | 147.32 | 5.6 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 346.95 | 350.35 | 350.45 | 15.8 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 14.01 | 15.53 | 6.7 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 39.46 | 39.95 | 46.88 | 7.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 26.1 | 27.03 | 20.09 | 6.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 15.3 | 15.82 | 8.93 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 32.87 | 34.14 | 33.48 | 7.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 46.49 | 48.48 | 46.88 | 9.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 25.08 | 25.48 | 17.86 | 6.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 10.24 | 10.6 | 4.46 | 1.3 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 801.95 | 816.94 | 808.04 | 148.1 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 19.83 | 20.62 | 31.25 | 3.4 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 119.94 | 132.1 | 17.86 | 1.3 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 950.14 | 966.25 | 852.68 | 147.6 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only | Release port | Reference |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 44 | 53 | 45.68 | 48.46 | 4.46 | 1.2 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 114.45 | 124.03 | 75.89 | 12.9 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 65.09 | 70.26 | 69.2 | 48.4 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 782.77 | 815.48 | 20.09 | 1.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1114.9 | 1119.27 | 116.07 | 6.4 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 855.59 | 860.82 | 267.86 | 6.4 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1368.62 | 1378.77 | 154.02 | 15.5 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1257.18 | 1277.02 | 149.55 | 15.4 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 148 | 190 | 1538.6 | 1548.63 | 1378.12 | 39.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 1729.74 | 1888.28 | 3293.75 | 115.1 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1267.31 | 1283.79 | 1131.25 | 39.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 23 | 166 | 1466.31 | 1521.73 | 1603.12 | 106.6 | 100% | Page probe | Reference |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 14.36 | 14.53 | 17.86 | 1.7 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 12.36 | 14.1 | 8.93 | 1.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 2,026 | 2,032 | 12.73 | 13.94 | 22.32 | 1.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 21.83 | 21.94 | 17.86 | 3.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 34.29 | 35.03 | 33.48 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 32.53 | 33.3 | 26.79 | 6.4 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 8.71 | 8.96 | 6.7 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 8.94 | 9.12 | 6.7 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 10.98 | 11.7 | 13.39 | 5.8 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 18.97 | 19.17 | 13.39 | 6.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 7.5 | 7.7 | 11.16 | 1.1 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 9.24 | 10.09 | 11.16 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 9.04 | 9.16 | 4.46 | 1.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 8.7 | 9.36 | 8.93 | 1.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 11.62 | 11.78 | 4.46 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 399 | 459 | 25.13 | 26.97 | 26.79 | 6.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.96 | 8.08 | 0.0 | 1.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 8.66 | 8.82 | 6.7 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 27.72 | 28.14 | 26.79 | 6.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 44.4 | 45.67 | 51.34 | 15.8 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 8.09 | 8.36 | 2.23 | 1.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 26.81 | 27.11 | 26.79 | 6.1 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 44.69 | 46.3 | 42.41 | 15.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 55.1 | 63.35 | 20.09 | 1.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 30.08 | 30.39 | 29.02 | 6.3 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 42.67 | 43.98 | 42.41 | 15.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 8.25 | 8.58 | 11.16 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 6.23 | 6.37 | 0.0 | 0.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 24.32 | 24.92 | 17.86 | 6.0 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 8.37 | 8.61 | 8.93 | 1.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 11.87 | 12.39 | 4.46 | 0.8 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 25.16 | 25.51 | 20.09 | 6.0 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 258.45 | 268.94 | 53.57 | 1.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 295.89 | 318.7 | 64.73 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 45.82 | 46.77 | 46.88 | 7.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 275.92 | 286.75 | 84.82 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 211.34 | 242.47 | 107.14 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 70.25 | 84.18 | 89.29 | 6.4 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 206.7 | 208.09 | 116.07 | 6.4 | all files identical | File edits | Matched |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 33.0 | 33.06 | 26.79 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 33.01 | 33.08 | 35.71 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 24.23 | 25.03 | 26.79 | 3.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 37.75 | 39.1 | 62.5 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 25.29 | 25.58 | 22.32 | 3.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 29.2 | 29.52 | 29.02 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 28.69 | 30.14 | 24.55 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 20.45 | 20.65 | 20.09 | 4.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 31.09 | 32.87 | 22.32 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 19.26 | 19.43 | 15.62 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 60.83 | 71.49 | 58.04 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 51.06 | 52.5 | 58.04 | 6.4 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 142 | 150 | 31.38 | 32.27 | 29.02 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 18.37 | 19.82 | 15.62 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 57.81 | 62.9 | 84.82 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 50.52 | 53.1 | 66.96 | 6.4 | Partial: 86% | Log excerpt | Reference |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 47.46 | 48.33 | 133.93 | 2.9 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 43.4 | 44.62 | 133.93 | 2.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 41,732 | 41,738 | 49.47 | 49.98 | 160.71 | 2.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 81.55 | 85.15 | 205.36 | 34.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 277.46 | 285.97 | 258.93 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 252.57 | 256.88 | 250.0 | 6.4 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 9.68 | 9.91 | 15.62 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 9.68 | 9.9 | 2.23 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 11.46 | 12.28 | 8.93 | 5.8 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 19.6 | 20.93 | 22.32 | 6.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 7.91 | 7.93 | 4.46 | 1.1 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 10.61 | 11.0 | 6.7 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 10.85 | 11.2 | 8.93 | 2.1 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 10.73 | 10.91 | 13.39 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 13.11 | 13.48 | 6.7 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 425 | 485 | 27.26 | 28.64 | 24.55 | 7.4 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 8.36 | 8.57 | 13.39 | 1.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 8.95 | 9.3 | 2.23 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 29.3 | 29.9 | 46.88 | 6.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 46.99 | 48.34 | 58.04 | 15.8 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 11.91 | 12.07 | 13.39 | 2.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 31.13 | 32.01 | 31.25 | 7.6 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 50.28 | 51.05 | 46.88 | 16.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 63.5 | 72.26 | 33.48 | 4.1 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 43.86 | 47.49 | 44.64 | 7.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 60.21 | 61.36 | 64.73 | 22.7 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 8.79 | 9.04 | 2.23 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 6.57 | 6.78 | 6.7 | 0.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 26.9 | 27.44 | 24.55 | 6.0 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 21.83 | 21.99 | 15.62 | 3.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 30.95 | 31.32 | 29.02 | 3.0 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 39.52 | 39.86 | 44.64 | 8.2 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 5334.77 | 5381.68 | 1064.73 | 4.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 6445.99 | 6610.68 | 997.77 | 4.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 348.51 | 355.77 | 352.68 | 7.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 5116.31 | 5226.31 | 1004.46 | 8.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 3377.37 | 3869.7 | 1212.05 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 210.51 | 217.26 | 337.05 | 6.4 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 3133.64 | 3378.84 | 1080.36 | 6.4 | all files identical | File edits | Matched |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 39.01 | 39.78 | 51.34 | 13.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 38.32 | 40.06 | 60.27 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 31.15 | 31.95 | 49.11 | 13.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 54.1 | 55.85 | 113.84 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 39.02 | 39.24 | 46.88 | 13.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 28.92 | 29.27 | 29.02 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 28.81 | 29.8 | 24.55 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 20.8 | 23.16 | 24.55 | 6.4 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 155 | 163 | 37.57 | 38.08 | 37.95 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 22.72 | 22.91 | 26.79 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 82.35 | 87.67 | 80.36 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 95.11 | 97.33 | 80.36 | 6.4 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 156 | 164 | 36.42 | 37.56 | 37.95 | 5.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 23.01 | 23.44 | 15.62 | 5.6 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 87.1 | 98.8 | 71.43 | 6.4 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 95.43 | 109.28 | 84.82 | 6.4 | Partial: 86% | Log excerpt | Reference |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 16.69 | 18.66 | 29.02 | 1.7 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 17.37 | 17.69 | 31.25 | 1.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 54.69 | 55.19 | 46.88 | 2.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 228.92 | 237.11 | 131.7 | 6.4 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 139.24 | 142.46 | 120.54 | 6.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 16.65 | 17.71 | 29.02 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 10.9 | 11.32 | 8.93 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 10.53 | 10.78 | 8.93 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 40.08 | 41.98 | 29.02 | 2.8 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 40.56 | 41.67 | 22.32 | 2.6 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 38.47 | 42.66 | 17.86 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 9.07 | 9.33 | 0.0 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 39.21 | 41.57 | 13.39 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 37.37 | 40.8 | 17.86 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 40.28 | 41.02 | 35.71 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 40.49 | 40.91 | 42.41 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 30.39 | 33.36 | 29.02 | 3.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 72.72 | 75.58 | 51.34 | 3.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 53.44 | 56.16 | 84.82 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 33.83 | 34.23 | 33.48 | 3.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 78.5 | 79.7 | 55.8 | 3.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 36.8 | 37.43 | 42.41 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 36.3 | 36.99 | 37.95 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 26.14 | 26.26 | 22.32 | 4.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 94.93 | 102.7 | 64.73 | 4.0 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 145 | 153 | 38.39 | 39.57 | 44.64 | 5.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 89.57 | 92.2 | 44.64 | 5.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 94.57 | 103.22 | 71.43 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 123 | 130 | 124.84 | 127.07 | 102.68 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 24.28 | 25.77 | 20.09 | 5.6 | 100% | Full runner output | Reference |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 84.35 | 95.72 | 258.93 | 2.9 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 80.0 | 86.84 | 254.46 | 2.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 175.97 | 189.69 | 377.23 | 3.4 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1186.49 | 1204.64 | 1060.27 | 8.7 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 1057.45 | 1084.14 | 991.07 | 6.7 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 99.91 | 107.09 | 323.66 | 2.3 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 12.87 | 13.13 | 11.16 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 12.33 | 12.45 | 6.7 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 44.66 | 45.72 | 17.86 | 3.4 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 43.22 | 46.61 | 29.02 | 3.4 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 39.74 | 44.04 | 17.86 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 9.28 | 9.75 | 13.39 | 1.1 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 47.01 | 49.23 | 20.09 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 40.69 | 42.19 | 17.86 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 57.83 | 58.41 | 75.89 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 58.35 | 61.18 | 80.36 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 48.39 | 48.92 | 87.05 | 13.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 95.15 | 110.05 | 98.21 | 13.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 91.72 | 97.31 | 203.12 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 67.44 | 67.93 | 104.91 | 13.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 110.07 | 117.53 | 122.77 | 13.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 39.3 | 40.03 | 51.34 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 38.47 | 38.87 | 35.71 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 28.3 | 28.77 | 33.48 | 6.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 99.1 | 102.0 | 82.59 | 6.5 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 154 | 162 | 46.99 | 47.99 | 46.88 | 5.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 98.94 | 100.67 | 60.27 | 5.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 117.93 | 122.65 | 84.82 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 133 | 140 | 628.32 | 653.38 | 609.38 | 5.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 28.8 | 29.32 | 22.32 | 5.6 | 100% | Full runner output | Reference |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 134 | 142 | 656.59 | 657.28 | 650.0 | 26.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 716.81 | 726.65 | 650.0 | 26.9 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 434 | 438 | 637.27 | 639.03 | 631.25 | 26.8 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 136 | 142 | 126.06 | 130.63 | 175.0 | 3.2 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 217 | 221 | 198.95 | 199.84 | 215.62 | 4.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,014 | 3,016 | 114.12 | 114.6 | 156.25 | 3.2 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 193.54 | 193.8 | 228.12 | 112.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 178.78 | 179.27 | 200.0 | 113.4 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 1479.99 | 1481.58 | 3340.62 | 129.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 1527.16 | 1528.83 | 3546.88 | 129.9 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 1460.45 | 1460.98 | 3396.88 | 130.1 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 396.83 | 398.6 | 468.75 | 79.6 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 110 | 115 | 446.84 | 449.44 | 462.5 | 79.7 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 172 | 174 | 382.35 | 384.25 | 456.25 | 79.7 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 758 | 765 | 2988.65 | 2998.07 | 8437.5 | 128.3 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 52 | 57 | 3042.25 | 3045.8 | 8428.12 | 128.1 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,462 | 1,465 | 3003.09 | 3007.97 | 8462.5 | 128.2 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 174 | 180 | 1959.71 | 1974.89 | 4456.25 | 112.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 735 | 739 | 1970.04 | 2025.82 | 4462.5 | 115.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 108 | 113 | 2010.04 | 2023.78 | 4421.88 | 115.6 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,666 | 1,669 | 1669.17 | 1688.21 | 4093.75 | 114.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 747 | 749 | 1909.72 | 1919.43 | 4400.0 | 112.7 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 145 | 187 | 1666.93 | 1675.22 | 2471.88 | 39.7 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 192 | 305 | 2258.14 | 2337.97 | 3681.25 | 51.7 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 192 | 311 | 2183.21 | 2234.17 | 3393.75 | 51.9 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1482.43 | 1729.56 | 1981.25 | 38.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1913.27 | 2001.7 | 2293.75 | 38.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 2191.67 | 2309.69 | 3428.12 | 54.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 2048.09 | 2457.52 | 3228.12 | 52.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 121.86 | 125.58 | 31.25 | 2.0 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 142 | 169 | 1565.55 | 2441.51 | 2256.25 | 39.1 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 161 | 193 | 2598.51 | 3705.87 | 3568.75 | 52.6 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 162 | 196 | 2085.74 | 2936.08 | 3440.62 | 52.4 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1366.97 | 1367.56 | 2175.0 | 38.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 2120.86 | 2130.03 | 3453.12 | 51.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 2084.99 | 2121.2 | 3393.75 | 52.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1451.25 | 1540.76 | 2175.0 | 38.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 2106.21 | 2114.59 | 3496.88 | 53.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 2099.32 | 2229.29 | 3268.75 | 52.5 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 16.42 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 16.47 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 14.88 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 17.07 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 47.88 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 56.36 | — | — | — | Reported | Timing only | Reference |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.4 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 0.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 1.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 10.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 23.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 1.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 21.29 | 21.94 | 14.21 | 8.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 20.44 | 21.03 | 13.77 | 8.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 87.93 | 88.96 | 82.78 | 9.4 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 231.21 | 235.14 | 227.0 | 45.1 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 3.2 | 10.48 | 2.09 | 8.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 33.07 | 33.9 | 32.5 | 11.9 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 17.41 | 17.74 | 16.9 | 10.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 3.48 | 3.56 | 2.45 | 8.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 27.65 | 27.93 | 27.04 | 11.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 43.08 | 43.76 | 42.52 | 13.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 17.96 | 18.39 | 17.43 | 10.4 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 73 | 79 | 3.15 | 3.37 | 3.0 | 6.7 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 6.2 | 13.7 | 5.82 | 3.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 17.39 | 17.58 | 7.0 | 7.0 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 13.89 | 14.17 | 8.75 | 3.6 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 32 | 41 | 1.94 | 2.06 | 1.9 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 49.48 | 50.35 | 50.89 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 34.88 | 38.49 | 39.09 | — | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 755.43 | 755.62 | 3.86 | 7.1 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1023.94 | 1024.05 | 22.98 | 12.8 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 761.64 | 762.49 | 61.13 | 12.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 860.88 | 861.02 | 59.67 | 23.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 762.07 | 762.39 | 60.42 | 23.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 136 | 178 | 592.43 | 603.93 | 954.0 | 222.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1639.25 | 1644.51 | 2686.59 | 216.3 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 419.28 | 432.81 | 768.0 | 219.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 831.28 | 836.6 | 1236.0 | 212.3 | 100% | Page probe | Reference |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 2.82 | 2.88 | 2.64 | 9.3 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 2.76 | 2.78 | 2.54 | 9.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 4.93 | 4.94 | 4.97 | 5.1 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 2.51 | 2.58 | 3.58 | 5.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 3.26 | 3.33 | 2.05 | 2.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 3.13 | 3.17 | 1.9 | 2.5 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 2.64 | 2.66 | 2.44 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 2.65 | 2.67 | 2.46 | 9.1 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 1.96 | 1.99 | 1.81 | 7.3 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.31 | 2.34 | 1.13 | 2.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.47 | 2.52 | 2.29 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 2.87 | 2.99 | 2.64 | 8.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 2.69 | 2.87 | 2.57 | 8.6 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 2.68 | 2.75 | 2.52 | 8.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 1.19 | 1.24 | 1.01 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 16.68 | 16.97 | 16.5 | 10.5 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.76 | 1.81 | 1.51 | 7.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.22 | 2.31 | 1.96 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 18.2 | 18.41 | 17.93 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 27.53 | 28.52 | 28.01 | 45.0 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.88 | 1.9 | 1.59 | 7.3 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 18.77 | 19.22 | 18.6 | 10.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 29.19 | 29.94 | 29.48 | 46.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 4.87 | 8.55 | 5.22 | 8.5 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 23.72 | 24.02 | 20.76 | 10.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 28.98 | 44.08 | 27.26 | 43.0 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 1.75 | 1.79 | 1.53 | 8.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.36 | 1.38 | 1.17 | 4.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 15.03 | 15.15 | 14.87 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 1.81 | 1.93 | 1.57 | 8.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 2.72 | 2.74 | 2.35 | 4.6 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 15.17 | 15.3 | 15.0 | 11.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 12.65 | 14.24 | 8.83 | 9.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 12.62 | 15.47 | 8.74 | 10.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 37.05 | 40.17 | 28.09 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 73.36 | 77.69 | 36.94 | 12.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 17.62 | 17.74 | 8.16 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 20.42 | 23.19 | 11.95 | 5.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 3.15 | 3.19 | 2.97 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 3.16 | 3.29 | 2.98 | 7.3 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 1.83 | 1.85 | 1.58 | 5.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 3.75 | 3.98 | 5.13 | 7.9 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 2.09 | 2.15 | 1.89 | 5.3 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 2.94 | 3.02 | 2.86 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 2.94 | 2.97 | 2.86 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.4 | 1.41 | 1.17 | 5.3 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 132 | 140 | 16.41 | 16.57 | 15.23 | 9.7 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 10.79 | 10.91 | 10.59 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 12.75 | 12.81 | 14.61 | 9.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 12.5 | 12.69 | 13.28 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 130 | 138 | 15.32 | 16.45 | 15.07 | 9.7 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 10.82 | 11.0 | 10.6 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 12.45 | 12.84 | 14.94 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 12.21 | 12.39 | 13.0 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 14.73 | 15.28 | 30.6 | 10.5 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 12.08 | 12.75 | 27.2 | 10.1 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 15.87 | 16.31 | 40.1 | 5.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 33.9 | 35.01 | 53.81 | 36.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 49.13 | 49.55 | 47.95 | 2.8 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 46.95 | 47.58 | 45.72 | 2.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 4.1 | 4.21 | 3.91 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 4.09 | 4.16 | 3.9 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.05 | 2.15 | 1.86 | 7.3 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.25 | 3.3 | 2.05 | 2.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.65 | 2.7 | 2.45 | 4.9 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 4.14 | 4.22 | 3.9 | 8.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 4.04 | 4.08 | 3.83 | 8.7 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 4.01 | 4.02 | 3.8 | 8.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 1.48 | 1.51 | 1.3 | 2.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 17.26 | 17.64 | 17.1 | 11.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.75 | 1.85 | 1.54 | 7.5 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.25 | 3.19 | 2.02 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 18.62 | 18.64 | 18.36 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 27.14 | 28.48 | 27.92 | 45.0 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.48 | 4.63 | 4.21 | 8.3 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 20.54 | 20.89 | 20.25 | 11.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 29.58 | 31.77 | 31.34 | 48.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 10.89 | 11.14 | 10.91 | 10.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 36.44 | 36.66 | 34.22 | 11.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 43.41 | 44.59 | 41.79 | 47.4 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 1.89 | 1.93 | 1.65 | 8.1 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.44 | 1.46 | 1.24 | 4.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 15.25 | 15.93 | 15.22 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 6.65 | 6.84 | 6.34 | 9.6 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 15.2 | 15.37 | 14.68 | 6.3 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 20.52 | 21.27 | 20.32 | 13.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 108.28 | 181.06 | 87.62 | 11.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 101.64 | 113.63 | 86.74 | 11.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 276.16 | 301.86 | 128.88 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 622.77 | 661.61 | 197.67 | 12.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 259.0 | 273.11 | 65.73 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 273.66 | 281.35 | 98.08 | 5.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 11.09 | 11.39 | 14.3 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 11.09 | 11.24 | 14.5 | 7.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 9.41 | 9.87 | 12.51 | 5.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 14.45 | 15.28 | 22.97 | 7.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 11.89 | 12.15 | 14.95 | 6.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.8 | 3.85 | 4.51 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.77 | 3.82 | 4.46 | 7.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.21 | 2.26 | 2.27 | 6.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 21.8 | 22.12 | 21.38 | 9.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 14.02 | 14.18 | 13.78 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 15.58 | 15.64 | 17.84 | 9.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 15.45 | 15.62 | 16.6 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 145 | 153 | 21.78 | 22.71 | 21.5 | 9.7 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 14.15 | 14.24 | 13.77 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 15.75 | 15.98 | 17.79 | 9.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 15.36 | 15.59 | 16.48 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.65 | 3.74 | 3.2 | 9.2 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.06 | 3.87 | 2.99 | 9.3 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 11.91 | 12.86 | 10.23 | 10.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 27.19 | 28.88 | 16.63 | 15.0 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 10.89 | 11.6 | 8.66 | 10.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 6.0 | 6.39 | 5.56 | 5.3 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 3.48 | 4.26 | 3.18 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 3.52 | 4.17 | 2.92 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 6.85 | 7.04 | 4.87 | 10.5 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 7.2 | 8.1 | 4.38 | 10.7 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 4.68 | 8.23 | 3.22 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.79 | 1.83 | 1.49 | 7.7 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.88 | 7.93 | 3.62 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 5.61 | 7.47 | 3.51 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 5.34 | 5.7 | 4.88 | 7.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 4.52 | 4.64 | 4.38 | 7.3 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 3.05 | 3.11 | 2.77 | 5.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 9.44 | 9.55 | 7.19 | 9.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 5.48 | 7.34 | 7.25 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 3.32 | 4.03 | 3.21 | 5.3 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 9.14 | 11.56 | 7.73 | 9.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.76 | 4.51 | 3.47 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.17 | 3.25 | 3.06 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.45 | 1.75 | 1.26 | 5.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 8.61 | 9.26 | 6.71 | 10.2 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 132 | 140 | 15.88 | 16.61 | 15.4 | 9.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 22.68 | 25.45 | 20.32 | 14.7 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 22.68 | 23.2 | 21.15 | 11.4 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 38.57 | 39.46 | 35.14 | 14.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 11.41 | 11.97 | 11.16 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 14.55 | 15.25 | 31.4 | 10.6 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 11.19 | 11.78 | 27.55 | 10.1 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 32.98 | 33.79 | 52.41 | 15.5 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 86.19 | 86.62 | 79.76 | 21.6 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 50.32 | 51.12 | 48.74 | 15.7 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 16.05 | 16.83 | 41.01 | 5.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 4.65 | 4.76 | 4.33 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 4.45 | 4.56 | 4.19 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.01 | 8.18 | 5.98 | 10.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.29 | 9.88 | 6.58 | 11.7 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 6.14 | 7.12 | 3.8 | 9.4 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.83 | 1.92 | 1.55 | 7.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.26 | 5.66 | 3.21 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 6.73 | 7.05 | 4.09 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 6.53 | 6.7 | 9.71 | 35.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 6.18 | 6.64 | 9.49 | 35.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 4.56 | 4.62 | 7.95 | 35.8 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 12.23 | 13.84 | 12.87 | 35.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 10.8 | 11.09 | 19.83 | 35.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 7.92 | 7.99 | 10.73 | 35.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 15.42 | 15.71 | 16.4 | 35.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.28 | 4.79 | 4.82 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.03 | 4.06 | 4.71 | 7.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.22 | 2.29 | 2.28 | 6.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 11.4 | 11.7 | 9.41 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 23.22 | 23.28 | 22.14 | 9.7 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 31.07 | 31.51 | 29.18 | 16.1 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 38.33 | 41.93 | 45.18 | 16.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 278.54 | 282.19 | 278.03 | 16.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 14.91 | 15.1 | 14.52 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 125 | 133 | 370.75 | 371.22 | 370.05 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 368.2 | 368.54 | 367.0 | 31.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 407 | 411 | 356.26 | 358.72 | 355.82 | 31.8 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 125 | 131 | 26.56 | 26.57 | 35.43 | 17.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 211 | 215 | 38.64 | 39.5 | 46.36 | 17.1 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,006 | 3,008 | 23.63 | 23.74 | 33.09 | 17.3 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 111.85 | 114.01 | 132.05 | 49.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 105.52 | 106.89 | 126.6 | 49.9 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 876.38 | 888.32 | 1915.22 | 249.1 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 886.48 | 889.6 | 1910.68 | 249.4 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 871.61 | 871.79 | 1888.35 | 245.6 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 205.67 | 206.38 | 272.29 | 89.1 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 112 | 117 | 210.56 | 214.46 | 270.47 | 85.2 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 127 | 129 | 195.09 | 202.92 | 258.5 | 85.0 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 733 | 740 | 1828.67 | 1840.87 | 5220.45 | 126.0 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 42 | 47 | 1800.45 | 1824.5 | 5198.48 | 125.6 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,413 | 1,416 | 1813.45 | 1829.78 | 5220.03 | 126.4 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 163 | 169 | 982.5 | 986.19 | 2500.88 | 137.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 978.36 | 989.19 | 2514.55 | 138.0 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 977.36 | 990.94 | 2495.01 | 135.3 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,501 | 1,504 | 879.14 | 880.37 | 2362.15 | 134.7 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 960.41 | 969.36 | 2468.2 | 136.3 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 133 | 175 | 588.7 | 595.23 | 964.0 | 222.1 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 144 | 257 | 837.46 | 840.76 | 1471.28 | 223.2 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 144 | 263 | 770.12 | 778.94 | 1391.07 | 224.9 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 440.41 | 441.23 | 804.0 | 219.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 454.81 | 489.42 | 891.78 | 220.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 659.56 | 667.36 | 1179.89 | 223.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 648.3 | 649.1 | 1123.77 | 223.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 104.27 | 104.27 | 2.11 | 7.2 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 431.82 | 432.52 | 802.0 | 219.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 157 | 189 | 663.19 | 670.26 | 1170.28 | 221.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 156 | 190 | 631.37 | 634.5 | 1142.61 | 222.4 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 423.73 | 427.35 | 786.0 | 219.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 663.16 | 666.61 | 1228.5 | 222.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 646.9 | 655.19 | 1196.18 | 221.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 431.61 | 439.01 | 801.36 | 220.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 642.12 | 645.55 | 1176.29 | 223.0 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 664.44 | 666.55 | 1188.73 | 222.1 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 3.6 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 8.37 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 2.62 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 8.51 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 32.59 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 34.06 | — | — | — | Reported | Timing only | Reference |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 8.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 9.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 15.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 40.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 70.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 9.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 81.66 | 86.58 | 49.58 | 4.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 78.85 | 94.14 | 46.57 | 4.5 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 216.79 | 228.26 | 188.86 | 12.9 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 434.79 | 457.71 | 426.97 | 42.2 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 8.92 | 10.05 | 5.64 | 5.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 49.65 | 54.79 | 47.98 | 15.4 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 31.83 | 34.16 | 27.9 | 14.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 13.5 | 14.18 | 6.36 | 5.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 42.59 | 49.51 | 39.03 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 54.58 | 56.98 | 50.88 | 17.6 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 33.65 | 37.7 | 29.2 | 14.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 69 | 75 | 10.01 | 11.59 | 6.58 | 3.6 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 65 | 82 | 31.38 | 52.4 | 22.6 | 1.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 13.41 | 15.82 | 9.2 | 3.8 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 60.04 | 70.13 | 39.5 | 1.9 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 52 | 61 | 17.2 | 50.04 | 12.28 | 3.8 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 0 | 11 | 20008.78 | 20015.17 | 105.13 | 22.5 | FAILED in 8 of 8 runs | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 148.82 | 479.18 | 123.27 | 45.6 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 873.86 | 964.73 | 10.01 | 3.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1249.87 | 1330.83 | 54.12 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 991.91 | 1080.22 | 102.02 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 995.81 | 1118.57 | 116.75 | 25.3 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 902.19 | 1006.8 | 109.53 | 25.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 156 | 198 | 2372.82 | 2410.5 | 2388.53 | 191.1 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 4230.35 | 4460.22 | 4926.75 | 187.0 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1339.16 | 1580.97 | 2172.09 | 190.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 2357.44 | 2465.72 | 2693.09 | 184.4 | 100% | Page probe | Reference |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 17.1 | 17.81 | 12.51 | 5.9 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 12.66 | 14.23 | 9.94 | 5.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 19.07 | 19.73 | 12.35 | 4.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 19.61 | 19.78 | 18.11 | 8.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 19.6 | 20.54 | 15.85 | 1.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 16.24 | 20.64 | 13.99 | 1.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 9.65 | 10.36 | 7.36 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 9.25 | 12.27 | 7.29 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 5.79 | 7.79 | 3.98 | 1.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 7.42 | 9.13 | 5.35 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 9.04 | 11.17 | 6.99 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 8.77 | 9.92 | 5.98 | 5.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 8.27 | 9.31 | 6.32 | 5.5 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 10.38 | 11.89 | 7.48 | 5.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 7.38 | 9.91 | 4.39 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 36.72 | 40.96 | 33.36 | 14.0 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.15 | 9.44 | 5.72 | 4.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 7.27 | 7.34 | 4.99 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 35.28 | 38.95 | 34.35 | 14.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 54.96 | 55.92 | 52.85 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 6.32 | 9.22 | 4.92 | 4.0 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 36.78 | 39.18 | 32.37 | 14.3 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 49.35 | 53.37 | 48.62 | 43.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 13.13 | 22.8 | 11.74 | 5.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 41.6 | 43.71 | 38.13 | 14.4 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 51.06 | 55.16 | 51.69 | 41.0 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 7.35 | 10.56 | 5.62 | 4.8 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 15.46 | 16.33 | 12.8 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 31.66 | 34.83 | 28.77 | 14.4 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 8.44 | 10.8 | 5.95 | 4.9 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 34.05 | 49.98 | 29.65 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 35.55 | 39.74 | 30.8 | 14.6 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 28.36 | 31.91 | 28.51 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 31.95 | 35.65 | 30.74 | 6.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 54.9 | 58.13 | 49.08 | 15.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 79.88 | 90.47 | 72.16 | 16.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 36.43 | 43.43 | 36.28 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 42.43 | 55.99 | 41.25 | 4.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 20.28 | 21.44 | 16.79 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 17.84 | 18.95 | 14.79 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 11.46 | 12.5 | 9.51 | 7.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 21.08 | 22.37 | 27.42 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 12.32 | 15.77 | 10.56 | 8.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 17.92 | 22.82 | 16.07 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 16.75 | 18.85 | 14.89 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 12.85 | 16.71 | 10.03 | 8.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 154 | 162 | 41.91 | 44.03 | 34.54 | 12.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 26.28 | 29.67 | 23.94 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 30.42 | 31.42 | 29.28 | 12.6 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 31.22 | 37.81 | 31.47 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 151 | 159 | 38.08 | 46.06 | 31.51 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 26.44 | 34.1 | 23.99 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 31.21 | 35.26 | 30.45 | 12.6 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 31.45 | 39.56 | 32.63 | 12.7 | Partial: 86% | Log excerpt | Reference |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 59.16 | 65.41 | 116.1 | 7.8 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 58.07 | 58.97 | 116.14 | 6.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 55.25 | 57.68 | 109.37 | 5.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 64.45 | 78.84 | 137.98 | 39.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 770.13 | 822.9 | 768.35 | 1.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 759.83 | 783.89 | 747.01 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 12.79 | 17.12 | 9.24 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 10.56 | 14.73 | 8.29 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 7.84 | 9.1 | 4.08 | 1.4 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 12.93 | 14.43 | 9.1 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 10.93 | 13.43 | 6.72 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 11.84 | 13.64 | 7.87 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 15.33 | 16.78 | 9.4 | 6.0 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 12.37 | 17.04 | 9.08 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 13.0 | 14.81 | 8.1 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 41.62 | 46.42 | 34.31 | 14.9 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 10.3 | 11.36 | 5.57 | 4.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 10.66 | 14.78 | 6.87 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 45.74 | 48.78 | 38.81 | 14.3 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 69.35 | 75.44 | 58.54 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 12.88 | 14.53 | 8.48 | 5.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 42.01 | 46.16 | 38.0 | 15.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 69.39 | 73.08 | 63.37 | 44.5 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 21.94 | 27.25 | 18.89 | 8.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 53.19 | 56.11 | 48.79 | 16.2 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 71.63 | 74.09 | 67.11 | 45.7 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 8.49 | 10.1 | 5.38 | 4.9 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 16.98 | 18.93 | 13.46 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 30.74 | 50.91 | 31.99 | 14.6 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 18.43 | 21.64 | 13.8 | 7.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 54.8 | 63.28 | 41.02 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 44.78 | 45.49 | 36.92 | 16.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 327.6 | 336.92 | 426.06 | 8.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 341.35 | 356.34 | 443.23 | 8.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 317.01 | 340.08 | 271.19 | 15.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 546.02 | 716.43 | 478.42 | 16.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 370.18 | 407.98 | 358.64 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 317.99 | 326.8 | 384.7 | 5.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 26.12 | 26.69 | 34.68 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 24.68 | 26.15 | 32.6 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 19.08 | 19.42 | 27.95 | 8.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 36.18 | 38.64 | 65.19 | 8.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 26.52 | 27.3 | 33.63 | 8.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 19.43 | 19.85 | 16.15 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 17.22 | 18.84 | 15.94 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 12.24 | 13.97 | 10.56 | 8.5 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 164 | 172 | 48.03 | 49.32 | 38.31 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 33.74 | 37.74 | 27.27 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 38.12 | 51.7 | 42.67 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 35.37 | 45.42 | 44.44 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 166 | 174 | 42.25 | 45.82 | 38.71 | 12.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 33.77 | 34.8 | 27.12 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 35.95 | 37.96 | 40.48 | 12.6 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 34.59 | 38.24 | 40.21 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 11.06 | 13.49 | 9.21 | 5.9 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 12.46 | 13.04 | 9.88 | 5.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 30.78 | 33.7 | 20.79 | 11.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 46.37 | 48.05 | 39.77 | 12.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 33.52 | 36.92 | 31.87 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 19.18 | 25.22 | 11.06 | 4.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 8.48 | 9.41 | 6.07 | 5.6 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 7.85 | 8.35 | 5.83 | 5.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 12.06 | 13.26 | 9.12 | 12.0 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 12.49 | 14.2 | 9.96 | 12.1 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 11.54 | 13.21 | 8.58 | 10.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 6.9 | 7.82 | 4.82 | 4.0 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 12.24 | 12.35 | 9.26 | 10.9 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 12.17 | 12.83 | 8.66 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 18.63 | 19.86 | 16.21 | 7.8 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 18.71 | 20.98 | 17.22 | 7.8 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 13.12 | 13.98 | 11.32 | 7.8 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 22.31 | 23.3 | 19.91 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 21.17 | 21.84 | 29.21 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 12.41 | 12.7 | 10.29 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 23.07 | 23.68 | 18.89 | 10.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 18.01 | 18.57 | 15.13 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 16.89 | 17.96 | 14.71 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 12.51 | 17.43 | 10.87 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 29.97 | 30.07 | 26.29 | 11.5 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 156 | 164 | 46.47 | 48.9 | 34.56 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 48.66 | 53.11 | 37.5 | 12.8 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 41.67 | 48.95 | 37.06 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 63.64 | 70.83 | 57.65 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 26.35 | 29.53 | 23.88 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 66.4 | 74.85 | 113.62 | 7.8 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 64.49 | 69.57 | 117.9 | 6.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 91.5 | 97.71 | 140.91 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 396.61 | 402.91 | 368.22 | 17.7 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 321.16 | 361.31 | 311.01 | 13.4 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 61.59 | 65.27 | 113.24 | 5.0 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 8.96 | 9.4 | 6.77 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 9.57 | 9.88 | 7.34 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 14.08 | 14.6 | 10.0 | 12.5 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 13.45 | 19.76 | 10.48 | 12.8 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 12.09 | 17.04 | 9.53 | 10.9 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 6.31 | 6.72 | 4.36 | 4.0 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 10.9 | 11.91 | 8.55 | 10.9 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 10.9 | 14.09 | 8.77 | 10.8 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 24.67 | 25.15 | 34.21 | 8.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 25.0 | 25.77 | 32.15 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 19.61 | 21.24 | 28.84 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 27.84 | 28.64 | 36.4 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 36.97 | 40.2 | 67.49 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 24.26 | 24.56 | 32.75 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 32.83 | 39.26 | 41.74 | 10.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 16.71 | 18.24 | 15.5 | 8.5 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 16.1 | 18.35 | 14.89 | 8.5 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 11.36 | 12.56 | 9.75 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 27.49 | 29.19 | 25.39 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 166 | 174 | 47.19 | 52.17 | 40.4 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 44.57 | 52.4 | 42.69 | 12.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 58.34 | 60.55 | 55.62 | 13.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 360.93 | 423.84 | 369.16 | 13.5 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 31.7 | 33.91 | 27.74 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 145 | 153 | 405.87 | 437.82 | 409.25 | 36.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 376.21 | 392.07 | 379.6 | 36.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 432 | 436 | 391.55 | 416.35 | 386.43 | 36.9 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 147 | 153 | 68.34 | 68.76 | 66.36 | 20.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 214 | 218 | 68.39 | 70.26 | 78.99 | 20.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,037 | 3,039 | 49.4 | 53.53 | 56.17 | 20.6 | 100% | Full runner output | Reference |
| TypeScript: tsrs on 40 files, 3 errors | bykit run -- tsrs | 9 | 72 | 81 | 159.23 | 172.99 | 166.64 | 42.1 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsrs on 40 files, 3 errors | raw tsrs | 5 | 77 | 82 | 128.17 | 158.94 | 150.42 | 42.0 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 1067.32 | 1069.37 | 1982.12 | 246.7 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 1094.76 | 1231.22 | 2046.05 | 248.4 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 1010.17 | 1093.21 | 2001.5 | 252.0 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 270.85 | 277.4 | 351.33 | 79.0 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 108 | 113 | 298.04 | 311.5 | 358.83 | 78.5 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 199 | 201 | 248.56 | 258.04 | 319.89 | 79.0 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 797 | 804 | 2439.17 | 2470.45 | 5243.38 | 104.5 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 66 | 71 | 2484.06 | 2515.55 | 5307.23 | 102.6 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,509 | 1,512 | 2658.36 | 2755.49 | 5552.78 | 103.5 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 185 | 191 | 1230.86 | 1232.69 | 2128.46 | 126.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 1225.16 | 1248.79 | 2097.67 | 126.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 104 | 109 | 1194.28 | 1246.8 | 2054.34 | 126.1 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,578 | 1,581 | 993.88 | 1023.21 | 1882.09 | 126.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 747 | 749 | 1316.41 | 1408.36 | 2216.31 | 125.6 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 155 | 197 | 2592.12 | 2704.21 | 2560.73 | 190.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 232 | 345 | 3260.41 | 3369.67 | 3149.63 | 190.3 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 232 | 351 | 3009.92 | 3138.03 | 3011.25 | 190.3 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1316.25 | 1332.84 | 1990.76 | 188.9 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1663.37 | 1664.31 | 2183.0 | 187.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 2412.69 | 2447.75 | 2822.6 | 189.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 2084.4 | 2201.81 | 2641.67 | 189.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 130.06 | 196.2 | 15.98 | 7.7 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 1223.43 | 1362.76 | 1875.02 | 189.2 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 2386.39 | 2536.95 | 2744.25 | 188.8 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 157 | 191 | 2132.02 | 2441.93 | 2499.04 | 188.0 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1301.54 | 1447.07 | 1988.17 | 188.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 2160.26 | 2268.4 | 2489.28 | 190.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 2195.41 | 2197.21 | 2521.07 | 188.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1455.88 | 1604.89 | 1954.99 | 189.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 2028.32 | 2184.75 | 2424.83 | 188.3 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1940.63 | 1983.47 | 2381.55 | 188.6 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 15.01 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 15.84 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 15.58 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 20.52 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 137.38 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 186.24 | — | — | — | Reported | Timing only | Reference |

## Windows · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 15.72 | 17.79 | 18.75 | 1.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 2,026 | 2,032 | 15.84 | 17.1 | 18.75 | 1.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 2,026 | 2,033 | 14.53 | 15.72 | 21.88 | 11.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 17.47 | 19.93 | 23.96 | 1.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,107 | 1,124 | 16.86 | 17.37 | 20.83 | 1.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,107 | 1,125 | 15.42 | 17.63 | 27.08 | 11.4 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 16.38 | 18.15 | 16.67 | 1.7 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 512 | 518 | 16.33 | 17.16 | 12.5 | 1.7 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 512 | 519 | 13.84 | 15.03 | 9.38 | 11.2 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 16.33 | 17.16 | 45.83 | 1.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 592 | 598 | 16.19 | 16.56 | 55.21 | 1.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 592 | 599 | 14.39 | 15.53 | 47.92 | 11.6 | 17/17 runs | Matching line counts | Matched |

## Windows · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 81.75 | 88.41 | 264.58 | 2.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 41,732 | 41,738 | 101.79 | 115.44 | 325.0 | 2.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 41,732 | 41,739 | 94.08 | 114.22 | 323.96 | 11.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 80.53 | 89.01 | 256.25 | 2.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 23,333 | 23,350 | 99.23 | 109.4 | 336.46 | 2.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 23,333 | 23,351 | 94.32 | 109.07 | 331.25 | 12.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 78.33 | 88.31 | 254.17 | 2.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 10,865 | 10,871 | 97.33 | 114.91 | 318.75 | 2.4 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 10,865 | 10,872 | 79.15 | 88.08 | 270.83 | 11.7 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 77.95 | 89.12 | 250.0 | 2.5 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 12,465 | 12,471 | 97.33 | 107.25 | 315.62 | 2.4 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 12,465 | 12,472 | 84.14 | 102.22 | 304.17 | 12.0 | 17/17 runs | Matching line counts | Matched |

## Windows · Log summary · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Generic test log (5,000 tests, 3 failures) | bykit run -- | 8 | 154 | 162 | 45.63 | 47.85 | — | — | 9/9 runs | Failure summary | Reference |
| Generic test log (5,000 tests, 3 failures) | raw output | 4 | 108,040 | 108,044 | 28.13 | 29.58 | — | — | 9/9 runs | Full runner output | Reference |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 19 | 31 | 18.66 | 20.78 | 8.93 | 1.2 | 1/1 files | File edits | Reference |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 18.51 | 18.69 | 17.86 | 47.2 | 0/1 files | File edits | Reference |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 402 | 414 | 10.34 | 10.64 | 11.16 | 1.8 | 9/9 runs | Method body | Matched |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 33.41 | 34.37 | 31.25 | 4.1 | 9/9 runs | Method body | Matched |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 10 | 24 | 370.32 | 406.63 | 84.82 | 1.7 | 200/200 files | File edits | Matched |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 1032.13 | 1077.07 | 252.23 | 2.3 | 200/200 files | File edits | Matched |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 1655.8 | 2797.11 | 1912.5 | 39.8 | 4/4 files | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 278 | 422 | 4053.58 | 10024.42 | 4003.12 | 124.9 | 4/4 files | Screenshots | Reference |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 1324.9 | 1415.34 | 1490.62 | 38.8 | 100% | Page probe | Reference |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 492 | 579 | 3991.52 | 4018.03 | 4578.12 | 124.7 | 100% | Page probe | Reference |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 1330.93 | 1334.84 | 1584.38 | 39.3 | 100% | Network trace | Reference |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 292 | 378 | 3067.13 | 3283.52 | 4137.5 | 123.4 | 100% | Network trace | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1311.38 | 1323.25 | 1534.38 | 38.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 286 | 373 | 3056.27 | 3102.06 | 4040.63 | 123.5 | 100% | Accessibility tree | Reference |

## Linux · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 2.92 | 3.86 | 2.75 | 9.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 4.99 | 6.05 | 4.97 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 2.09 | 2.33 | 2.77 | 6.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 3.09 | 3.4 | 2.91 | 9.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 5.14 | 6.06 | 4.96 | 5.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 2.17 | 2.42 | 3.23 | 6.5 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 2.79 | 2.86 | 2.56 | 9.1 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 5.06 | 5.88 | 5.1 | 5.2 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 2.07 | 2.24 | 3.13 | 6.3 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 2.84 | 2.94 | 2.58 | 9.3 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 5.17 | 5.95 | 5.23 | 5.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 2.24 | 2.48 | 3.84 | 6.6 | 17/17 runs | Matching line counts | Matched |

## Linux · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 11.71 | 11.92 | 25.66 | 9.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 14.4 | 15.45 | 38.23 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 6.69 | 6.91 | 20.57 | 7.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 11.1 | 12.12 | 26.51 | 9.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 14.82 | 15.69 | 37.55 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 7.14 | 7.46 | 21.82 | 6.9 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 11.43 | 11.74 | 24.91 | 9.7 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 16.02 | 16.87 | 40.31 | 5.6 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 7.13 | 7.34 | 22.57 | 6.5 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 10.76 | 11.42 | 25.03 | 9.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 15.74 | 16.92 | 41.08 | 5.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 9.82 | 9.92 | 33.04 | 7.2 | 17/17 runs | Matching line counts | Matched |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 6.19 | 6.26 | 9.15 | 7.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 6.19 | 6.25 | 9.19 | 7.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 4.71 | 4.9 | 7.63 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 11.95 | 12.42 | 12.62 | 9.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | tokf run git diff --name-only | 8 | 450 | 458 | 13.0 | 14.45 | 13.39 | 14.1 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 10.1 | 10.78 | 19.25 | 7.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 7.19 | 7.29 | 10.36 | 6.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 16.18 | 16.45 | 16.37 | 9.4 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | tokf run git diff --numstat | 8 | 819 | 827 | 13.04 | 13.55 | 14.8 | 13.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.99 | 4.12 | 4.73 | 7.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.92 | 3.98 | 4.61 | 7.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.25 | 2.32 | 2.33 | 6.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 10.9 | 11.53 | 9.41 | 10.2 | 0/9 runs | Unified patch | Reference |
| Unified patch (one changed file) | tokf run git diff -- src/features/badge0/Table107.tsx | 15 | 54 | 69 | 11.78 | 12.23 | 8.59 | 14.1 | 0/9 runs | Unified patch | Reference |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 122 | 133 | 364.4 | 371.42 | 366.58 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 407 | 415 | 359.13 | 366.34 | 360.34 | 31.5 | 100% | Full runner output | Reference |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 215 | 225 | 367.56 | 368.87 | 364.59 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 192 | 201 | 364.0 | 366.52 | 362.38 | 31.6 | 100% | Filtered diagnostics | Reference |

## macOS · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 16.16 | 21.81 | 12.89 | 5.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 18.41 | 23.62 | 12.24 | 4.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 11.71 | 15.74 | 12.76 | 4.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 16.18 | 28.43 | 11.61 | 6.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 17.54 | 27.97 | 12.55 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 15.17 | 27.5 | 10.91 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 18.35 | 22.3 | 11.09 | 5.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 22.71 | 30.22 | 13.07 | 4.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 14.82 | 19.67 | 10.42 | 4.2 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 16.37 | 19.92 | 11.57 | 5.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 23.77 | 28.69 | 14.51 | 4.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 14.54 | 17.05 | 12.9 | 4.6 | 17/17 runs | Matching line counts | Matched |

## macOS · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 58.0 | 66.83 | 101.48 | 6.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 63.99 | 70.4 | 117.52 | 5.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 41.16 | 47.37 | 104.9 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 58.84 | 71.41 | 106.94 | 7.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 66.41 | 84.16 | 119.12 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 51.43 | 66.67 | 104.67 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 59.15 | 75.01 | 102.28 | 6.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 79.24 | 98.39 | 136.31 | 5.0 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 51.14 | 67.35 | 103.56 | 4.8 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 54.1 | 69.44 | 97.53 | 6.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 69.11 | 83.04 | 140.77 | 5.0 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 43.68 | 56.34 | 119.43 | 5.1 | 17/17 runs | Matching line counts | Matched |
