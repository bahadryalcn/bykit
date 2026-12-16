# Bykit benchmark tables

Bykit 0.4.30 · Windows x64 locally, Linux x64 and macOS arm64 on GitHub Actions · 2026-12-16 · 859 rows

[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)

Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement.

## Windows · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 16.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 13.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 38.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 34.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 53.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 28.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | 218.0 | — | — | — | Reported | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 205.5 | 357.11 | 111.61 | 1.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 229.3 | 340.92 | 87.05 | 1.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 291.62 | 295.87 | 238.84 | 5.9 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 453.18 | 499.05 | 406.25 | 19.1 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 25.5 | 51.9 | 15.62 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 62.39 | 64.25 | 49.11 | 7.7 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 44.23 | 45.75 | 37.95 | 6.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 25.53 | 27.48 | 17.86 | 1.2 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 55.8 | 57.45 | 46.88 | 7.6 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 71.97 | 74.02 | 62.5 | 9.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 147.1 | 189.27 | 42.41 | 6.2 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 11 | 17 | 32.39 | 33.74 | 17.86 | 2.4 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | 49 | 42 | 91 | 1097.03 | 1183.41 | 718.75 | 124.2 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | 10 | 104 | 114 | 48.27 | 55.4 | 46.88 | 6.9 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | — | — | — | — | — | — | — | skipped: Linux/macOS only | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 19 | 27 | 181.01 | 182.48 | 53.57 | 2.4 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | 41 | 0 | 41 | 1183.67 | 1269.9 | 720.98 | 123.8 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | — | — | — | — | — | — | — | skipped: Linux/macOS only | Release port | Reference |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 41 | 50 | 37.27 | 48.27 | 4.46 | 1.3 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 143.91 | 163.37 | 107.14 | 14.1 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 80.9 | 86.78 | 51.34 | 53.1 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 781.53 | 799.79 | 20.09 | 1.3 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1197.37 | 1204.31 | 185.27 | 6.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 882.38 | 902.45 | 330.36 | 6.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 1321.16 | 1334.18 | 95.98 | 12.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 1226.36 | 1237.33 | 98.21 | 12.6 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 145 | 187 | 930.51 | 1005.92 | 2231.25 | 115.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 5 | 144 | 1799.41 | 1799.43 | 4165.62 | 127.1 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 626.23 | 706.8 | 1818.75 | 83.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 44 | 187 | 1262.67 | 1284.76 | 3034.38 | 107.1 | 100% | Page probe | Reference |

## Windows · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 27.6 | 34.61 | 26.79 | 1.8 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 26.82 | 27.94 | 26.79 | 1.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 2,026 | 2,032 | 22.52 | 23.04 | 33.48 | 3.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 47.46 | 51.7 | 104.91 | 4.9 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 47.19 | 58.99 | 40.18 | 6.1 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 50.11 | 59.26 | 49.11 | 6.1 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 18.82 | 19.64 | 13.39 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 19.1 | 20.55 | 15.62 | 1.8 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 25.8 | 27.04 | 20.09 | 5.9 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 25.66 | 28.2 | 26.79 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 17.67 | 21.58 | 13.39 | 1.3 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 18.53 | 19.13 | 11.16 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 18.09 | 18.34 | 20.09 | 1.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 18.66 | 20.56 | 20.09 | 1.7 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 23.94 | 25.67 | 20.09 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 399 | 459 | 42.16 | 42.9 | 33.48 | 6.3 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 17.06 | 18.86 | 8.93 | 1.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 17.32 | 18.75 | 8.93 | 1.7 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 45.61 | 46.61 | 40.18 | 6.3 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 60.96 | 62.28 | 58.04 | 19.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 17.01 | 17.29 | 8.93 | 1.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 15 | 75 | 44.03 | 44.92 | 37.95 | 7.2 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 56.65 | 57.72 | 55.8 | 19.6 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 35.69 | 38.12 | 33.48 | 1.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 47.78 | 48.25 | 37.95 | 7.4 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 55.43 | 55.81 | 55.8 | 18.3 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 16.12 | 17.04 | 8.93 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 100 | 124 | 19.88 | 20.27 | 11.16 | 1.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 125 | 180 | 43.69 | 53.13 | 33.48 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 17.31 | 17.46 | 6.7 | 1.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 40.39 | 40.73 | 22.32 | 1.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 42.39 | 43.42 | 37.95 | 6.2 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 86.36 | 151.29 | 111.61 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 84.75 | 131.61 | 98.21 | 3.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 77.96 | 79.95 | 62.5 | 7.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 257.28 | 1031.87 | 140.62 | 7.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 339.98 | 419.37 | 258.93 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 763 | 783 | 110.19 | 134.86 | 229.91 | 6.2 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 167.09 | 181.46 | 227.68 | 6.2 | all files identical | File edits | Matched |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 53.93 | 60.35 | 37.95 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 52.15 | 54.03 | 40.18 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 55.33 | 56.98 | 42.41 | 2.1 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 64.94 | 66.32 | 80.36 | 2.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 55.66 | 172.75 | 37.95 | 2.2 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 55.28 | 226.26 | 84.82 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 48.05 | 71.54 | 51.34 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 46.47 | 199.24 | 73.66 | 3.2 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 59.97 | 68.44 | 69.2 | 5.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 37.46 | 41.36 | 31.25 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 793 | 805 | 90.85 | 103.58 | 140.62 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 96.6 | 248.54 | 160.71 | 6.2 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 142 | 150 | 58.48 | 60.9 | 46.88 | 5.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,034 | 6,038 | 35.21 | 189.65 | 26.79 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 793 | 805 | 90.04 | 246.41 | 169.64 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 108.04 | 110.13 | 113.84 | 6.2 | Partial: 86% | Log excerpt | Reference |

## Windows · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 119.85 | 169.66 | 361.61 | 4.4 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 51.72 | 55.96 | 337.05 | 4.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 41,732 | 41,738 | 53.4 | 156.85 | 341.52 | 4.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 104.24 | 226.47 | 665.18 | 36.1 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 616.07 | 660.8 | 508.93 | 6.2 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 535.18 | 664.48 | 513.39 | 6.2 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 17.74 | 17.94 | 11.16 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 18.13 | 19.22 | 15.62 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 21.22 | 21.67 | 15.62 | 5.9 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 21.25 | 21.96 | 15.62 | 6.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 15.26 | 16.51 | 4.46 | 1.3 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 16.65 | 16.83 | 4.46 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 16.64 | 16.95 | 8.93 | 2.4 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 17.31 | 17.57 | 8.93 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 21.56 | 26.24 | 15.62 | 6.0 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 425 | 485 | 37.55 | 39.54 | 37.95 | 7.7 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 14.43 | 16.27 | 4.46 | 1.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 60 | 65 | 15.78 | 16.67 | 6.7 | 1.7 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 60 | 85 | 43.0 | 49.08 | 37.95 | 6.3 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 52.01 | 54.73 | 37.95 | 19.1 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 21.84 | 120.15 | 15.62 | 3.0 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 175 | 235 | 48.87 | 56.74 | 37.95 | 7.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 58.08 | 61.97 | 53.57 | 20.8 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 48.75 | 52.54 | 35.71 | 4.3 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 60.75 | 69.07 | 46.88 | 8.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 73.42 | 228.5 | 62.5 | 26.7 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 16.73 | 171.19 | 11.16 | 1.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 116 | 140 | 23.23 | 23.3 | 22.32 | 1.5 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 141 | 196 | 45.98 | 49.86 | 40.18 | 6.2 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 35.77 | 39.45 | 26.79 | 3.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 14 | 46 | 63.29 | 66.81 | 46.88 | 3.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 10 | 81 | 58.1 | 59.01 | 53.57 | 8.4 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 765.07 | 795.24 | 1600.45 | 7.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 839.39 | 967.64 | 1631.7 | 8.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 574.6 | 749.86 | 537.95 | 7.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 3833.69 | 4143.4 | 1276.79 | 8.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 1662.12 | 1827.11 | 1627.23 | 6.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 15,866 | 15,886 | 243.97 | 341.99 | 580.36 | 6.2 | failed: nonzero exit | File edits | Reference |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | 25 | 0 | 25 | 1307.6 | 1354.71 | 1533.48 | 6.2 | all files identical | File edits | Matched |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 49.3 | 51.35 | 69.2 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 50.08 | 53.41 | 71.43 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 50.28 | 56.25 | 98.21 | 12.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 71.8 | 73.25 | 129.46 | 12.5 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 65.79 | 67.42 | 107.14 | 12.5 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 41.12 | 49.2 | 44.64 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 42.06 | 48.47 | 40.18 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 38.44 | 43.47 | 40.18 | 5.8 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 154 | 162 | 53.2 | 54.76 | 42.41 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 33.51 | 34.73 | 24.55 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 873 | 885 | 106.54 | 122.05 | 111.61 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 150.05 | 155.23 | 98.21 | 6.2 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 155 | 163 | 52.88 | 54.16 | 60.27 | 5.9 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,042 | 108,046 | 33.12 | 42.09 | 35.71 | 5.9 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 873 | 885 | 99.86 | 124.53 | 91.52 | 6.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 140.56 | 158.33 | 125.0 | 6.2 | Partial: 86% | Log excerpt | Reference |

## Windows · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 23.89 | 24.91 | 20.09 | 1.8 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 24.17 | 27.63 | 31.25 | 2.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 2,026 | 2,034 | 60.54 | 60.84 | 46.88 | 3.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 192.36 | 193.68 | 111.61 | 6.0 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 139.69 | 228.47 | 140.62 | 6.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 2,026 | 2,032 | 22.56 | 22.7 | 69.2 | 3.1 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 17.12 | 24.5 | 11.16 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 15.95 | 172.66 | 11.16 | 1.7 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 40.58 | 199.49 | 17.86 | 2.9 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 39.07 | 41.62 | 22.32 | 2.8 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 39.19 | 52.98 | 15.62 | 2.6 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 14.23 | 18.94 | 11.16 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 38.15 | 39.12 | 24.55 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 37.33 | 38.34 | 17.86 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 49.45 | 50.51 | 31.25 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 46.29 | 49.82 | 33.48 | 2.1 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 48.03 | 49.7 | 40.18 | 2.2 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 87.49 | 93.82 | 62.5 | 2.6 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 56.7 | 59.61 | 69.2 | 2.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 49.27 | 50.04 | 42.41 | 2.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 95.54 | 101.64 | 71.43 | 2.6 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 53.57 | 249.42 | 75.89 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 57.14 | 220.05 | 69.2 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 55.58 | 61.57 | 37.95 | 3.2 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 170.52 | 336.33 | 145.09 | 3.2 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 144 | 152 | 59.11 | 61.46 | 51.34 | 5.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 105.58 | 119.22 | 64.73 | 5.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 115.98 | 264.19 | 69.2 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 121 | 128 | 152.65 | 236.15 | 113.84 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,036 | 6,040 | 43.08 | 47.95 | 35.71 | 5.9 | 100% | Full runner output | Reference |

## Windows · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 66.52 | 71.21 | 392.86 | 4.3 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 59.1 | 65.07 | 359.38 | 4.3 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 5,054 | 5,062 | 124.22 | 129.73 | 377.23 | 4.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 1137.38 | 1268.27 | 1078.12 | 8.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 1071.42 | 1153.81 | 1049.11 | 6.1 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 41,732 | 41,738 | 59.21 | 60.08 | 417.41 | 4.2 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 21.88 | 23.81 | 13.39 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 20.71 | 25.14 | 8.93 | 2.4 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 43.57 | 48.58 | 26.79 | 3.4 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 47.66 | 55.23 | 26.79 | 3.5 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 44.47 | 51.42 | 33.48 | 2.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 17.54 | 23.66 | 11.16 | 1.2 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 41.55 | 49.54 | 37.95 | 2.5 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 45.68 | 47.28 | 22.32 | 2.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 68.78 | 272.29 | 100.45 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 71.16 | 72.05 | 129.46 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 68.97 | 72.71 | 71.43 | 12.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 113.89 | 131.6 | 149.55 | 12.5 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 94.5 | 241.91 | 218.75 | 12.5 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 86.63 | 93.36 | 111.61 | 12.5 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 136.11 | 149.74 | 140.62 | 12.5 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 50.51 | 55.76 | 49.11 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 49.7 | 51.92 | 40.18 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 48.11 | 52.36 | 49.11 | 5.8 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 152.11 | 320.78 | 196.43 | 5.8 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 153 | 161 | 63.15 | 71.91 | 60.27 | 5.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 104.58 | 106.29 | 64.73 | 5.9 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 117.84 | 291.47 | 116.07 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 131 | 138 | 440.36 | 556.3 | 477.68 | 5.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,040 | 108,044 | 41.18 | 43.24 | 37.95 | 5.9 | 100% | Full runner output | Reference |

## Windows · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 134 | 142 | 983.05 | 1011.48 | 937.5 | 45.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 189 | 192 | 1148.53 | 1149.43 | 1128.12 | 45.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 448 | 452 | 965.22 | 965.71 | 978.12 | 46.1 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 136 | 142 | 299.46 | 313.14 | 206.25 | 3.2 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 216 | 220 | 181.64 | 182.69 | 190.62 | 4.3 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 2,998 | 3,000 | 113.33 | 116.61 | 125.0 | 3.2 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 781.73 | 816.62 | 1456.25 | 229.2 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 749.91 | 956.55 | 1593.75 | 228.7 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 80 | 85 | 698.6 | 712.57 | 1456.25 | 229.1 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 82 | 88 | 298.17 | 304.23 | 387.5 | 87.2 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 352.36 | 355.23 | 390.62 | 87.8 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 163 | 165 | 289.24 | 293.27 | 343.75 | 87.0 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 155 | 162 | 1028.41 | 1056.7 | 5934.38 | 140.5 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 51 | 56 | 1072.01 | 1089.65 | 5843.75 | 140.0 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 720 | 723 | 1050.46 | 1052.19 | 5965.62 | 140.7 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 175 | 181 | 1699.21 | 1756.9 | 15809.38 | 119.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 546 | 550 | 1739.55 | 1739.97 | 15553.12 | 118.6 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 104 | 109 | 1758.18 | 1806.57 | 15884.38 | 118.6 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,701 | 1,704 | 1446.72 | 1664.67 | 15784.38 | 118.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 558 | 560 | 1759.71 | 1891.88 | 15937.5 | 118.5 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 142 | 184 | 981.16 | 1037.26 | 2284.38 | 115.1 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 180 | 293 | 1318.71 | 1403.53 | 3406.25 | 129.0 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 180 | 299 | 1146.6 | 1277.38 | 3131.25 | 129.0 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 667.11 | 684.29 | 1775.0 | 83.4 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 925.61 | 1007.39 | 2421.88 | 100.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1112.25 | 1496.7 | 3303.12 | 111.7 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1058.13 | 1098.43 | 3137.5 | 100.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 170.02 | 276.26 | 62.5 | 3.6 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 783.32 | 797.91 | 2025.0 | 101.9 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 157 | 189 | 1046.5 | 1132.6 | 3206.25 | 107.1 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 160 | 194 | 869.48 | 1034.97 | 2634.38 | 102.5 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 674.59 | 691.73 | 1840.62 | 60.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1116.83 | 1273.01 | 3456.25 | 111.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1028.64 | 1042.7 | 3021.88 | 99.2 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 751.19 | 908.24 | 2106.25 | 102.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1766.99 | 1801.62 | 3912.5 | 138.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 948.16 | 1068.18 | 2825.0 | 59.4 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 28.28 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 28.51 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 26.46 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 29.96 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 50.95 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 53.34 | — | — | — | Reported | Timing only | Reference |

## Linux · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 1.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 0.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 0.8 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 7.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 17.3 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 1.0 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 12.62 | 12.82 | 9.91 | 8.7 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 12.41 | 12.58 | 9.82 | 8.8 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 64.36 | 66.59 | 62.71 | 9.4 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 163.99 | 166.27 | 164.22 | 45.0 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 1.72 | 1.76 | 1.35 | 9.1 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 24.47 | 24.6 | 24.25 | 12.1 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 12.85 | 12.9 | 12.61 | 10.4 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 1.9 | 1.95 | 1.52 | 9.3 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 20.01 | 20.25 | 19.85 | 11.9 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 31.92 | 32.32 | 31.74 | 13.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 12.84 | 12.91 | 12.6 | 10.5 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 73 | 79 | 2.2 | 2.22 | 2.06 | 7.6 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 53 | 70 | 4.14 | 4.16 | 3.94 | 4.0 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 14.48 | 14.68 | 4.22 | 7.7 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 13.51 | 14.09 | 5.82 | 3.6 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 31 | 40 | 1.33 | 1.4 | 1.31 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 35 | 46 | 36.43 | 36.76 | 36.91 | — | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 24.62 | 25.68 | 27.23 | — | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 755.17 | 755.3 | 3.51 | 7.8 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1020.21 | 1021.08 | 19.23 | 12.6 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 745.39 | 748.69 | 44.16 | 12.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 848.49 | 848.85 | 46.62 | 23.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 749.23 | 749.47 | 47.43 | 23.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 135 | 177 | 454.12 | 528.76 | 634.0 | 230.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 1210.74 | 1211.17 | 1892.0 | 223.8 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 306.98 | 307.99 | 509.62 | 228.3 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 629.76 | 632.1 | 888.0 | 216.8 | 100% | Page probe | Reference |

## Linux · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 2.14 | 2.16 | 2.48 | 9.6 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 2.07 | 2.1 | 1.9 | 9.2 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 3.02 | 4.0 | 3.1 | 5.3 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 1.87 | 1.93 | 2.68 | 5.4 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 2.77 | 2.78 | 1.58 | 2.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 2.63 | 2.65 | 1.45 | 2.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 2.08 | 2.1 | 1.92 | 8.9 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 2.04 | 2.04 | 1.89 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 1.54 | 1.58 | 1.41 | 7.3 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 2.14 | 2.15 | 0.96 | 2.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 1.93 | 1.95 | 1.79 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 2.13 | 2.16 | 1.95 | 8.9 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 2.09 | 2.1 | 1.92 | 8.8 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 2.09 | 2.14 | 1.96 | 9.1 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 0.92 | 0.93 | 0.79 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 12.6 | 12.72 | 12.51 | 10.5 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.17 | 1.2 | 0.99 | 7.9 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.59 | 1.6 | 1.45 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 13.66 | 13.81 | 13.55 | 10.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 20.01 | 20.55 | 20.18 | 44.9 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 1.26 | 1.27 | 1.08 | 7.8 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 13.75 | 13.94 | 13.67 | 10.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 19.51 | 19.63 | 19.85 | 46.9 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 2.62 | 2.64 | 2.91 | 8.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 15.09 | 15.21 | 14.84 | 10.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 17.86 | 18.69 | 18.04 | 42.9 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 1.26 | 1.28 | 1.11 | 8.9 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 1.08 | 1.09 | 0.93 | 4.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 11.41 | 11.56 | 11.31 | 11.8 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 1.26 | 1.29 | 1.13 | 8.9 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 2.16 | 2.25 | 1.91 | 4.5 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 11.49 | 11.58 | 11.37 | 11.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 6.81 | 6.84 | 5.81 | 9.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 6.75 | 6.87 | 5.72 | 9.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 20.06 | 20.65 | 20.03 | 11.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 31.03 | 31.82 | 25.84 | 12.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 4.72 | 4.8 | 5.33 | 3.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 7.79 | 7.9 | 7.88 | 5.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 2.48 | 2.5 | 2.32 | 7.7 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 2.55 | 2.55 | 2.36 | 7.7 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 1.46 | 1.47 | 1.25 | 5.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 2.94 | 2.94 | 3.93 | 8.7 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 1.63 | 1.65 | 1.45 | 5.3 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 2.35 | 2.39 | 2.31 | 8.1 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 2.34 | 2.39 | 2.31 | 8.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.14 | 1.17 | 0.96 | 5.2 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 133 | 141 | 11.54 | 11.56 | 10.76 | 9.5 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 8.05 | 8.25 | 7.92 | 9.1 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 9.3 | 9.39 | 10.73 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 9.13 | 9.23 | 9.79 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 132 | 140 | 11.58 | 11.61 | 10.64 | 9.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 8.17 | 8.25 | 8.02 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 9.3 | 9.34 | 10.73 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 9.12 | 9.28 | 9.83 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 14.07 | 14.49 | 24.31 | 11.0 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 9.76 | 9.86 | 19.29 | 9.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 11.46 | 11.91 | 27.09 | 5.8 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 25.68 | 26.13 | 40.79 | 36.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 36.94 | 37.53 | 35.53 | 2.8 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 34.16 | 34.77 | 33.76 | 2.8 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 3.13 | 3.21 | 3.0 | 9.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 3.1 | 3.14 | 2.97 | 9.1 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 1.61 | 1.67 | 1.44 | 7.3 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 3.05 | 3.07 | 1.87 | 2.7 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 2.04 | 2.05 | 1.91 | 4.9 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 3.1 | 3.15 | 2.94 | 9.2 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 3.07 | 3.07 | 2.91 | 9.1 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 3.08 | 3.09 | 2.93 | 9.1 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 1.16 | 1.17 | 1.04 | 2.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 13.02 | 13.17 | 13.0 | 11.1 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 1.23 | 1.26 | 1.06 | 8.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 1.61 | 1.64 | 1.47 | 3.4 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 13.83 | 13.92 | 13.62 | 10.7 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 20.54 | 21.68 | 21.3 | 44.9 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 3.38 | 3.4 | 3.18 | 9.0 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 15.69 | 15.8 | 15.45 | 11.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 22.37 | 22.62 | 22.92 | 48.3 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 7.47 | 7.55 | 8.26 | 10.9 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 26.31 | 26.57 | 26.13 | 12.1 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 30.75 | 31.12 | 31.6 | 47.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 1.25 | 1.31 | 1.12 | 9.2 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 1.1 | 1.11 | 0.96 | 4.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 11.32 | 11.37 | 11.2 | 11.8 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 4.58 | 4.66 | 4.46 | 10.3 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 11.01 | 11.08 | 10.72 | 6.2 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 14.75 | 15.06 | 14.73 | 13.8 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 59.48 | 60.51 | 70.9 | 11.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 59.74 | 61.5 | 71.14 | 11.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 80.11 | 81.7 | 80.3 | 11.6 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 222.24 | 234.35 | 123.2 | 12.8 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 20 | 0 | 20 | 37.85 | 41.21 | 39.56 | 3.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 20 | 0 | 20 | 40.45 | 41.52 | 59.26 | 5.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 7.86 | 8.03 | 10.01 | 7.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 7.83 | 7.99 | 9.91 | 7.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 6.83 | 6.94 | 8.93 | 5.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 9.73 | 10.07 | 15.33 | 8.6 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 8.17 | 8.32 | 10.16 | 6.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 2.97 | 2.97 | 3.45 | 8.3 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.0 | 3.02 | 3.51 | 8.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.74 | 1.77 | 1.79 | 5.8 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 145 | 153 | 15.93 | 15.98 | 15.2 | 9.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 10.33 | 10.35 | 10.15 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 11.57 | 11.58 | 13.3 | 9.2 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 11.28 | 11.44 | 12.47 | 9.1 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 147 | 155 | 15.85 | 16.14 | 15.39 | 9.7 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 10.37 | 10.47 | 10.2 | 9.2 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 11.47 | 11.5 | 13.12 | 9.1 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 11.39 | 11.47 | 12.6 | 9.1 | Partial: 86% | Log excerpt | Reference |

## Linux · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 2.23 | 2.3 | 2.56 | 9.5 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 2.07 | 2.16 | 1.91 | 9.1 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 6.96 | 7.79 | 6.69 | 10.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 12.66 | 13.08 | 9.41 | 11.4 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 6.31 | 6.61 | 5.67 | 10.6 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 4.2 | 4.48 | 3.41 | 5.3 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 2.49 | 2.93 | 2.13 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 2.14 | 2.33 | 1.97 | 9.0 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 4.13 | 4.23 | 3.33 | 10.5 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 3.44 | 4.48 | 2.93 | 10.7 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 3.19 | 4.06 | 2.24 | 9.1 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.21 | 1.67 | 1.03 | 7.8 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 2.72 | 3.48 | 2.36 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 2.97 | 3.71 | 2.28 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 3.75 | 4.7 | 3.36 | 7.5 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 3.49 | 3.71 | 3.33 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 2.29 | 2.31 | 2.09 | 5.3 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 5.52 | 5.68 | 4.89 | 9.2 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 4.78 | 4.93 | 5.5 | 8.7 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 2.53 | 2.82 | 2.35 | 5.2 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 5.66 | 6.31 | 5.28 | 9.3 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 2.36 | 2.4 | 2.29 | 8.5 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 2.38 | 2.76 | 2.37 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.2 | 1.32 | 0.99 | 5.3 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 5.37 | 5.74 | 4.68 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 133 | 141 | 11.62 | 11.68 | 10.83 | 9.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 13.8 | 14.43 | 13.12 | 14.6 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 13.5 | 14.04 | 14.3 | 11.4 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 24.44 | 25.98 | 24.39 | 14.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 8.19 | 8.26 | 8.02 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 13.52 | 13.68 | 23.38 | 11.2 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 9.28 | 9.55 | 18.48 | 9.8 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 21.72 | 22.48 | 35.0 | 15.5 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 55.91 | 56.59 | 53.94 | 21.4 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 30.91 | 33.56 | 31.16 | 15.6 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 11.46 | 12.15 | 26.01 | 5.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 3.68 | 3.89 | 3.41 | 9.2 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 3.19 | 3.31 | 3.04 | 9.3 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 4.25 | 4.93 | 3.86 | 10.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 5.15 | 6.7 | 4.46 | 11.7 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 2.96 | 4.08 | 2.29 | 9.4 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 1.3 | 1.33 | 1.08 | 8.0 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 2.79 | 3.99 | 2.43 | 9.6 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 3.64 | 3.93 | 2.68 | 9.5 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 5.03 | 5.8 | 6.47 | 7.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 4.22 | 4.8 | 6.62 | 7.7 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 3.25 | 3.39 | 5.44 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 7.11 | 7.52 | 8.01 | 9.2 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 7.47 | 7.62 | 12.64 | 8.6 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 4.82 | 5.52 | 6.91 | 6.0 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 8.21 | 8.86 | 9.83 | 9.3 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.72 | 4.1 | 3.67 | 8.5 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.05 | 3.19 | 3.55 | 8.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.76 | 1.78 | 1.8 | 5.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 6.63 | 7.05 | 6.25 | 10.1 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 142 | 150 | 16.29 | 17.53 | 15.99 | 9.9 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 20.71 | 22.11 | 21.35 | 16.2 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 26.46 | 28.61 | 31.79 | 16.6 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 215.86 | 217.58 | 215.79 | 16.0 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 10.84 | 11.39 | 10.69 | 9.1 | 100% | Full runner output | Reference |

## Linux · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 123 | 131 | 272.73 | 273.86 | 273.53 | 31.9 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 190 | 193 | 274.22 | 276.59 | 275.45 | 31.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 406 | 410 | 271.34 | 272.09 | 270.7 | 31.9 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 127 | 133 | 18.84 | 18.87 | 25.34 | 17.4 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 213 | 217 | 24.84 | 25.69 | 30.55 | 17.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,006 | 3,008 | 15.94 | 16.33 | 22.35 | 17.4 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 639.12 | 643.05 | 1420.31 | 249.5 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 635.84 | 636.84 | 1407.61 | 249.9 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 637.51 | 651.78 | 1413.97 | 248.9 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 151.57 | 154.27 | 200.38 | 90.2 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 108 | 113 | 157.35 | 160.41 | 207.95 | 85.4 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 124 | 126 | 150.25 | 155.34 | 199.78 | 85.8 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 724 | 731 | 1338.02 | 1342.55 | 3806.67 | 125.4 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 41 | 46 | 1323.6 | 1327.07 | 3773.38 | 123.7 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,407 | 1,410 | 1325.78 | 1325.78 | 3794.93 | 126.6 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 164 | 170 | 793.52 | 795.31 | 1861.14 | 138.9 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 740 | 744 | 714.56 | 714.9 | 1856.92 | 135.2 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 106 | 111 | 785.85 | 787.02 | 1846.48 | 135.8 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,503 | 1,506 | 720.18 | 731.24 | 1752.57 | 135.7 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 777.32 | 797.3 | 1837.33 | 134.6 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 132 | 174 | 530.93 | 548.7 | 642.0 | 231.0 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 140 | 253 | 675.43 | 682.32 | 986.73 | 231.5 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 140 | 259 | 629.58 | 644.2 | 961.13 | 231.6 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 308.28 | 310.05 | 518.0 | 227.3 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 329.77 | 334.76 | 568.98 | 225.8 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 475.93 | 540.75 | 843.56 | 229.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 491.34 | 499.9 | 825.74 | 230.3 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 103.43 | 103.47 | 1.63 | 7.2 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 303.35 | 304.29 | 536.0 | 228.2 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 155 | 187 | 508.38 | 514.32 | 822.62 | 228.7 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 156 | 190 | 476.56 | 481.82 | 805.76 | 227.9 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 323.29 | 333.06 | 570.0 | 226.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 531.57 | 552.05 | 895.21 | 228.7 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 536.3 | 552.28 | 879.47 | 229.4 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 331.75 | 337.3 | 582.14 | 228.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 548.8 | 552.4 | 879.1 | 230.0 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 547.09 | 551.33 | 888.01 | 230.2 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 2.34 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 6.08 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 1.57 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 6.82 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 32.67 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 48.17 | — | — | — | Reported | Timing only | Reference |

## macOS · Usual tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Floor: process startup alone | bykit --version | — | — | — | 10.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | rg --version | — | — | — | 8.5 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | git --version | — | — | — | 11.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | python -c pass | — | — | — | 33.1 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | node -e 0 | — | — | — | 63.7 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | bash -c : | — | — | — | 7.9 | — | — | — | Reported | Timing only | Reference |
| Floor: process startup alone | powershell -NoProfile -c 0 | — | — | — | — | — | — | — | Windows only | Timing only | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (raw patch) | 575 | 714 | 1,289 | 99.77 | 123.57 | 49.19 | 4.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | bykit edit (JSON plan) | 848 | 714 | 1,562 | 99.62 | 123.09 | 54.89 | 4.3 | 8/8 | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | python heredoc | 1,007 | 1 | 1,008 | 251.7 | 305.92 | 201.61 | 13.0 | Partial: 7/8 (1 EOL damage) | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | node script | 1,330 | 238 | 1,568 | 490.96 | 568.9 | 449.72 | 42.2 | failed: nonzero exit | File edits | Reference |
| Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result) | native Edit tool (sim) | 839 | 132 | 971 | — | — | — | — | Partial: 7/8 | Simulation | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | bykit json --set | 12 | 19 | 31 | 13.38 | 15.62 | 8.1 | 4.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a YAML file (server.port; another port follows) | python PyYAML script | 57 | 0 | 57 | 60.2 | 70.46 | 56.24 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 14/26 other lines changed | File edits | Reference |
| Change one nested value in a YAML file (server.port; another port follows) | python regex script | 89 | 0 | 89 | 38.11 | 42.26 | 35.5 | 14.0 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | bykit json --set | 13 | 20 | 33 | 16.43 | 17.51 | 8.45 | 4.8 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python tomllib + tomli_w script | 51 | 0 | 51 | 62.85 | 65.45 | 52.86 | 15.5 | Partial: values ok; damage: 7/7 comments lost, 13/22 other lines changed | File edits | Reference |
| Change one nested value in a TOML file (server.port; another port follows) | python tomlkit script | 69 | 0 | 69 | 75.93 | 83.76 | 71.75 | 17.9 | 100% (no damage) | File edits | Matched |
| Change one nested value in a TOML file (server.port; another port follows) | python regex script | 91 | 0 | 91 | 50.6 | 58.64 | 40.66 | 14.0 | 100% (no damage) | File edits | Matched |
| Who is listening on a busy port? | bykit port | 6 | 69 | 75 | 7.19 | 7.25 | 5.12 | 3.5 | PID found | Listener lookup | Reference |
| Who is listening on a busy port? | PowerShell Get-NetTCPConnection | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | netstat -ano &#124; findstr | — | — | — | — | — | — | — | skipped: Windows only | Listener lookup | Reference |
| Who is listening on a busy port? | lsof -i | 17 | 63 | 80 | 19.78 | 20.66 | 17.09 | 1.8 | PID found | Listener lookup | Reference |
| Free a port: kill the listener until the port accepts no connection | bykit port --kill | 8 | 18 | 26 | 60.02 | 108.83 | 9.92 | 3.6 | freed 8/8 | Release port | Matched |
| Free a port: kill the listener until the port accepts no connection | PowerShell Stop-Process | — | — | — | — | — | — | — | skipped: Windows only | Release port | Reference |
| Free a port: kill the listener until the port accepts no connection | lsof -t &#124; xargs kill | 18 | 0 | 18 | 27.24 | 38.97 | 28.43 | 1.9 | freed 8/8 | Release port | Matched |
| Serve a fixture directory: start → first HTTP 200 | bykit serve | 9 | 52 | 61 | 15.43 | 18.27 | 9.14 | 3.7 | 200 OK | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | python -m http.server | 11 | 0 | 11 | 20012.37 | 20020.08 | 75.81 | 22.5 | FAILED in 8 of 8 runs | HTTP startup | Reference |
| Serve a fixture directory: start → first HTTP 200 | node inline server | 227 | 13 | 240 | 107.47 | 119.12 | 87.01 | 45.6 | 200 OK | HTTP startup | Reference |
| Wait until a server answers | bykit wait URL | 16 | 24 | 40 | 956.45 | 1027.31 | 8.0 | 3.7 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.5 s) | 31 | 0 | 31 | 1245.25 | 1270.43 | 57.67 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | curl loop (0.1 s) | 31 | 0 | 31 | 924.62 | 1063.84 | 94.34 | 7.9 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.2 s) | 56 | 0 | 56 | 991.3 | 1042.61 | 86.43 | 25.2 | 200 OK | Readiness polling | Reference |
| Wait until a server answers | python polling script (0.1 s) | 56 | 0 | 56 | 986.74 | 993.59 | 96.76 | 25.2 | 200 OK | Readiness polling | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL | 42 | 156 | 198 | 1998.12 | 2085.45 | 1927.02 | 192.4 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | Python Playwright script | 139 | 4 | 143 | 3156.82 | 3472.95 | 3411.21 | 184.5 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page --click --text --console | 25 | 65 | 90 | 1173.13 | 1254.24 | 1542.56 | 189.9 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | Python Playwright script | 143 | 43 | 186 | 1829.7 | 1929.04 | 2059.28 | 181.0 | 100% | Page probe | Reference |

## macOS · Usual tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 14.31 | 20.56 | 13.95 | 5.8 | 9/9 runs | First page | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 16.62 | 19.48 | 12.53 | 5.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | rg -n | 6 | 1,858 | 1,864 | 20.57 | 26.27 | 12.46 | 4.7 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | git grep -n | 6 | 1,778 | 1,784 | 23.31 | 29.46 | 18.12 | 8.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git) | 11 | 11,858 | 11,869 | 20.19 | 20.98 | 14.5 | 1.6 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (80 hits in 40 files) | grep -rn (excl. .git, node_modules) | 16 | 1,858 | 1,874 | 21.57 | 28.68 | 17.08 | 1.6 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (declarations: 37) | bykit read --outline | 9 | 701 | 710 | 10.0 | 11.7 | 7.04 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | bykit read --outline --all | 11 | 710 | 721 | 10.69 | 11.73 | 6.61 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | cat | 5 | 12,154 | 12,159 | 6.38 | 8.2 | 3.61 | 1.4 | 100% | Source file | Reference |
| Understand a 976-line file (declarations: 37) | grep -nE declarations | 23 | 672 | 695 | 9.17 | 17.87 | 5.6 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 976-line file (declarations: 37) | rg -n declarations | 22 | 672 | 694 | 9.8 | 12.75 | 6.56 | 4.7 | 100% | Declaration outline | Reference |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol | 12 | 402 | 414 | 13.42 | 14.61 | 8.57 | 5.3 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 398 | 415 | 10.7 | 13.42 | 7.85 | 5.3 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | bykit read -cs | 12 | 402 | 414 | 11.42 | 13.37 | 7.49 | 5.4 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | sed -n method | 19 | 398 | 417 | 9.39 | 13.86 | 5.24 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method15, 30 lines) of that file | python script | 60 | 398 | 458 | 43.8 | 46.83 | 35.36 | 14.0 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 9.67 | 10.31 | 5.46 | 3.9 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 10.28 | 12.4 | 7.06 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 39.57 | 41.51 | 36.57 | 14.2 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 60.09 | 61.01 | 56.71 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (200 keys, 3 missing) | bykit json --missing-in | 12 | 14 | 26 | 6.85 | 10.14 | 5.39 | 4.0 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | python script | 60 | 14 | 74 | 42.34 | 50.99 | 35.12 | 14.5 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (200 keys, 3 missing) | node -e | 40 | 14 | 54 | 76.61 | 78.04 | 63.31 | 43.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (200 keys each) | bykit json --set-each | 121 | 8 | 129 | 17.11 | 18.36 | 11.97 | 5.0 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | python script | 158 | 0 | 158 | 42.52 | 44.5 | 37.16 | 14.6 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (200 keys each) | node -e | 149 | 0 | 149 | 57.9 | 68.96 | 52.9 | 41.0 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (400 rows) | bykit sql | 23 | 90 | 113 | 10.22 | 12.41 | 6.41 | 4.6 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | sqlite3 -readonly | 24 | 99 | 123 | 19.51 | 21.14 | 14.43 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (400 rows) | python script | 55 | 124 | 179 | 41.95 | 47.01 | 36.39 | 14.8 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 17 | 22 | 11.72 | 11.95 | 6.32 | 4.7 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 12 | 44 | 40.3 | 46.83 | 29.31 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 8 | 79 | 41.36 | 42.39 | 33.11 | 14.7 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply | 10 | 10 | 20 | 37.16 | 39.97 | 30.52 | 6.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | bykit replace --apply --quiet | 12 | 10 | 22 | 38.22 | 41.5 | 33.24 | 6.1 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script | 66 | 0 | 66 | 47.89 | 65.0 | 49.13 | 15.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | python script (temp + fsync) | 93 | 0 | 93 | 62.23 | 91.53 | 67.6 | 16.2 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 34.25 | 44.82 | 35.12 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 41.43 | 45.3 | 37.01 | 4.7 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 200 files (40 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 16.07 | 16.54 | 15.15 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 15.79 | 16.84 | 13.9 | 7.9 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 11.2 | 11.67 | 9.04 | 7.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 20.27 | 30.57 | 29.36 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 13.21 | 14.17 | 10.21 | 8.1 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 19.93 | 22.85 | 16.29 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 19.48 | 21.11 | 16.32 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 13.46 | 13.97 | 10.46 | 8.0 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (300 output lines, 3 different failures) | bykit run -- | 8 | 156 | 164 | 43.44 | 48.19 | 36.03 | 12.6 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 35.02 | 37.42 | 28.21 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; tail -40 | 12 | 792 | 804 | 34.29 | 46.17 | 36.55 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 83 | 100 | 35.45 | 40.26 | 36.05 | 12.9 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | bykit run -- | 8 | 153 | 161 | 40.63 | 42.69 | 30.02 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | raw output | 4 | 6,033 | 6,037 | 24.49 | 29.48 | 22.55 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 792 | 804 | 33.75 | 38.82 | 33.06 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (300 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 80 | 97 | 29.28 | 40.74 | 34.29 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Usual tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 65.44 | 81.24 | 109.85 | 8.0 | 0/9 runs | First page | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 58.88 | 61.66 | 99.57 | 6.5 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | rg -n | 6 | 38,270 | 38,276 | 67.37 | 80.59 | 121.6 | 5.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | git grep -n | 6 | 36,670 | 36,676 | 81.45 | 89.22 | 134.6 | 39.0 | 9/9 runs | Search results | Matched |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git) | 11 | 238,270 | 238,281 | 821.21 | 876.52 | 797.69 | 1.7 | 0/9 runs | Includes dependencies | Reference |
| Search a repo: every useTranslation (1600 hits in 800 files) | grep -rn (excl. .git, node_modules) | 16 | 38,270 | 38,286 | 874.1 | 888.98 | 754.04 | 1.7 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline | 9 | 4,053 | 4,062 | 14.54 | 17.17 | 8.43 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | bykit read --outline --all | 11 | 4,062 | 4,073 | 13.12 | 19.35 | 8.51 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | cat | 5 | 72,294 | 72,299 | 9.33 | 9.86 | 3.49 | 1.4 | 100% | Source file | Reference |
| Understand a 5,498-line file (declarations: 205) | grep -nE declarations | 23 | 3,940 | 3,963 | 15.44 | 17.06 | 9.44 | 1.5 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (declarations: 205) | rg -n declarations | 22 | 3,940 | 3,962 | 11.52 | 19.9 | 7.17 | 4.8 | 100% | Declaration outline | Reference |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol | 12 | 430 | 442 | 9.07 | 13.26 | 7.64 | 5.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read --symbol --no-line-numbers | 17 | 424 | 441 | 9.46 | 13.16 | 8.34 | 5.9 | 8/8 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | bykit read -cs | 12 | 430 | 442 | 8.52 | 10.38 | 6.48 | 5.8 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | sed -n method | 19 | 424 | 443 | 7.81 | 8.69 | 5.86 | 1.5 | 9/9 runs | Method body | Matched |
| Read one method (Engine.method85, 30 lines) of that file | python script | 60 | 424 | 484 | 35.05 | 41.18 | 30.93 | 14.9 | 9/9 runs | Method body | Matched |
| Read scripts from package.json | bykit json | 6 | 59 | 65 | 6.88 | 8.14 | 4.58 | 3.9 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | jq | 5 | 59 | 64 | 7.34 | 8.07 | 5.54 | 2.6 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | python -c | 25 | 59 | 84 | 36.74 | 41.42 | 32.14 | 14.0 | 9/9 runs | Scripts object | Matched |
| Read scripts from package.json | node -e | 19 | 59 | 78 | 54.58 | 58.68 | 51.35 | 43.2 | 9/9 runs | Scripts object | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | bykit json --missing-in | 12 | 174 | 186 | 9.18 | 10.54 | 6.85 | 5.9 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | python script | 60 | 174 | 234 | 39.71 | 43.86 | 35.66 | 15.7 | 9/9 runs | Missing keys | Matched |
| Keys missing in de.json (3,000 keys, 31 missing) | node -e | 40 | 174 | 214 | 60.68 | 64.97 | 58.0 | 44.4 | 9/9 runs | Missing keys | Matched |
| Add one key to 8 locale files (3,000 keys each) | bykit json --set-each | 121 | 8 | 129 | 20.15 | 21.17 | 16.38 | 7.8 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | python script | 158 | 0 | 158 | 50.83 | 54.99 | 46.71 | 16.5 | 8/8 files | File edits | Matched |
| Add one key to 8 locale files (3,000 keys each) | node -e | 149 | 0 | 149 | 65.67 | 72.35 | 62.73 | 45.6 | 8/8 files | File edits | Matched |
| SQLite: latest 8 sessions (200,000 rows) | bykit sql | 23 | 106 | 129 | 7.29 | 9.7 | 5.15 | 4.7 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | sqlite3 -readonly | 24 | 115 | 139 | 17.59 | 20.45 | 14.05 | 8.4 | 9/9 runs | Session rows | Matched |
| SQLite: latest 8 sessions (200,000 rows) | python script | 55 | 140 | 195 | 34.09 | 43.75 | 32.23 | 14.7 | 9/9 runs | Session rows | Matched |
| SQLite: tables with row counts | bykit sql (no query) | 5 | 18 | 23 | 14.56 | 15.02 | 12.58 | 7.0 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | sqlite3 .tables + count (2 calls) | 32 | 13 | 45 | 56.68 | 70.84 | 48.64 | 8.4 | 9/9 runs | Table counts | Matched |
| SQLite: tables with row counts | python script | 71 | 9 | 80 | 46.81 | 54.08 | 43.35 | 16.5 | 9/9 runs | Table counts | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply | 10 | 11 | 21 | 235.02 | 269.55 | 299.01 | 8.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | bykit replace --apply --quiet | 12 | 11 | 23 | 261.89 | 321.83 | 331.9 | 8.5 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script | 66 | 0 | 66 | 203.11 | 235.33 | 205.93 | 15.3 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | python script (temp + fsync) | 93 | 0 | 93 | 379.16 | 420.95 | 317.92 | 16.4 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | grep -rl &#124; xargs sed -i | 21 | 0 | 21 | 258.43 | 274.63 | 258.78 | 1.9 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l &#124; xargs sed -i | 21 | 0 | 21 | 228.97 | 249.66 | 265.75 | 5.0 | all files identical | File edits | Matched |
| Rename useTranslation → useT across 4,000 files (800 change) | rg -l --path-separator // &#124; xargs sed -i | — | — | — | — | — | — | — | skipped: Windows only | File edits | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 28.97 | 29.08 | 32.02 | 8.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 29.44 | 29.55 | 32.69 | 8.6 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 25.11 | 25.53 | 29.06 | 8.6 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 36.14 | 36.35 | 54.02 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 29.16 | 29.27 | 32.27 | 8.8 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 13.84 | 13.95 | 12.53 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 13.7 | 13.79 | 12.27 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 9.58 | 9.64 | 7.78 | 8.6 | 9/9 runs | Unified patch | Matched |
| Run a failing test suite (5,000 output lines, 3 different failures) | bykit run -- | 8 | 165 | 173 | 39.31 | 40.86 | 30.23 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 24.18 | 28.67 | 22.32 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; tail -40 | 12 | 872 | 884 | 31.27 | 33.28 | 35.3 | 12.8 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 different failures) | &#124; grep -E 'FAIL&#124;Error' | 17 | 91 | 108 | 29.28 | 31.7 | 34.73 | 12.9 | Partial: 86% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | bykit run -- | 8 | 166 | 174 | 35.37 | 39.72 | 29.48 | 12.8 | 100% | Filtered diagnostics | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | raw output | 4 | 108,041 | 108,045 | 23.57 | 24.42 | 20.68 | 12.8 | 100% | Full runner output | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; tail -40 | 12 | 872 | 884 | 28.97 | 31.72 | 31.72 | 12.7 | Partial: 14% | Log excerpt | Reference |
| Run a failing test suite (5,000 output lines, 3 failures with the same message) | &#124; grep -E 'FAIL&#124;Error' | 17 | 92 | 109 | 27.82 | 28.18 | 30.8 | 12.8 | Partial: 86% | Log excerpt | Reference |

## macOS · Agent tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (80 hits in 40 files) | bykit find (page 1) | 6 | 1,389 | 1,395 | 10.49 | 12.52 | 12.57 | 5.8 | 9/9 runs | First page | Reference |
| Search: every useTranslation (80 hits in 40 files) | bykit find --all | 8 | 1,402 | 1,410 | 11.83 | 14.05 | 9.83 | 5.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk rg -n | 8 | 1,858 | 1,866 | 27.36 | 35.34 | 20.04 | 12.0 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn | 8 | 5,304 | 5,312 | 41.03 | 47.41 | 37.37 | 12.9 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (80 hits in 40 files) | rtk grep -rn (excl. node_modules) | 13 | 1,858 | 1,871 | 29.63 | 32.78 | 27.9 | 12.1 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (80 hits in 40 files) | rg -n (no wrapper) | 6 | 1,858 | 1,864 | 18.41 | 18.83 | 9.37 | 4.7 | 9/9 runs | Search results | Matched |
| Understand a 976-line file (37 declarations) | bykit read --outline | 9 | 701 | 710 | 6.36 | 6.76 | 4.7 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | bykit read --outline --all | 11 | 710 | 721 | 6.97 | 8.34 | 5.27 | 5.4 | 100% | Declaration outline | Reference |
| Understand a 976-line file (37 declarations) | rtk read -m 100 | 11 | 615 | 626 | 10.46 | 13.75 | 8.35 | 12.1 | Partial: 22% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read --level aggressive | 10 | 10,931 | 10,941 | 11.38 | 12.48 | 8.4 | 12.1 | 0% | Source preview | Reference |
| Understand a 976-line file (37 declarations) | rtk read (default) | 7 | 12,154 | 12,161 | 9.92 | 11.56 | 7.55 | 10.7 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 5.71 | 5.8 | 3.72 | 3.9 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 9.24 | 10.01 | 7.32 | 11.0 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 9.44 | 9.85 | 6.96 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (8 files) | bykit diff --name-only --all | 8 | 83 | 91 | 16.06 | 17.86 | 14.54 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | bykit diff --tree --all | 7 | 57 | 64 | 18.02 | 19.85 | 15.82 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | git diff --name-only | 5 | 79 | 84 | 13.59 | 15.59 | 11.61 | 8.0 | 9/9 runs | File list | Matched |
| Changed paths (8 files) | rtk git diff --name-only | 7 | 79 | 86 | 19.75 | 20.01 | 17.19 | 10.9 | 9/9 runs | File list | Matched |
| Change counts (8 files) | bykit diff --all | 5 | 97 | 102 | 17.24 | 18.25 | 22.68 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | git diff --numstat | 5 | 103 | 108 | 12.53 | 13.08 | 10.81 | 8.1 | 9/9 runs | Change summary | Matched |
| Change counts (8 files) | rtk git diff --numstat | 7 | 103 | 110 | 20.86 | 21.29 | 17.68 | 11.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 13.34 | 14.34 | 11.71 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 13.51 | 13.84 | 11.57 | 8.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 8.71 | 10.53 | 7.39 | 7.9 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 23.26 | 24.96 | 20.87 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | bykit run -- | 8 | 156 | 164 | 32.35 | 40.72 | 26.65 | 12.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk test | 7 | 118 | 125 | 34.1 | 34.73 | 29.52 | 12.8 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk err | 7 | 4,507 | 4,514 | 33.79 | 37.26 | 32.1 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | rtk summary | 7 | 117 | 124 | 48.63 | 50.35 | 45.0 | 12.8 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (300 lines, 3 different failures) | raw output | 4 | 6,035 | 6,039 | 23.41 | 25.51 | 20.55 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Search: every useTranslation (1600 hits in 800 files) | bykit find (page 1) | 6 | 1,166 | 1,172 | 58.26 | 69.08 | 112.95 | 8.0 | 0/9 runs | First page | Reference |
| Search: every useTranslation (1600 hits in 800 files) | bykit find --all | 8 | 28,349 | 28,357 | 63.03 | 64.93 | 95.12 | 6.5 | 9/9 runs | Search results | Matched |
| Search: every useTranslation (1600 hits in 800 files) | rtk rg -n | 8 | 4,720 | 4,728 | 63.27 | 76.66 | 105.74 | 13.3 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn | 8 | 5,309 | 5,317 | 266.01 | 283.62 | 261.69 | 17.8 | 0/9 runs | Includes dependencies | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rtk grep -rn (excl. node_modules) | 13 | 4,720 | 4,733 | 223.73 | 248.46 | 229.88 | 13.4 | 0/9 runs | Search results | Reference |
| Search: every useTranslation (1600 hits in 800 files) | rg -n (no wrapper) | 6 | 38,270 | 38,276 | 46.64 | 64.53 | 90.29 | 5.0 | 9/9 runs | Search results | Matched |
| Understand a 5,498-line file (205 declarations) | bykit read --outline | 9 | 4,053 | 4,062 | 8.91 | 9.15 | 6.3 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | bykit read --outline --all | 11 | 4,062 | 4,073 | 8.61 | 10.26 | 6.41 | 6.0 | 100% | Declaration outline | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read -m 100 | 11 | 311 | 322 | 10.37 | 12.36 | 8.43 | 12.6 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read --level aggressive | 10 | 65,471 | 65,481 | 11.79 | 14.92 | 8.81 | 12.9 | 0% | Source preview | Reference |
| Understand a 5,498-line file (205 declarations) | rtk read (default) | 7 | 72,294 | 72,301 | 9.86 | 12.46 | 8.01 | 10.9 | 100% | Source file | Reference |
| Read scripts from package.json | bykit json package.json scripts | 6 | 59 | 65 | 4.48 | 4.53 | 3.05 | 3.9 | 9/9 runs | Scripts object | Reference |
| Read scripts from package.json | rtk json package.json | 5 | 698 | 703 | 7.53 | 7.99 | 5.87 | 11.0 | 0/9 runs | Whole package | Reference |
| Read scripts from package.json | rtk json --keys-only | 8 | 259 | 267 | 7.62 | 7.73 | 5.75 | 10.9 | 0/9 runs | Keys only | Reference |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 18.48 | 22.29 | 22.97 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 19.98 | 21.61 | 23.31 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 15.8 | 16.07 | 19.56 | 8.5 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 23.47 | 25.78 | 27.1 | 11.0 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 23.65 | 25.66 | 43.23 | 8.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 17.3 | 17.94 | 21.39 | 8.8 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 23.14 | 25.26 | 27.38 | 11.0 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 12.93 | 13.15 | 11.41 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 12.4 | 13.52 | 11.57 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 8.59 | 8.89 | 7.19 | 8.6 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 22.19 | 22.71 | 19.7 | 11.6 | 0/9 runs | Unified patch | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | bykit run -- | 8 | 166 | 174 | 41.39 | 46.56 | 33.87 | 12.6 | 100% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk test | 7 | 127 | 134 | 40.64 | 47.33 | 38.58 | 13.0 | Partial: 14% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk err | 7 | 82,504 | 82,511 | 46.03 | 48.86 | 47.65 | 13.9 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | rtk summary | 7 | 127 | 134 | 288.76 | 301.87 | 288.24 | 13.4 | Partial: 57% | Filtered diagnostics | Reference |
| Generic test output, not a known runner (5,000 lines, 3 different failures) | raw output | 4 | 108,039 | 108,043 | 30.95 | 32.75 | 26.41 | 12.8 | 100% | Full runner output | Reference |

## macOS · Agent tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 8 | 147 | 155 | 360.45 | 377.63 | 352.07 | 36.7 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 3 | 191 | 194 | 373.32 | 395.94 | 373.92 | 36.6 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 4 | 431 | 435 | 348.93 | 350.5 | 339.23 | 36.3 | 100% | Full runner output | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | bykit run -- cargo test | 6 | 149 | 155 | 53.92 | 54.51 | 57.16 | 20.7 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | rtk cargo test | 4 | 211 | 215 | 58.57 | 60.26 | 65.28 | 20.6 | 100% | Filtered diagnostics | Reference |
| Real cargo test suite (300 tests, 3 failing; build done beforehand) | raw cargo test | 2 | 3,036 | 3,038 | 46.8 | 46.89 | 48.2 | 20.6 | 100% | Full runner output | Reference |
| TypeScript: tsc on 40 files, 3 errors | bykit run -- tsc | 9 | 72 | 81 | 856.45 | 956.53 | 1636.13 | 250.4 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | rtk tsc | 7 | 112 | 119 | 738.54 | 778.1 | 1566.22 | 258.0 | 100% | Filtered diagnostics | Reference |
| TypeScript: tsc on 40 files, 3 errors | raw tsc | 5 | 77 | 82 | 662.8 | 812.32 | 1575.92 | 258.7 | 100% | Full runner output | Reference |
| ESLint on 40 files, 2 errors and 1 warning | bykit run -- eslint | 6 | 79 | 85 | 230.17 | 238.71 | 276.29 | 79.0 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | rtk lint eslint | 5 | 109 | 114 | 203.37 | 203.74 | 257.82 | 78.4 | 100% | Filtered diagnostics | Reference |
| ESLint on 40 files, 2 errors and 1 warning | raw eslint | 2 | 196 | 198 | 190.29 | 190.53 | 251.42 | 79.0 | 100% | Full runner output | Reference |
| Vitest: 30 test files, 3 failing | bykit run -- vitest | 7 | 793 | 800 | 1772.15 | 1773.27 | 3807.36 | 104.3 | 100% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | rtk vitest | 5 | 65 | 70 | 1945.52 | 2018.92 | 4083.99 | 102.2 | 0% | Filtered diagnostics | Reference |
| Vitest: 30 test files, 3 failing | raw vitest | 3 | 1,505 | 1,508 | 1810.22 | 1836.94 | 3853.52 | 103.2 | 100% | Full runner output | Reference |
| jest through npm test: 30 test files, 3 failing | bykit run -- npm test | 6 | 186 | 192 | 913.99 | 929.03 | 1594.02 | 126.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk npm test | 4 | 735 | 739 | 954.72 | 1125.8 | 1690.49 | 123.3 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk test npm test | 5 | 105 | 110 | 896.96 | 903.74 | 1528.59 | 126.1 | Partial: 57% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | rtk jest | 3 | 1,575 | 1,578 | 758.82 | 761.6 | 1316.38 | 126.1 | 100% | Filtered diagnostics | Reference |
| jest through npm test: 30 test files, 3 failing | raw npm test | 2 | 752 | 754 | 868.19 | 868.89 | 1431.31 | 125.8 | 100% | Full runner output | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | bykit shot URL (1 call) | 42 | 154 | 196 | 2111.51 | 2341.48 | 2089.75 | 192.2 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser (12 calls) | 113 | 228 | 341 | 2902.62 | 2920.33 | 2590.45 | 191.3 | 4/4 PNGs | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths (4 PNGs) | agent-browser batch (1 call) | 119 | 228 | 347 | 2718.57 | 2730.3 | 2438.23 | 191.6 | 4/4 PNGs | Screenshots | Reference |
| Probe a page: click, read text, collect console errors | bykit page (1 call) | 25 | 65 | 90 | 1125.56 | 1130.57 | 1655.28 | 191.5 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | bykit page --session (2 calls) | 36 | 74 | 110 | 1412.59 | 1662.75 | 1921.09 | 189.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser (6 calls) | 36 | 52 | 88 | 1817.03 | 1936.13 | 2367.78 | 192.6 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser batch (1 call) | 37 | 52 | 89 | 1809.94 | 1910.79 | 2262.38 | 191.2 | 100% | Page probe | Reference |
| Probe a page: click, read text, collect console errors | agent-browser read (1 call) | 16 | 12 | 28 | 250.66 | 253.41 | 14.06 | 7.8 | Partial: 50% | Page probe | Reference |
| Network: which requests did the page make, and which failed? | bykit page (1 call) | 27 | 141 | 168 | 1153.57 | 1192.37 | 1616.4 | 190.2 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser (4 calls) | 32 | 153 | 185 | 1692.42 | 1700.99 | 2163.09 | 190.6 | 100% | Network trace | Reference |
| Network: which requests did the page make, and which failed? | agent-browser batch (1 call) | 34 | 160 | 194 | 1857.54 | 1961.92 | 2039.71 | 189.9 | 100% | Network trace | Reference |
| Accessibility tree of the whole page | bykit page (1 call) | 29 | 119 | 148 | 1053.98 | 1179.94 | 1566.36 | 190.6 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser (4 calls) | 31 | 147 | 178 | 1569.12 | 1617.5 | 1980.01 | 191.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of the whole page | agent-browser batch (1 call) | 33 | 147 | 180 | 1795.92 | 1874.77 | 2055.85 | 190.1 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 1148.06 | 1216.6 | 1639.43 | 190.5 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser (4 calls) | 36 | 95 | 131 | 1760.33 | 1778.91 | 2148.7 | 189.9 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | agent-browser batch (1 call) | 37 | 95 | 132 | 1812.43 | 1925.71 | 2031.41 | 190.0 | 100% | Accessibility tree | Reference |
| Warm browser: get text body | agent-browser · get text body | — | — | — | 11.78 | — | — | — | Reported | Timing only | Reference |
| Warm browser: get text body | bykit --session · get text body | — | — | — | 12.39 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | agent-browser · console | — | — | — | 7.61 | — | — | — | Reported | Timing only | Reference |
| Warm browser: console | bykit --session · console | — | — | — | 9.69 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | agent-browser · screenshot #card | — | — | — | 145.7 | — | — | — | Reported | Timing only | Reference |
| Warm browser: screenshot #card | bykit --session · screenshot #card | — | — | — | 211.01 | — | — | — | Reported | Timing only | Reference |

## Windows · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 43.5 | 224.41 | 33.33 | 1.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 2,026 | 2,032 | 25.12 | 211.43 | 30.21 | 3.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 2,026 | 2,033 | 22.99 | 148.57 | 51.04 | 28.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 32.18 | 240.57 | 23.96 | 1.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,107 | 1,124 | 26.75 | 347.27 | 27.08 | 3.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,107 | 1,125 | 26.85 | 225.12 | 44.79 | 28.9 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 29.1 | 38.92 | 33.33 | 1.8 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 512 | 518 | 25.85 | 28.87 | 47.92 | 3.1 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 512 | 519 | 22.51 | 27.81 | 30.21 | 28.7 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 28.77 | 36.58 | 36.46 | 1.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 592 | 598 | 26.79 | 28.57 | 18.75 | 3.1 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 592 | 599 | 23.38 | 28.77 | 58.33 | 28.7 | 17/17 runs | Matching line counts | Matched |

## Windows · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 55.29 | 212.63 | 326.04 | 4.3 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 41,732 | 41,738 | 54.69 | 198.75 | 362.5 | 4.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 41,732 | 41,739 | 52.27 | 57.77 | 414.58 | 29.4 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 53.96 | 178.09 | 339.58 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 23,333 | 23,350 | 52.32 | 178.51 | 352.08 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 23,333 | 23,351 | 52.19 | 54.86 | 377.08 | 29.6 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 53.71 | 67.84 | 345.83 | 4.3 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 10,865 | 10,871 | 53.69 | 57.42 | 338.54 | 4.6 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 10,865 | 10,872 | 50.59 | 202.71 | 363.54 | 29.1 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 53.32 | 234.24 | 333.33 | 3.9 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 12,465 | 12,471 | 53.41 | 57.23 | 368.75 | 4.4 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 12,465 | 12,472 | 53.52 | 61.75 | 429.17 | 29.2 | 17/17 runs | Matching line counts | Matched |

## Windows · Log summary · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Generic test log (5,000 tests, 3 failures) | bykit run -- | 8 | 153 | 161 | 97.39 | 672.15 | — | — | 9/9 runs | Failure summary | Reference |
| Generic test log (5,000 tests, 3 failures) | raw output | 4 | 108,040 | 108,044 | 48.91 | 279.77 | — | — | 9/9 runs | Full runner output | Reference |

## Windows · Specialized CLI tools · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Change a nested YAML value and preserve all other bytes | bykit json --set | 12 | 19 | 31 | 21.4 | 22.16 | 13.39 | 1.2 | 1/1 files | File edits | Reference |
| Change a nested YAML value and preserve all other bytes | yq -i | 14 | 0 | 14 | 59.95 | 174.29 | 49.11 | 48.0 | 0/1 files | File edits | Reference |

## Windows · Specialized CLI tools · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Read one complete TypeScript method by name | bykit read --symbol | 12 | 402 | 414 | 15.54 | 16.52 | 13.39 | 1.8 | 9/9 runs | Method body | Matched |
| Read one complete TypeScript method by name | ast-grep scan | 49 | 1,518 | 1,567 | 33.87 | 40.06 | 29.02 | 4.7 | 9/9 runs | Method body | Matched |
| Replace a literal across 200 TypeScript JSX files | bykit replace --apply | 14 | 10 | 24 | 72.49 | 119.34 | 95.98 | 3.5 | 200/200 files | File edits | Matched |
| Replace a literal across 200 TypeScript JSX files | fd + sd | 25 | 0 | 25 | 229.3 | 232.76 | 234.38 | 5.2 | 200/200 files | File edits | Matched |

## Windows · Playwright CLI · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Screenshot one element: 2 themes × 2 widths | bykit shot (1 call) | 42 | 118 | 160 | 989.57 | 1012.45 | 2259.38 | 114.0 | 4/4 files | Screenshots | Reference |
| Screenshot one element: 2 themes × 2 widths | playwright-cli (3 calls) | 144 | 316 | 460 | 2219.04 | 2238.61 | 3709.38 | 129.9 | 4/4 files | Screenshots | Reference |
| Probe a page: click, text, console | bykit page (1 call) | 25 | 65 | 90 | 711.53 | 870.16 | 1859.38 | 84.4 | 100% | Page probe | Reference |
| Probe a page: click, text, console | playwright-cli (5 calls) | 87 | 459 | 546 | 3188.09 | 3318.94 | 4421.88 | 130.0 | 100% | Page probe | Reference |
| Trace successful and failed requests | bykit page (1 call) | 27 | 141 | 168 | 736.92 | 1900.76 | 2025.0 | 53.8 | 100% | Network trace | Reference |
| Trace successful and failed requests | playwright-cli (4 calls) | 86 | 292 | 378 | 3603.98 | 4012.43 | 5790.62 | 137.5 | 100% | Network trace | Reference |
| Accessibility tree of one form | bykit page (1 call) | 32 | 81 | 113 | 788.09 | 800.87 | 2375.0 | 101.8 | 100% | Accessibility tree | Reference |
| Accessibility tree of one form | playwright-cli (4 calls) | 87 | 286 | 373 | 2950.57 | 3081.79 | 6025.0 | 134.1 | 100% | Accessibility tree | Reference |

## Linux · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 2.12 | 2.22 | 1.94 | 9.3 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 3.1 | 4.04 | 3.13 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 1.54 | 1.62 | 2.36 | 5.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 2.28 | 2.35 | 2.1 | 9.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 3.16 | 4.2 | 3.27 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 1.68 | 1.99 | 2.51 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 2.08 | 2.14 | 1.9 | 9.1 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 3.03 | 4.1 | 3.2 | 5.2 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 1.58 | 2.58 | 2.35 | 4.9 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 2.1 | 2.31 | 1.98 | 9.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 3.66 | 4.03 | 3.23 | 5.2 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 1.56 | 1.6 | 2.41 | 4.9 | 17/17 runs | Matching line counts | Matched |

## Linux · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 9.27 | 9.68 | 18.01 | 10.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 11.18 | 11.82 | 25.94 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 5.2 | 5.32 | 16.51 | 5.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 9.77 | 10.27 | 19.22 | 9.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 11.48 | 11.72 | 27.04 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 5.65 | 5.75 | 17.76 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 9.06 | 9.31 | 17.87 | 9.6 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 11.95 | 12.34 | 27.74 | 5.8 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 5.15 | 5.54 | 16.15 | 5.3 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 9.11 | 9.34 | 18.1 | 9.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 12.14 | 12.63 | 28.38 | 5.8 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 5.44 | 5.65 | 17.37 | 5.4 | 17/17 runs | Matching line counts | Matched |

## Linux · tokf · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Changed paths (60 files) | bykit diff --name-only --all | 8 | 645 | 653 | 4.4 | 4.6 | 6.8 | 7.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | bykit diff --tree --all | 7 | 432 | 439 | 4.46 | 4.59 | 6.62 | 7.4 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | git diff --name-only | 5 | 639 | 644 | 3.31 | 3.42 | 5.55 | 5.9 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | rtk git diff --name-only | 7 | 639 | 646 | 7.63 | 8.2 | 8.83 | 9.2 | 9/9 runs | File list | Matched |
| Changed paths (60 files) | tokf run git diff --name-only | 8 | 450 | 458 | 7.96 | 8.06 | 9.76 | 13.9 | 9/9 runs | File list | Matched |
| Change counts (60 files) | bykit diff --all | 5 | 691 | 696 | 6.61 | 6.91 | 12.82 | 8.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | git diff --numstat | 5 | 819 | 824 | 4.8 | 4.87 | 6.87 | 5.9 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | rtk git diff --numstat | 7 | 819 | 826 | 9.52 | 10.06 | 10.53 | 9.2 | 9/9 runs | Change summary | Matched |
| Change counts (60 files) | tokf run git diff --numstat | 8 | 819 | 827 | 8.36 | 8.51 | 10.15 | 13.3 | 9/9 runs | Change summary | Matched |
| Unified patch (one changed file) | bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | 3.08 | 3.17 | 3.74 | 8.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | 3.07 | 3.1 | 3.59 | 8.4 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | 1.81 | 1.86 | 1.85 | 6.0 | 9/9 runs | Unified patch | Matched |
| Unified patch (one changed file) | rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | 7.47 | 7.71 | 6.67 | 10.1 | 0/9 runs | Unified patch | Reference |
| Unified patch (one changed file) | tokf run git diff -- src/features/badge0/Table107.tsx | 15 | 54 | 69 | 6.9 | 7.04 | 6.35 | 13.9 | 0/9 runs | Unified patch | Reference |

## Linux · tokf · Single fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Real pytest suite (300 tests, 3 failing) | bykit run -- pytest | 11 | 121 | 132 | 277.24 | 279.15 | 278.31 | 31.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | raw pytest | 8 | 407 | 415 | 275.62 | 276.06 | 274.33 | 31.8 | 100% | Full runner output | Reference |
| Real pytest suite (300 tests, 3 failing) | tokf run pytest | 10 | 215 | 225 | 279.77 | 280.56 | 279.17 | 31.8 | 100% | Filtered diagnostics | Reference |
| Real pytest suite (300 tests, 3 failing) | rtk pytest | 9 | 190 | 199 | 278.54 | 284.05 | 280.63 | 31.8 | 100% | Filtered diagnostics | Reference |

## macOS · bgrep · Small fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 1,402 | 1,410 | 16.54 | 21.82 | 14.28 | 5.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 1,858 | 1,864 | 23.85 | 29.71 | 16.46 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 1,858 | 1,865 | 11.96 | 19.54 | 13.48 | 4.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 986 | 1,005 | 12.49 | 20.17 | 11.4 | 5.6 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 1,013 | 1,030 | 17.13 | 19.75 | 10.91 | 4.9 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 1,013 | 1,031 | 9.02 | 13.14 | 10.92 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 397 | 407 | 9.76 | 11.95 | 7.78 | 5.5 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 428 | 434 | 15.57 | 21.66 | 9.64 | 4.7 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 428 | 435 | 7.15 | 8.62 | 8.88 | 4.1 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 521 | 531 | 8.54 | 9.81 | 6.93 | 5.5 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 508 | 514 | 16.77 | 19.98 | 8.56 | 4.7 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 508 | 515 | 7.11 | 7.54 | 8.94 | 4.1 | 17/17 runs | Matching line counts | Matched |

## macOS · bgrep · Large fixtures

| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| Matching lines (literal) | bykit find useTranslation . --all | 8 | 28,349 | 28,357 | 54.49 | 66.82 | 94.61 | 6.5 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | rg -n useTranslation . | 6 | 38,270 | 38,276 | 55.61 | 66.73 | 100.46 | 5.0 | 17/17 runs | Matching lines | Matched |
| Matching lines (literal) | bgrep -n useTranslation . | 7 | 38,270 | 38,277 | 36.09 | 41.44 | 93.05 | 4.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bykit find 'export function C[0-9]*[37]\(' . --all | 19 | 20,679 | 20,698 | 54.18 | 64.09 | 96.27 | 6.7 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | rg -n 'export function C[0-9]*[37]\(' . | 17 | 21,466 | 21,483 | 54.56 | 65.4 | 101.15 | 5.1 | 17/17 runs | Matching lines | Matched |
| Matching lines (regex) | bgrep -n 'export function C[0-9]*[37]\(' . | 18 | 21,466 | 21,484 | 39.26 | 49.59 | 98.92 | 5.2 | 17/17 runs | Matching lines | Matched |
| Matching files | bykit find useTranslation . --files --all | 10 | 8,343 | 8,353 | 47.39 | 53.73 | 80.51 | 6.4 | 17/17 runs | Matching files | Matched |
| Matching files | rg -l useTranslation . | 6 | 9,134 | 9,140 | 54.86 | 63.0 | 104.92 | 5.0 | 17/17 runs | Matching files | Matched |
| Matching files | bgrep -l useTranslation . | 7 | 9,134 | 9,141 | 33.92 | 39.71 | 79.44 | 4.3 | 17/17 runs | Matching files | Matched |
| Matching line counts | bykit find useTranslation . --count --all | 10 | 10,748 | 10,758 | 53.02 | 64.18 | 83.94 | 6.4 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | rg -c useTranslation . | 6 | 10,734 | 10,740 | 60.73 | 67.59 | 107.93 | 5.0 | 17/17 runs | Matching line counts | Matched |
| Matching line counts | bgrep -c useTranslation . | 7 | 10,734 | 10,741 | 37.6 | 38.76 | 92.93 | 4.5 | 17/17 runs | Matching line counts | Matched |
