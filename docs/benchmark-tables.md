# Bykit benchmark tables

Bykit 0.4.31 · Windows x64 locally, Linux x64 and macOS arm64 on GitHub Actions · 2026-12-17 · 859 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 9.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 7.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 23.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 22.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 38.4 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 20.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 183.0 | — | — | — | Reported | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 280.98 | 301.51 | 51.34 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 133.1 | 136.84 | 62.5 | 1.2 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 217.24 | 242.33 | 171.88 | 5.8 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 364.0 | 493.21 | 328.12 | 19.0 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 14.7 | 15.47 | 6.7 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 39.95 | 43.83 | 35.71 | 7.6 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 29.86 | 31.54 | 17.86 | 6.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 15.46 | 26.8 | 4.46 | 1.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 35.56 | 37.16 | 29.02 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 45.37 | 46.38 | 42.41 | 9.3 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 27.33 | 28.99 | 22.32 | 6.1 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 26.52 | 28.59 | 17.86 | 2.3 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 1107.21 | 1132.67 | 705.36 | 129.3 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 40.09 | 42.55 | 37.95 | 6.9 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 165.9 | 170.73 | 53.57 | 2.3 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1196.51 | 1207.68 | 656.25 | 128.9 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only | Release port | Reference |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 41 | 50 | 37.32 | 47.12 | 6.7 | 1.2 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 129.38 | 150.74 | 93.75 | 14.1 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 81.49 | 84.75 | 58.04 | 53.1 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 785.49 | 796.12 | 24.55 | 1.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1158.6 | 1338.85 | 254.46 | 6.1 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 896.88 | 970.9 | 323.66 | 6.1 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1304.19 | 1324.02 | 84.82 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1212.78 | 1219.12 | 93.75 | 12.6 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 145 | 187 | 996.74 | 1107.63 | 2103.12 | 119.2 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 1743.0 | 1821.22 | 4196.88 | 129.6 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 630.13 | 682.43 | 1575.0 | 85.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1027.77 | 1106.65 | 2434.38 | 107.0 | 100% | Page probe | Reference |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 18.41 | 19.37 | 20.09 | 1.7 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 16.93 | 19.07 | 13.39 | 1.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 2,026 | 2,032 | 17.38 | 17.87 | 29.02 | 3.1 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 32.57 | 35.6 | 62.5 | 4.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 37.18 | 37.82 | 33.48 | 6.0 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 37.71 | 166.05 | 31.25 | 6.0 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 10.72 | 12.6 | 6.7 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 10.47 | 165.42 | 8.93 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 15.82 | 16.47 | 11.16 | 5.8 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 16.99 | 17.63 | 13.39 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 10.3 | 10.73 | 4.46 | 1.3 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 11.91 | 12.04 | 11.16 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 12.57 | 15.31 | 6.7 | 1.7 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 14.05 | 15.46 | 8.93 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 18.54 | 19.35 | 13.39 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 399 | 459 | 35.74 | 36.58 | 24.55 | 6.3 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 12.61 | 165.04 | 2.23 | 1.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 13.8 | 166.33 | 6.7 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 189.98 | 200.23 | 35.71 | 6.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 56.38 | 63.09 | 49.11 | 19.0 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 163.35 | 203.68 | 6.7 | 1.1 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 44.15 | 48.02 | 40.18 | 7.3 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 206.24 | 221.27 | 53.57 | 19.6 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 35.11 | 204.65 | 22.32 | 1.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 41.95 | 42.42 | 31.25 | 7.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 50.15 | 52.3 | 42.41 | 18.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 13.16 | 14.23 | 6.7 | 1.1 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 14.02 | 17.6 | 11.16 | 1.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 32.71 | 204.94 | 31.25 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 10.81 | 158.89 | 6.7 | 1.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 147.98 | 190.88 | 24.55 | 1.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 30.97 | 32.71 | 26.79 | 6.1 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 63.74 | 78.38 | 93.75 | 3.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 67.51 | 177.61 | 142.86 | 3.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 65.02 | 68.16 | 64.73 | 7.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 236.88 | 319.78 | 98.21 | 7.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 150.98 | 326.06 | 214.29 | 6.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 92.98 | 471.79 | 176.34 | 6.1 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 153.58 | 259.33 | 167.41 | 6.1 | all files identical | File edits | Matched |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 40.41 | 43.98 | 37.95 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 192.51 | 209.14 | 33.48 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 38.72 | 43.73 | 42.41 | 2.1 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 45.15 | 246.33 | 82.59 | 2.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 198.46 | 207.89 | 60.27 | 2.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 37.85 | 38.68 | 22.32 | 3.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 36.28 | 38.28 | 31.25 | 3.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 33.92 | 40.89 | 37.95 | 3.1 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 42.6 | 65.64 | 42.41 | 5.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 29.49 | 32.92 | 24.55 | 5.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 235.92 | 256.81 | 91.52 | 6.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 93.99 | 233.76 | 142.86 | 6.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 142 | 150 | 46.03 | 203.29 | 35.71 | 5.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 29.24 | 32.57 | 24.55 | 5.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 90.08 | 234.55 | 127.23 | 6.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 92.18 | 233.86 | 136.16 | 6.1 | Partial: 86% | Log excerpt | Reference |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 121.66 | 159.85 | 392.86 | 4.3 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 56.66 | 184.47 | 308.04 | 4.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 41,732 | 41,738 | 103.4 | 245.81 | 381.7 | 3.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 107.5 | 370.32 | 696.43 | 35.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 630.3 | 867.1 | 616.07 | 6.1 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 527.49 | 988.79 | 589.29 | 6.1 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 14.9 | 15.85 | 15.62 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 15.04 | 16.28 | 8.93 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 18.83 | 20.59 | 15.62 | 5.8 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 19.66 | 23.41 | 11.16 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 12.89 | 14.01 | 11.16 | 1.2 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 16.62 | 200.46 | 6.7 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 15.31 | 16.21 | 13.39 | 2.3 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 15.08 | 20.54 | 13.39 | 2.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 20.23 | 22.85 | 13.39 | 5.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 425 | 485 | 42.9 | 46.75 | 37.95 | 7.6 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 11.57 | 13.08 | 2.23 | 1.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 11.82 | 12.44 | 13.39 | 1.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 39.87 | 41.8 | 40.18 | 6.1 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 55.19 | 59.35 | 40.18 | 19.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 15.91 | 17.19 | 8.93 | 2.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 39.8 | 44.6 | 35.71 | 7.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 57.79 | 60.31 | 46.88 | 20.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 51.03 | 232.23 | 33.48 | 4.3 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 56.62 | 248.06 | 49.11 | 7.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 226.13 | 237.41 | 64.73 | 26.5 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 12.82 | 13.58 | 8.93 | 1.1 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 16.38 | 18.57 | 8.93 | 1.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 41.56 | 46.75 | 37.95 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 32.63 | 36.62 | 24.55 | 3.3 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 55.66 | 66.38 | 40.18 | 3.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 59.05 | 64.37 | 46.88 | 8.4 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 871.05 | 904.6 | 1821.43 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 875.85 | 1112.37 | 1593.75 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 545.14 | 657.98 | 526.79 | 7.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 3983.07 | 4256.11 | 1417.41 | 8.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 1782.29 | 2163.56 | 1571.43 | 6.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 343.73 | 598.98 | 698.66 | 6.1 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 1266.28 | 1320.42 | 1421.88 | 6.1 | all files identical | File edits | Matched |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 44.46 | 52.35 | 87.05 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 42.48 | 48.42 | 73.66 | 12.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 44.97 | 50.66 | 55.8 | 12.4 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 62.87 | 68.38 | 160.71 | 12.4 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 59.09 | 60.93 | 89.29 | 12.4 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 35.02 | 35.75 | 33.48 | 5.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 36.09 | 39.55 | 35.71 | 5.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 36.36 | 41.81 | 49.11 | 5.7 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 52.23 | 60.05 | 44.64 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 30.82 | 31.05 | 22.32 | 5.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 102.32 | 108.11 | 82.59 | 6.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 140.28 | 152.61 | 102.68 | 6.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 155 | 163 | 46.45 | 49.86 | 42.41 | 5.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 30.24 | 31.61 | 24.55 | 5.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 94.33 | 97.36 | 107.14 | 6.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 137.76 | 146.98 | 118.3 | 6.1 | Partial: 86% | Log excerpt | Reference |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 17.8 | 18.56 | 8.93 | 1.6 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 17.35 | 18.79 | 17.86 | 1.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 50.75 | 54.75 | 58.04 | 3.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 193.56 | 334.16 | 102.68 | 5.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 116.54 | 117.73 | 91.52 | 5.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 18.23 | 18.7 | 11.16 | 2.9 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 11.54 | 11.66 | 6.7 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 10.38 | 11.53 | 4.46 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 31.4 | 33.77 | 20.09 | 2.8 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 33.42 | 34.17 | 24.55 | 2.6 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 31.98 | 37.95 | 13.39 | 2.5 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.09 | 13.57 | 8.93 | 1.1 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 32.01 | 32.23 | 20.09 | 2.4 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 32.72 | 36.66 | 22.32 | 2.4 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 33.69 | 34.78 | 35.71 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 33.95 | 35.14 | 29.02 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 33.18 | 37.48 | 53.57 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 69.41 | 70.42 | 49.11 | 2.4 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 39.5 | 40.08 | 64.73 | 2.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 34.45 | 36.52 | 31.25 | 2.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 74.02 | 75.76 | 82.59 | 2.4 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 29.63 | 32.66 | 29.02 | 3.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 31.05 | 31.99 | 29.02 | 3.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 28.15 | 29.18 | 29.02 | 3.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 98.52 | 99.36 | 95.98 | 3.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 38.61 | 39.69 | 31.25 | 5.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 81.58 | 82.12 | 35.71 | 5.8 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 86.22 | 103.43 | 62.5 | 5.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 94.0 | 102.49 | 82.59 | 5.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 26.75 | 27.29 | 24.55 | 5.8 | 100% | Full runner output | Reference |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 43.6 | 44.92 | 209.82 | 4.3 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 43.36 | 185.15 | 261.16 | 4.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 92.14 | 244.7 | 296.88 | 4.1 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1021.08 | 1087.64 | 872.77 | 8.7 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 869.59 | 1043.46 | 830.36 | 6.0 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 46.98 | 50.99 | 245.54 | 4.1 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 12.68 | 12.82 | 4.46 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 11.34 | 159.38 | 13.39 | 2.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 31.53 | 33.69 | 17.86 | 3.1 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 35.24 | 179.78 | 20.09 | 3.5 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 31.43 | 33.95 | 13.39 | 2.5 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 10.39 | 10.8 | 4.46 | 1.1 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 29.85 | 180.52 | 11.16 | 2.4 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 33.46 | 36.74 | 13.39 | 2.4 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 42.23 | 44.35 | 55.8 | 12.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 40.91 | 41.64 | 58.04 | 12.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 42.43 | 192.75 | 109.38 | 12.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 78.34 | 79.81 | 66.96 | 12.4 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 61.41 | 201.56 | 127.23 | 12.4 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 51.99 | 57.14 | 84.82 | 12.5 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 95.38 | 97.71 | 102.68 | 12.4 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 31.83 | 33.04 | 49.11 | 5.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 30.95 | 34.11 | 33.48 | 5.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 28.9 | 32.34 | 42.41 | 5.7 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 104.41 | 109.93 | 120.54 | 5.7 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 44.01 | 45.43 | 37.95 | 5.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 83.24 | 104.99 | 42.41 | 5.8 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 85.93 | 119.67 | 75.89 | 5.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 388.12 | 421.01 | 392.86 | 5.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 28.35 | 30.77 | 26.79 | 5.9 | 100% | Full runner output | Reference |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 133 | 141 | 770.1 | 778.7 | 743.75 | 40.3 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 833.37 | 842.62 | 778.12 | 40.4 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 448 | 452 | 737.56 | 743.23 | 696.88 | 40.3 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 137 | 143 | 88.24 | 89.31 | 100.0 | 3.2 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 214 | 218 | 131.04 | 131.73 | 168.75 | 4.0 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 71.9 | 72.42 | 90.62 | 3.2 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 657.67 | 716.18 | 1400.0 | 228.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 703.31 | 710.42 | 1531.25 | 228.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 675.7 | 679.97 | 1415.62 | 228.6 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 286.73 | 292.87 | 337.5 | 83.9 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 111 | 116 | 327.51 | 338.62 | 331.25 | 84.1 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 163 | 165 | 280.98 | 285.57 | 359.38 | 84.8 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | — | — | — | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | — | — | — | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | — | — | — | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 180 | 186 | 315.85 | 318.24 | 346.88 | 61.2 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 547 | 551 | 341.3 | 343.66 | 350.0 | 61.4 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 105 | 110 | 358.38 | 496.5 | 384.38 | 61.2 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | — | — | — | — | — | — | — | skipped: jest not installed | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 559 | 561 | 300.19 | 312.14 | 346.88 | 61.2 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 142 | 184 | 860.32 | 917.03 | 2262.5 | 117.5 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 180 | 293 | 1324.87 | 1390.78 | 2928.12 | 129.2 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 180 | 299 | 1123.28 | 1125.96 | 2706.25 | 125.8 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 605.08 | 620.34 | 1675.0 | 80.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 907.28 | 964.77 | 1731.25 | 99.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 916.85 | 986.86 | 2743.75 | 112.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 828.16 | 858.65 | 2493.75 | 108.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 121.89 | 122.26 | 56.25 | 3.4 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 564.6 | 607.6 | 1565.62 | 74.0 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 898.06 | 1045.34 | 2612.5 | 108.0 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 156 | 190 | 828.52 | 852.25 | 2287.5 | 99.0 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 565.95 | 703.21 | 1637.5 | 102.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 882.2 | 900.4 | 2493.75 | 108.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 818.67 | 848.31 | 2496.88 | 108.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 608.52 | 614.4 | 1737.5 | 102.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 879.62 | 952.6 | 2668.75 | 107.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 764.67 | 782.83 | 2350.0 | 105.2 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 14.19 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 14.79 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 13.71 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 15.6 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 34.08 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 37.57 | — | — | — | Reported | Timing only | Reference |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 1.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 1.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 10.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 23.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 1.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 21.0 | 24.73 | 15.71 | 8.4 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 20.49 | 26.21 | 15.41 | 8.6 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 92.25 | 92.83 | 88.27 | 9.4 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 230.89 | 324.56 | 226.64 | 45.2 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 3.08 | 3.11 | 2.33 | 8.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 33.73 | 33.81 | 32.84 | 11.8 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 17.71 | 17.79 | 17.08 | 10.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 3.18 | 3.23 | 2.5 | 8.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 26.87 | 27.1 | 26.35 | 11.6 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 41.24 | 41.45 | 40.76 | 13.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 17.44 | 17.61 | 16.93 | 10.3 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 73 | 79 | 3.97 | 4.16 | 3.74 | 7.0 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 9.63 | 14.71 | 9.23 | 3.9 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 19.32 | 19.45 | 8.74 | 6.9 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 15.34 | 17.97 | 12.53 | 3.6 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 30 | 39 | 2.23 | 2.3 | 2.17 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 48.97 | 50.74 | 50.53 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 36.62 | 36.93 | 40.77 | — | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 755.73 | 755.76 | 5.94 | 7.4 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1026.0 | 1026.49 | 25.26 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 770.74 | 771.43 | 70.32 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 857.94 | 858.47 | 56.61 | 23.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 758.25 | 759.62 | 57.81 | 23.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 134 | 176 | 716.63 | 740.62 | 1004.56 | 226.0 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1640.68 | 1681.24 | 2618.72 | 218.3 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 469.39 | 480.13 | 792.0 | 223.8 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 830.65 | 835.73 | 1227.04 | 214.4 | 100% | Page probe | Reference |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.69 | 3.84 | 4.39 | 9.4 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.97 | 3.98 | 3.65 | 9.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 5.4 | 6.35 | 6.0 | 5.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 3.02 | 3.21 | 4.37 | 5.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 4.28 | 4.43 | 3.12 | 2.5 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 4.23 | 4.26 | 2.94 | 2.5 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 2.78 | 2.8 | 2.58 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 2.78 | 2.82 | 2.52 | 8.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 2.44 | 2.58 | 2.29 | 7.3 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.51 | 2.6 | 1.37 | 2.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 2.59 | 2.68 | 2.42 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 3.1 | 3.17 | 2.81 | 8.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 2.72 | 2.96 | 2.57 | 8.7 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 2.75 | 2.79 | 2.54 | 8.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 1.46 | 1.49 | 1.26 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 17.01 | 17.09 | 16.64 | 10.5 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 2.01 | 2.03 | 1.74 | 7.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.31 | 2.56 | 2.18 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 18.32 | 18.6 | 18.02 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 27.17 | 28.17 | 27.75 | 45.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 2.1 | 2.13 | 1.84 | 7.6 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 18.88 | 18.99 | 18.38 | 10.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 27.17 | 27.66 | 27.69 | 47.2 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 4.87 | 4.97 | 4.59 | 8.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 21.84 | 22.03 | 20.45 | 10.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 26.59 | 27.12 | 25.68 | 43.2 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 2.19 | 2.31 | 1.88 | 8.7 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.76 | 1.8 | 1.5 | 4.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 15.55 | 16.51 | 15.62 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 2.29 | 2.32 | 1.91 | 8.5 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 3.26 | 3.51 | 2.86 | 4.6 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 15.84 | 16.13 | 15.73 | 11.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 15.81 | 20.17 | 10.68 | 9.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 35.68 | 58.52 | 11.23 | 9.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 38.16 | 68.97 | 31.37 | 11.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 61.03 | 76.04 | 40.1 | 12.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 14.5 | 14.76 | 11.08 | 3.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 17.51 | 23.78 | 15.23 | 5.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 4.06 | 4.23 | 3.9 | 7.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 4.11 | 4.17 | 3.87 | 7.5 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 2.45 | 2.46 | 2.19 | 5.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 4.84 | 5.05 | 6.47 | 8.4 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 2.9 | 2.98 | 2.66 | 5.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.48 | 3.72 | 3.5 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.55 | 3.7 | 3.49 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.8 | 1.85 | 1.53 | 5.3 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 135 | 143 | 16.35 | 16.44 | 15.45 | 9.3 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 11.77 | 12.17 | 11.6 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 13.61 | 14.02 | 16.03 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 13.28 | 13.46 | 14.28 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 132 | 140 | 16.26 | 16.37 | 15.31 | 9.4 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 11.65 | 12.46 | 11.49 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 13.53 | 13.82 | 15.85 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 13.18 | 13.26 | 14.15 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 18.31 | 19.2 | 39.95 | 10.9 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 13.66 | 13.69 | 35.86 | 9.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 18.16 | 18.5 | 48.84 | 5.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 32.81 | 32.96 | 57.9 | 36.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 55.12 | 55.29 | 54.09 | 2.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 52.46 | 52.61 | 51.22 | 2.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 4.12 | 4.21 | 3.93 | 9.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 3.99 | 4.11 | 3.83 | 9.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 2.46 | 2.56 | 2.28 | 7.3 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.48 | 3.51 | 2.3 | 2.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.64 | 2.71 | 2.45 | 4.9 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 4.47 | 4.61 | 4.17 | 9.2 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 4.19 | 4.39 | 4.01 | 8.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 4.14 | 4.24 | 3.91 | 9.1 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 1.78 | 1.87 | 1.59 | 2.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 17.92 | 18.08 | 17.56 | 11.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 2.01 | 2.05 | 1.73 | 7.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 2.31 | 3.32 | 2.13 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 18.26 | 18.39 | 17.81 | 10.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 27.02 | 27.48 | 27.24 | 45.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 4.82 | 4.85 | 4.49 | 8.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 20.68 | 20.96 | 20.48 | 11.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 29.84 | 30.31 | 30.31 | 48.7 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 12.81 | 13.8 | 10.91 | 10.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 34.64 | 34.83 | 33.24 | 12.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 39.47 | 40.04 | 38.6 | 47.7 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 2.22 | 2.28 | 1.9 | 8.9 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.8 | 1.83 | 1.52 | 4.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 15.67 | 16.01 | 15.59 | 11.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 8.7 | 8.85 | 8.42 | 10.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 17.7 | 17.77 | 17.2 | 6.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 22.61 | 22.68 | 22.28 | 13.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 173.76 | 273.55 | 114.63 | 11.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 133.37 | 183.35 | 125.45 | 11.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 263.67 | 314.03 | 167.08 | 11.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 1183.18 | 1983.44 | 239.09 | 12.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 200.97 | 254.05 | 107.06 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 188.52 | 229.25 | 133.95 | 5.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 11.16 | 11.69 | 16.95 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 11.53 | 11.68 | 16.98 | 7.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 9.66 | 10.21 | 15.1 | 5.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 16.48 | 16.83 | 29.42 | 8.3 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 13.45 | 13.66 | 18.77 | 6.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.78 | 5.08 | 7.0 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.77 | 9.15 | 7.43 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.85 | 3.9 | 3.31 | 6.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 145 | 153 | 21.92 | 22.03 | 20.88 | 9.5 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 14.55 | 14.98 | 14.16 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 16.63 | 16.98 | 19.06 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 16.23 | 16.33 | 17.7 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 146 | 154 | 21.95 | 22.01 | 20.78 | 9.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 14.4 | 14.79 | 14.13 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 16.61 | 16.74 | 19.04 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 16.32 | 16.39 | 17.86 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 3.9 | 3.96 | 4.49 | 9.3 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 3.85 | 4.23 | 3.76 | 9.2 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 12.56 | 14.12 | 12.05 | 10.4 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 26.71 | 27.59 | 18.63 | 15.0 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 15.81 | 16.35 | 12.39 | 10.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 5.69 | 6.54 | 6.21 | 5.3 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 4.74 | 5.07 | 3.6 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 3.22 | 3.55 | 2.92 | 8.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 7.47 | 18.01 | 6.09 | 10.5 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 9.14 | 10.46 | 5.8 | 10.7 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 6.72 | 8.73 | 4.77 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.19 | 2.22 | 1.85 | 7.6 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 6.95 | 7.65 | 4.51 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 6.31 | 7.29 | 4.38 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 6.5 | 6.58 | 5.94 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 5.99 | 6.08 | 5.59 | 7.3 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 4.06 | 4.12 | 3.75 | 5.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 13.24 | 19.4 | 9.27 | 14.3 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 7.03 | 7.28 | 8.71 | 8.3 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 4.52 | 5.0 | 4.34 | 5.3 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 11.97 | 15.34 | 9.53 | 9.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.41 | 4.82 | 3.95 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.42 | 3.63 | 3.4 | 8.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.75 | 1.77 | 1.49 | 5.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 9.79 | 10.12 | 8.07 | 10.3 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 134 | 142 | 14.95 | 15.02 | 14.36 | 9.2 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 24.31 | 26.04 | 20.34 | 14.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 23.35 | 32.85 | 22.21 | 11.4 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 33.42 | 35.95 | 31.23 | 14.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 11.04 | 11.3 | 10.78 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 18.75 | 18.88 | 39.99 | 11.2 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 13.65 | 13.95 | 35.8 | 9.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 46.47 | 51.67 | 63.87 | 15.6 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 101.42 | 161.61 | 99.24 | 21.4 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 71.77 | 85.49 | 70.19 | 15.6 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 17.8 | 18.4 | 49.41 | 5.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 4.86 | 4.95 | 4.5 | 9.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 4.46 | 4.49 | 4.17 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.26 | 21.43 | 7.25 | 10.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.38 | 10.02 | 7.79 | 11.7 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 7.94 | 16.24 | 5.3 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 2.2 | 2.23 | 1.86 | 7.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 5.88 | 6.83 | 4.4 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 6.52 | 8.59 | 4.66 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 9.12 | 9.32 | 14.76 | 7.1 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 9.14 | 9.19 | 14.73 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 7.11 | 7.48 | 12.76 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 14.84 | 15.63 | 19.33 | 12.2 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 13.5 | 14.39 | 26.88 | 8.3 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 10.14 | 10.19 | 15.68 | 6.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 48.59 | 59.99 | 23.44 | 14.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 5.16 | 5.35 | 5.75 | 8.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.81 | 4.96 | 5.52 | 8.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.89 | 3.02 | 2.88 | 5.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 12.36 | 12.94 | 11.81 | 11.2 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 143 | 151 | 21.93 | 22.02 | 20.99 | 9.7 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 31.34 | 36.73 | 30.73 | 16.2 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 73.81 | 89.2 | 45.37 | 16.7 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 322.46 | 378.81 | 243.31 | 16.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 14.53 | 14.67 | 14.18 | 9.2 | 100% | Full runner output | Reference |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 125 | 133 | 348.1 | 350.88 | 352.99 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 190 | 193 | 359.8 | 364.15 | 351.35 | 31.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 406 | 410 | 351.97 | 355.26 | 353.14 | 31.7 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 127 | 133 | 28.63 | 28.72 | 37.46 | 17.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 211 | 215 | 43.92 | 114.41 | 50.88 | 17.4 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,006 | 3,008 | 24.9 | 24.91 | 35.39 | 17.5 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 829.5 | 834.79 | 1674.89 | 247.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 826.72 | 858.44 | 1649.17 | 245.3 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 807.87 | 820.91 | 1634.75 | 246.7 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 190.48 | 192.57 | 242.73 | 90.6 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 108 | 113 | 207.61 | 222.48 | 241.81 | 85.3 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 124 | 126 | 185.65 | 188.27 | 237.43 | 85.6 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 727 | 734 | 1660.8 | 1671.18 | 4772.98 | 125.5 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 41 | 46 | 1714.75 | 1745.16 | 4736.65 | 123.8 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,407 | 1,410 | 1653.34 | 1680.19 | 4750.44 | 124.2 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 165 | 171 | 938.66 | 948.16 | 2312.98 | 136.8 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 926.86 | 965.23 | 2312.44 | 135.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 938.45 | 1013.88 | 2310.42 | 138.4 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,501 | 1,504 | 842.19 | 844.79 | 2201.89 | 137.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 918.41 | 921.41 | 2330.17 | 134.1 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 132 | 174 | 796.24 | 902.04 | 982.0 | 225.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 140 | 253 | 825.67 | 869.81 | 1428.96 | 228.6 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 140 | 259 | 792.02 | 842.54 | 1404.33 | 228.1 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 436.53 | 462.21 | 801.4 | 223.8 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 490.66 | 528.89 | 907.44 | 222.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 698.76 | 752.6 | 1216.38 | 227.8 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 638.41 | 663.7 | 1177.37 | 226.1 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 104.59 | 104.62 | 2.5 | 7.2 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 448.93 | 458.87 | 810.0 | 223.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 154 | 186 | 679.19 | 697.81 | 1225.64 | 225.8 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 159 | 193 | 652.32 | 741.83 | 1203.28 | 225.1 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 466.13 | 527.53 | 845.47 | 224.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 675.61 | 688.17 | 1270.22 | 226.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 653.47 | 677.37 | 1244.18 | 225.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 467.53 | 517.29 | 840.0 | 223.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 668.36 | 685.0 | 1245.85 | 226.0 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 706.07 | 712.59 | 1173.42 | 226.6 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 3.79 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 9.9 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 3.03 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 11.27 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 32.28 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 48.84 | — | — | — | Reported | Timing only | Reference |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 7.2 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 5.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 12.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 32.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 54.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 6.6 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 50.05 | 57.17 | 33.73 | 4.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 50.52 | 61.55 | 33.24 | 4.4 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 162.17 | 168.36 | 141.04 | 13.0 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 350.98 | 354.38 | 322.23 | 42.1 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 6.64 | 7.21 | 4.22 | 4.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 35.37 | 36.05 | 32.88 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 23.58 | 25.19 | 21.31 | 14.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 7.05 | 7.27 | 4.32 | 4.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 29.61 | 29.73 | 27.48 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 40.32 | 51.43 | 39.15 | 17.7 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 23.08 | 24.8 | 20.91 | 14.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 69 | 75 | 8.76 | 8.97 | 4.75 | 3.5 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 63 | 80 | 18.81 | 46.07 | 15.95 | 1.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 87.11 | 100.39 | 6.86 | 3.5 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 31.57 | 39.65 | 24.96 | 1.9 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 52 | 61 | 6.98 | 12.09 | 5.7 | 3.6 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 0 | 11 | 20015.49 | 20019.6 | 59.43 | 22.6 | FAILED in 8 of 8 runs | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 70.73 | 84.51 | 58.91 | 45.4 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 935.09 | 1004.48 | 6.31 | 3.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1241.1 | 1290.17 | 53.78 | 7.8 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 941.69 | 964.71 | 90.75 | 7.8 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1090.15 | 1203.25 | 71.54 | 25.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 907.76 | 986.53 | 74.08 | 25.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 156 | 198 | 1894.55 | 1925.57 | 1673.91 | 192.8 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 2854.95 | 2903.04 | 3025.09 | 185.1 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 943.4 | 972.92 | 1346.54 | 190.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1443.72 | 1489.13 | 1494.37 | 180.7 | 100% | Page probe | Reference |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 8.91 | 18.29 | 9.83 | 5.9 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 10.58 | 24.55 | 10.13 | 5.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 17.67 | 23.21 | 9.03 | 4.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 12.95 | 25.02 | 11.9 | 8.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 11.26 | 16.91 | 10.44 | 1.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 11.06 | 15.32 | 11.13 | 1.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 5.66 | 7.03 | 4.75 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 5.82 | 6.66 | 4.72 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 3.37 | 3.51 | 2.11 | 1.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 4.09 | 5.72 | 3.12 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 5.3 | 6.27 | 4.1 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 6.72 | 12.99 | 5.4 | 5.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 8.35 | 11.47 | 5.54 | 5.4 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 8.32 | 11.75 | 6.09 | 5.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 5.6 | 5.91 | 3.56 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 30.62 | 37.33 | 26.59 | 14.2 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.15 | 9.0 | 4.27 | 3.8 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 8.72 | 9.77 | 4.69 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 34.7 | 40.77 | 31.1 | 14.5 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 55.81 | 58.84 | 42.96 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 7.82 | 8.13 | 4.39 | 3.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 26.53 | 33.02 | 24.8 | 14.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 42.43 | 58.61 | 42.02 | 43.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 11.55 | 11.78 | 8.06 | 4.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 28.76 | 30.29 | 25.53 | 14.4 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 40.24 | 42.27 | 38.8 | 41.0 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 6.13 | 7.28 | 4.15 | 4.7 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 14.35 | 17.58 | 11.76 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 28.06 | 33.98 | 26.13 | 14.8 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 5.57 | 6.1 | 4.31 | 4.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 27.51 | 27.69 | 21.74 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 27.69 | 30.19 | 24.39 | 14.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 26.78 | 37.99 | 18.05 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 22.05 | 26.46 | 17.71 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 39.21 | 39.95 | 34.19 | 15.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 50.75 | 55.74 | 46.74 | 16.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 22.86 | 24.42 | 22.2 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 29.68 | 31.31 | 22.82 | 4.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 12.81 | 13.99 | 11.21 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 13.03 | 14.19 | 11.14 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 9.17 | 9.24 | 7.55 | 8.0 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 14.05 | 14.82 | 19.24 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 9.68 | 10.06 | 8.1 | 8.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 11.99 | 13.05 | 10.61 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 12.49 | 13.28 | 10.74 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 8.28 | 9.08 | 6.88 | 8.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 157 | 165 | 32.43 | 33.7 | 22.36 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 19.57 | 20.38 | 17.13 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 22.54 | 25.38 | 21.53 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 23.08 | 23.97 | 22.11 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 156 | 164 | 34.51 | 37.14 | 23.55 | 12.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 19.8 | 20.31 | 17.25 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 23.79 | 24.55 | 22.18 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 22.4 | 24.57 | 22.53 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 50.23 | 56.45 | 74.06 | 8.1 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 44.12 | 46.64 | 66.02 | 6.6 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 47.06 | 50.01 | 69.18 | 4.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 51.44 | 63.76 | 84.92 | 39.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 579.7 | 618.08 | 575.2 | 1.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 612.68 | 621.61 | 585.45 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 9.89 | 12.17 | 6.86 | 5.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 11.51 | 11.71 | 7.63 | 5.9 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 6.99 | 8.92 | 3.02 | 1.4 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 11.0 | 13.32 | 8.22 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 7.49 | 9.18 | 5.19 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 9.96 | 10.18 | 6.32 | 5.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 9.78 | 10.41 | 6.13 | 5.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 10.23 | 10.49 | 6.1 | 5.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 9.48 | 10.15 | 5.57 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 29.47 | 30.4 | 23.66 | 15.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 7.99 | 8.85 | 3.95 | 3.8 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 8.11 | 8.17 | 4.24 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 31.97 | 32.38 | 26.64 | 14.3 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 55.64 | 57.44 | 43.88 | 43.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 9.67 | 10.6 | 6.22 | 5.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 32.51 | 32.85 | 26.5 | 15.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 58.13 | 59.12 | 45.91 | 44.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 15.17 | 15.31 | 12.03 | 7.7 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 40.74 | 62.81 | 36.93 | 16.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 48.18 | 54.26 | 48.3 | 45.7 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 8.32 | 8.85 | 4.22 | 4.7 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 15.74 | 15.89 | 10.85 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 31.09 | 31.8 | 24.81 | 14.8 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 13.58 | 13.86 | 9.56 | 7.1 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 42.37 | 44.12 | 33.22 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 34.6 | 35.99 | 28.55 | 16.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 231.68 | 246.05 | 274.45 | 8.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 216.05 | 261.6 | 271.08 | 8.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 204.16 | 209.9 | 196.01 | 15.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 365.76 | 399.06 | 308.2 | 16.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 254.91 | 278.98 | 256.98 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 218.35 | 246.17 | 248.98 | 5.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 27.56 | 28.08 | 30.44 | 8.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 27.39 | 28.28 | 30.93 | 8.7 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 24.03 | 25.42 | 27.4 | 8.7 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 35.21 | 35.57 | 52.61 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 28.34 | 29.9 | 31.8 | 8.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 13.69 | 14.5 | 12.24 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 13.24 | 14.09 | 12.29 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 9.61 | 10.0 | 7.81 | 8.6 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 166 | 174 | 38.68 | 40.67 | 27.7 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 21.92 | 22.74 | 19.57 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 27.47 | 33.39 | 30.52 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 26.35 | 28.15 | 29.26 | 12.8 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 171 | 179 | 35.93 | 41.09 | 28.57 | 12.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 22.29 | 22.68 | 19.6 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 30.08 | 34.66 | 32.17 | 12.9 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 31.91 | 35.02 | 30.52 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 7.11 | 7.38 | 7.3 | 5.9 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 7.88 | 8.08 | 6.5 | 5.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 23.5 | 24.69 | 13.47 | 11.9 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 28.87 | 29.76 | 25.93 | 12.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 24.1 | 25.9 | 21.98 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 16.08 | 16.18 | 7.08 | 4.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 5.25 | 5.44 | 3.95 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 5.05 | 5.14 | 3.83 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 7.69 | 8.77 | 6.2 | 12.1 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 7.69 | 8.49 | 6.16 | 12.1 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 7.31 | 8.44 | 5.65 | 10.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 4.27 | 4.79 | 3.07 | 3.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 7.59 | 8.18 | 5.93 | 10.9 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.28 | 7.47 | 5.58 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 11.5 | 12.34 | 9.97 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 11.48 | 13.6 | 10.11 | 7.8 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 7.97 | 8.95 | 6.71 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 13.21 | 13.32 | 11.23 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 12.74 | 12.86 | 17.83 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 8.55 | 8.78 | 7.17 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 14.17 | 14.46 | 12.48 | 10.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 11.91 | 12.24 | 10.07 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 11.71 | 13.03 | 10.34 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 7.9 | 8.76 | 6.45 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 19.32 | 20.1 | 17.29 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 155 | 163 | 27.27 | 32.27 | 21.78 | 12.8 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 27.01 | 28.64 | 24.09 | 12.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 26.49 | 28.51 | 25.47 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 40.37 | 42.97 | 38.11 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 18.81 | 20.1 | 16.81 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 35.36 | 42.94 | 63.16 | 8.1 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 41.62 | 44.2 | 58.04 | 6.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 52.91 | 55.36 | 76.07 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 216.35 | 217.31 | 211.13 | 17.7 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 188.87 | 190.58 | 185.14 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 42.05 | 44.25 | 63.97 | 4.9 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 6.9 | 6.91 | 5.39 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 6.75 | 7.34 | 5.36 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 8.76 | 9.38 | 6.93 | 12.6 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 9.69 | 9.93 | 7.29 | 12.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 8.23 | 8.38 | 6.21 | 10.9 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 4.7 | 5.15 | 3.28 | 3.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 8.06 | 8.8 | 6.2 | 11.0 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 8.09 | 8.82 | 6.13 | 10.8 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 16.77 | 18.22 | 20.67 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 16.73 | 17.74 | 20.26 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 12.91 | 13.21 | 16.6 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 18.81 | 18.89 | 22.02 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 25.51 | 27.26 | 45.86 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 19.05 | 20.39 | 23.25 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 26.18 | 26.68 | 29.77 | 10.9 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 12.41 | 13.58 | 11.46 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 11.52 | 13.81 | 11.4 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 8.0 | 8.31 | 6.74 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 19.28 | 24.0 | 19.07 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 164 | 172 | 39.18 | 40.15 | 28.86 | 12.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 33.71 | 39.22 | 30.98 | 13.0 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 38.47 | 40.02 | 39.07 | 14.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 313.72 | 324.55 | 289.76 | 13.5 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 23.2 | 23.95 | 20.49 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 146 | 154 | 264.84 | 265.74 | 252.64 | 36.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 192 | 195 | 257.73 | 258.83 | 251.42 | 37.0 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 431 | 435 | 251.91 | 261.57 | 249.91 | 36.7 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 150 | 156 | 45.3 | 47.4 | 40.91 | 20.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 215 | 219 | 42.89 | 45.65 | 47.4 | 20.5 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,036 | 3,038 | 36.74 | 39.14 | 36.46 | 20.6 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 587.55 | 599.05 | 1169.28 | 246.8 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 568.01 | 574.25 | 1143.81 | 247.3 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 552.75 | 627.35 | 1166.7 | 246.4 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 189.35 | 193.84 | 213.65 | 78.8 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 111 | 116 | 179.33 | 181.65 | 210.09 | 78.6 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 196 | 198 | 179.26 | 179.58 | 210.73 | 79.0 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 793 | 800 | 1678.63 | 1765.81 | 3480.48 | 104.3 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 65 | 70 | 1671.78 | 1677.52 | 3480.43 | 100.6 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,505 | 1,508 | 1611.14 | 1620.63 | 3383.3 | 101.4 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 186 | 192 | 731.75 | 754.41 | 1286.55 | 126.2 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 720.78 | 762.79 | 1290.79 | 125.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 707.85 | 717.66 | 1264.29 | 126.0 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,574 | 1,577 | 590.07 | 595.89 | 1165.24 | 125.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 697.06 | 739.16 | 1254.48 | 126.0 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 154 | 196 | 1730.88 | 1899.4 | 1572.17 | 192.7 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 228 | 341 | 2419.32 | 2435.73 | 1992.59 | 192.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 228 | 347 | 2260.09 | 2301.1 | 1857.07 | 193.2 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 927.21 | 931.84 | 1270.79 | 190.3 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1194.55 | 1231.24 | 1462.88 | 188.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1517.8 | 1549.47 | 1715.73 | 190.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1445.04 | 1480.09 | 1666.54 | 193.0 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 199.66 | 242.27 | 10.59 | 7.8 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 830.5 | 849.54 | 1270.22 | 191.8 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 159 | 191 | 1540.84 | 1660.39 | 1691.24 | 190.4 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 158 | 192 | 1544.76 | 1551.45 | 1625.76 | 189.8 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 828.25 | 858.69 | 1308.12 | 190.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1482.18 | 1533.71 | 1664.18 | 190.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1458.75 | 1492.23 | 1610.12 | 190.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1072.95 | 1174.75 | 1338.37 | 190.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1501.55 | 1522.43 | 1604.0 | 190.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1447.49 | 1466.03 | 1639.12 | 191.4 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 8.85 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 8.86 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 7.54 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 9.47 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 169.15 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 204.37 | — | — | — | Reported | Timing only | Reference |

## Windows · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 14.3 | 18.12 | 15.62 | 1.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 2,026 | 2,032 | 14.0 | 18.74 | 16.67 | 3.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 2,026 | 2,033 | 10.68 | 11.5 | 26.04 | 28.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 13.04 | 14.52 | 10.42 | 1.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,107 | 1,124 | 13.61 | 15.51 | 14.58 | 3.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,107 | 1,125 | 10.66 | 12.56 | 14.58 | 28.8 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 13.37 | 15.07 | 15.62 | 1.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 512 | 518 | 14.65 | 16.58 | 21.88 | 3.0 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 512 | 519 | 9.92 | 14.61 | 9.38 | 28.6 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 13.68 | 15.13 | 14.58 | 1.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 592 | 598 | 14.86 | 15.64 | 27.08 | 3.0 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 592 | 599 | 10.7 | 11.37 | 30.21 | 28.6 | 17/17 runs | Matching line counts | Matched |

## Windows · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 38.08 | 40.42 | 202.08 | 4.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 41,732 | 41,738 | 38.15 | 190.17 | 219.79 | 4.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 41,732 | 41,739 | 34.98 | 38.94 | 226.04 | 29.3 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 37.13 | 39.75 | 186.46 | 3.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 23,333 | 23,350 | 38.04 | 41.85 | 230.21 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 23,333 | 23,351 | 34.07 | 39.03 | 256.25 | 29.4 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 36.1 | 39.34 | 206.25 | 3.7 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 10,865 | 10,871 | 37.86 | 43.42 | 228.12 | 4.1 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 10,865 | 10,872 | 33.38 | 35.83 | 216.67 | 29.0 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 36.74 | 39.14 | 235.42 | 3.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 12,465 | 12,471 | 37.98 | 41.12 | 208.33 | 4.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 12,465 | 12,472 | 33.87 | 40.03 | 265.62 | 29.2 | 17/17 runs | Matching line counts | Matched |

## Windows · Log summary · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Generic test log (5,000 tests, 3 failures) | bykit run -- | 8 | 153 | 161 | 38.86 | 45.91 | — | — | 9/9 runs | Failure summary | Reference |
| Generic test log (5,000 tests, 3 failures) | raw output | 4 | 108,040 | 108,044 | 25.08 | 29.1 | — | — | 9/9 runs | Full runner output | Reference |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 19 | 31 | 14.84 | 15.07 | 0.0 | 1.2 | 1/1 files | File edits | Reference |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 38.54 | 39.0 | 33.48 | 47.8 | 0/1 files | File edits | Reference |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 402 | 414 | 8.62 | 10.44 | 4.46 | 1.7 | 9/9 runs | Method body | Matched |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 24.29 | 29.0 | 15.62 | 4.6 | 9/9 runs | Method body | Matched |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 10 | 24 | 60.59 | 62.3 | 91.52 | 3.2 | 200/200 files | File edits | Matched |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 189.53 | 197.67 | 176.34 | 4.9 | 200/200 files | File edits | Matched |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 839.92 | 841.74 | 1862.5 | 119.3 | 4/4 files | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 245 | 389 | 2138.43 | 2158.51 | 3496.88 | 127.8 | 4/4 files | Screenshots | Reference |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 544.47 | 564.38 | 1387.5 | 85.9 | 100% | Page probe | Reference |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 459 | 546 | 2880.29 | 2938.46 | 3840.62 | 129.9 | 100% | Page probe | Reference |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 607.5 | 628.93 | 1543.75 | 60.5 | 100% | Network trace | Reference |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 292 | 378 | 2128.87 | 2156.73 | 3971.88 | 135.3 | 100% | Network trace | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 543.71 | 627.37 | 1778.12 | 102.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 286 | 373 | 2211.43 | 2243.55 | 3993.75 | 138.4 | 100% | Accessibility tree | Reference |

## Linux · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 4.18 | 4.28 | 3.9 | 9.3 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 5.53 | 6.57 | 6.1 | 5.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 2.61 | 2.78 | 4.11 | 4.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 4.3 | 4.43 | 4.05 | 9.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 5.71 | 6.0 | 6.35 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 2.87 | 3.29 | 4.3 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 4.07 | 4.18 | 3.86 | 9.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 5.59 | 7.3 | 6.46 | 5.2 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 2.57 | 2.67 | 4.01 | 4.9 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 4.03 | 4.35 | 3.79 | 9.3 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 5.57 | 6.52 | 6.41 | 5.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 2.54 | 2.74 | 4.08 | 4.9 | 17/17 runs | Matching line counts | Matched |

## Linux · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 13.9 | 15.25 | 36.0 | 9.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 18.25 | 19.11 | 49.55 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 10.69 | 11.67 | 34.44 | 5.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 14.98 | 15.49 | 37.62 | 9.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 18.44 | 19.44 | 49.86 | 5.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 11.35 | 11.62 | 36.26 | 6.0 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 13.71 | 14.69 | 35.54 | 9.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 19.62 | 21.74 | 54.1 | 5.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 10.39 | 10.68 | 33.45 | 5.4 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 14.28 | 14.53 | 35.28 | 9.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 19.28 | 20.31 | 54.41 | 5.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 10.84 | 11.0 | 35.19 | 5.5 | 17/17 runs | Matching line counts | Matched |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 8.78 | 8.99 | 14.38 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 8.81 | 9.01 | 13.94 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 6.99 | 7.02 | 12.07 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 15.29 | 49.01 | 18.4 | 9.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | tokf run git diff --name-only | 8 | 450 | 458 | 15.7 | 18.27 | 19.48 | 14.0 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 13.61 | 13.93 | 26.21 | 8.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 10.34 | 10.45 | 15.61 | 6.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 18.99 | 20.38 | 22.21 | 14.1 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | tokf run git diff --numstat | 8 | 819 | 827 | 17.35 | 18.56 | 21.41 | 13.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 4.81 | 4.94 | 5.44 | 8.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 4.45 | 4.51 | 5.1 | 8.3 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 2.56 | 2.64 | 2.58 | 5.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 12.57 | 13.79 | 11.5 | 10.2 | 0/9 runs | Unified patch | Reference |
| Unified patch (one changed file) | tokf run git diff -- src/features/badge0/Table107.tsx | 15 | 54 | 69 | 11.86 | 13.53 | 9.99 | 14.1 | 0/9 runs | Unified patch | Reference |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 125 | 136 | 338.78 | 345.16 | 341.87 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 409 | 417 | 332.56 | 337.49 | 332.81 | 31.6 | 100% | Full runner output | Reference |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 215 | 225 | 354.3 | 362.39 | 344.03 | 31.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 190 | 199 | 346.53 | 357.8 | 342.99 | 31.6 | 100% | Filtered diagnostics | Reference |

## macOS · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 8.21 | 9.08 | 6.62 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 14.68 | 18.22 | 7.03 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 5.79 | 6.47 | 6.4 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 8.13 | 8.84 | 6.74 | 5.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 15.55 | 17.5 | 7.0 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 5.6 | 6.21 | 6.37 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 8.29 | 9.0 | 6.7 | 5.6 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 16.35 | 18.58 | 7.82 | 4.7 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 5.68 | 6.27 | 6.28 | 4.1 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 7.85 | 8.31 | 6.27 | 5.6 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 16.15 | 27.35 | 7.24 | 4.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 5.42 | 5.92 | 6.0 | 4.1 | 17/17 runs | Matching line counts | Matched |

## macOS · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 43.12 | 47.07 | 59.76 | 6.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 44.14 | 50.99 | 66.19 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 23.33 | 24.48 | 59.23 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 39.72 | 56.67 | 74.19 | 6.8 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 44.99 | 51.82 | 73.63 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 28.18 | 38.94 | 68.11 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 41.87 | 57.3 | 59.45 | 6.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 49.89 | 56.22 | 83.07 | 4.9 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 23.38 | 24.22 | 59.04 | 4.4 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 43.97 | 58.38 | 59.18 | 6.5 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 49.51 | 54.28 | 83.06 | 4.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 23.62 | 24.75 | 59.54 | 4.6 | 17/17 runs | Matching line counts | Matched |
