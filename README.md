# bykit

**The scripts coding agents keep rewriting, as one small CLI.** Coding agents (Claude
Code, Codex and others) spend a surprising share of their output writing throwaway
Python, Node and shell scripts: to edit a file, read a JSON key, query SQLite, take a
screenshot, probe a page or free a port. bykit replaces those scripts with short,
safe commands whose output is sized for a model's context.

One Rust binary for macOS, Linux and Windows. No service, no network, no runtime, no
browser download. [SPEC.md](SPEC.md) is the contract. MIT licensed.

<!-- demo -->
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="assets/demo.png">
  <img src="assets/demo.gif" width="830" alt="bykit in a terminal. Read one method of a 516-line file. Change one YAML value, keep the comment. 100 lines of pytest output: see the failure, keep the log. Take real screenshots, light and dark.">
</picture>
<!-- /demo -->

```sh
bykit edit < change.patch                         # exact edits; line endings and encoding kept
bykit read src/engine.ts --symbol Engine.start    # one method of a 5,000-line file
bykit json locales/en.json --missing-in locales/de.json
bykit sql app.db 'select id, title from sessions limit 5'
bykit shot http://127.0.0.1:5173/ --out ui.png --theme light,dark --size 1280x900,800x900
bykit page http://127.0.0.1:5173/ --console --click '#save' --text .toast
bykit port 5173 --kill
```

## Why: what agents were actually doing

We read every agent transcript of one large TypeScript + Rust desktop application
repository: 1,968 transcripts, 569 sessions, 136,000 shell calls, October to November
2026. Agents had written **22,263 inline scripts** (`python -`, `python -c`, `node -e`,
heredocs), about **10 million output tokens** of code whose only job was plumbing.

| What the script did | Calls | Sessions | Problem |
|---|---:|---:|---|
| Edit a file: `open().read()`, `assert old in s`, `replace`, `write()` | 12,827 | 230 | 7.7 % failed, against 0.8 % for the agent's own edit tool; replayed on Windows, 31 of 43 sampled scripts turned LF files into CRLF (text-mode writes) |
| Drive a browser with Playwright/CDP: probe a page, take screenshots | 2,102 | 94–107 | a new script each time (median about 1,400 characters), plus a dependency on Node packages |
| Read or update JSON (configs, baselines, manifests) | 1,790 | 111 | 16 % of JSON writes failed |
| Locale work: add a key to eight languages, find missing keys | 1,190 | 107 | 18 % of JSON writes failed |
| Query an SQLite database read-only | 452 | 45 | connection boilerplate in every call |
| Write a server for a test fixture | 240 | 45 | rewritten in each session |
| PIL/numpy image crops and comparisons | 223 | 17 | |
| Find and kill the process holding a port | 207 | 39 | rewritten in each session; the commands differ by OS |

A further 41 failures were `UnicodeEncodeError` from a Windows console code page. Each
bykit command below exists because one of these rows kept coming back.

## What it replaces

| Instead of writing… | Use |
|---|---|
| a Python heredoc that reads, asserts, replaces and writes a file | `bykit edit` (raw patch or JSON plan) |
| a regex rename script over many files | `bykit replace old new src --apply` |
| `cat` of a 5,000-line file to find one method | `bykit read FILE --outline`, `--symbol Class.method` |
| `grep -rn` with thousands of hits | `bykit find PATTERN PATHS` (paged, grouped by directory) |
| a script that loads JSON/YAML/TOML to print or change one value | `bykit json FILE a.b[0]`, `--set a.b[0]=1` |
| a script that compares or edits locale files | `bykit json --missing-in`, `--has`, `--set-each`, `--unused-in` |
| `python -c "import sqlite3 …"` | `bykit sql DB 'select …'` |
| a Playwright screenshot script | `bykit shot URL --out a.png --theme --size --selector` |
| a Playwright/CDP script that prints text, DOM or console errors | `bykit page URL --text --html --eval --console --network --a11y --click --real-click --select --drag` |
| a Node or Python static server for a fixture | `bykit serve DIR` |
| `Get-NetTCPConnection` + `Stop-Process`, or `lsof` + `kill` | `bykit port N --kill` |
| PIL/numpy crop and diff code | `bykit shot a.png --compare b.png`, `--crop` |
| piping test output through `grep`/`tail` and losing the rest | `bykit run -- CMD` (errors on screen, full log on disk) |
| `git diff` of everything to see what changed | `bykit diff` (one row per file; `--base main` for everything since the merge base with `main`), `--file F` for one |

## Benchmarks

Tokens for one task per kind of work, against **the best other tool**: the lowest complete
answer of any command, script, RTK or agent-browser.

<!-- summary-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/summary-windows-dark.svg">
  <img src="assets/summary-windows-light.svg" alt="bykit: fewer tokens in 2 tasks, more in 3. Windows 11, bare metal. Bar chart, each task on its own scale from zero. 7 tasks, each against the best other tool. Same in 1, not compared in 1. Search a repo: bykit 31,557 tokens, git grep -n 36,676 tokens, −14% (fewer). Outline a file: bykit 4,446 tokens, rg -n declarations 3,962 tokens, +12% (more). Read JSON values: bykit 65 tokens, jq 65 tokens, 0% (same). Edit files: bykit 672 tokens, no other complete answer. See what changed: bykit 1,068 tokens, rtk git status 706 tokens, +51% (more). Run failing tests: bykit 760 tokens, raw output 108,044 tokens, −99% (fewer). Check a web page: bykit 90 tokens, agent-browser (6 calls) 88 tokens, +2% (more). All tasks, in the detailed charts: bykit used more in 7 of 20 against usual tools, 4 of 16 against agent tools.">
</picture>

Tokens for every measured task from the [table above](#why-what-agents-were-actually-doing),
against **the kind of script agents usually write** (the benchmark's own examples).

<!-- scripts-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/scripts-windows-dark.svg">
  <img src="assets/scripts-windows-light.svg" alt="bykit against agents&#x27; usual scripts: fewer tokens in 9 tasks, more in 2. Windows 11, bare metal. Bar chart, each task on its own scale from zero. 12 tasks, each against the best script. Same in 0, not compared in 1. Scripts only: the best other tools are in the summary chart. Edit files: bykit 672 tokens, bykit: 8 of 8, script: 7 of 8 edits correct. Rename across files: bykit 1,468 tokens, python script 66 tokens, +2,124% (more). Take screenshots: bykit 187 tokens, Python Playwright script 144 tokens, +30% (more). Check a web page: bykit 90 tokens, Python Playwright script 187 tokens, −52% (fewer). Read JSON values: bykit 65 tokens, node -e 78 tokens, −17% (fewer). Find missing keys: bykit 186 tokens, node -e 214 tokens, −13% (fewer). Add a locale key: bykit 129 tokens, node -e 149 tokens, −13% (fewer). Query SQLite rows: bykit 143 tokens, python script 196 tokens, −27% (fewer). Count SQLite rows: bykit 23 tokens, python script 81 tokens, −72% (fewer). Serve test files: bykit 50 tokens, node inline server 240 tokens, −79% (fewer). Who uses a port: bykit 17 tokens, PowerShell Get-NetTCPConnection 90 tokens, −81% (fewer). Free a port: bykit 37 tokens, PowerShell Stop-Process 41 tokens, −10% (fewer). Against the best usual tool, script or not, bykit used more in 4 of these 11 and the same in 1. The result changes for: Read JSON values, Query SQLite rows, Serve test files. Not compared: Edit files (no complete script). In the README&#x27;s “Why” table, but not measured: JSON updates (except locales); image crops. The scripts are the benchmark&#x27;s examples, not from the transcripts.">
</picture>

### In short

- **Tokens, on Windows.** In the 21 tasks against scripts and standard tools, bykit needed fewer
  tokens in 12, the same in 1 and more in 7 (and 1 with no other complete answer). In the 16
  tasks against RTK, agent-browser and the plain commands: fewer tokens in 12, the same in 0 and
  more in 4. Each time, bykit is compared with the best complete answer of any other tool.
- **Time, on Windows.** Against scripts and standard tools: faster in 13, about as fast in 0 and
  slower in 7 (and 1 with no other complete answer). Against RTK, agent-browser and the plain
  commands, including 3 calls on an open page: faster in 8, about as fast in 2 and slower in 9.
- **Where it saves most** against scripts and standard tools. A failing test run with 5,000
  lines of output: 760 tokens instead of 108,044, with every failure shown. Changing one value
  in a YAML file: 19 tokens instead of 89. Finding out who listens on a port: 17 tokens instead
  of 90.
- **Where it costs more.** A rename across 800 files needs 1,468 tokens, because bykit lists
  every changed file, against 20 for `grep` and `sed`, which print nothing. It also takes 1.8 s,
  against 639 ms for a Python script. Seeing what changed in 60 files takes 1,068 tokens with
  `bykit diff`, against 706 for `rtk git status` (file names only). On Windows, every test,
  type-check and lint run in the RTK comparison took 51 to 259 ms longer through `bykit run`
  than the fastest other complete answer. bykit also needed more tokens for the file outline,
  the latest SQLite rows, `serve`, `wait`, four screenshots, `tsc`, ESLint and the page check,
  and more time for adding a key to locale files and for a console call on an open page. Every
  loss: [Where bykit does not win](#where-bykit-does-not-win).
- **Right more often.** Eight benchmark edits came out byte-identical 8 of 8 times with `bykit
  edit`. The Python scripts got 7 of 8 (one edit changed the line endings), the Node scripts 7
  of 8. The PyYAML script and the tomllib + tomli_w script lost the comments of the YAML and
  TOML file; the tomlkit script kept them.
- **Starts fast.** bykit starts in 18 ms, Python in 37 ms, Node in 55 ms and PowerShell in 240
  ms, before any work. `rg` (17 ms) starts a little faster.
- **Linux in Docker** has [its own section](#linux-in-docker); never compare it with the Windows
  numbers. Tokens: against scripts and standard tools (21 tasks), fewer tokens in 11, the same
  in 0 and more in 9 (and 1 with no other complete answer); against RTK, agent-browser and the
  plain commands (16 tasks), fewer tokens in 13, the same in 0 and more in 3. Time: against
  scripts and standard tools, faster in 9, about as fast in 2 and slower in 9 (and 1 with no
  other complete answer); against RTK, agent-browser and the plain commands, including 3 calls
  on an open page, faster in 11, about as fast in 2 and slower in 6. The largest losses there:
  the same rename (1,468 tokens against 20, 408 ms against 117 ms) and freeing a port (93 tokens
  against 18, 126 ms against 34 ms). macOS was not measured.

### How to read the tables

- **What was measured:** bykit 0.3.0 (a release build of commit `6ddb747` plus the uncommitted
  0.3.0 changes) on 30 November 2026, on one Windows 11 machine (x86_64, 32 logical CPUs). Every
  browser row there uses Microsoft Edge 158, for all tools. Versions of everything else:
  [results](bench/results/README.md). Linux was measured in Docker and has [its own
  tables](#linux-in-docker); macOS [was not measured](#macos).
- **Tokens** are counted with tiktoken `o200k_base`, a close stand-in for the tokenizers of
  current models. "tok" is always the total: what the agent types (the command or script) plus
  what it reads back.
- **Time** is the median of 20 runs, with the tools taking turns so that background load hits
  all of them alike. Some tables have fewer runs: renames and freeing a port 8, `serve` and
  `wait` 10, browser tasks 5. In the RTK and agent-browser tables it is 15 (test runners 7,
  browser tasks 5, calls on an open page 30), and 30 per version in the comparison of the two
  bykit versions. Absolute times vary between machines; compare the rows with each other. The
  machine was not completely idle: see [results](bench/results/README.md#load).
- **Correct** means the answer was checked: the share of required facts in the output, or
  byte-identical files after an edit. Only complete answers are compared. An arm that leaves out
  part of the answer is never counted as a win, for bykit or for any other tool.
- **Which numbers are shown:** for bykit, the first complete command in the report (`base`). For
  the others, the complete answer with the fewest tokens, and the fastest one if that is another
  command. bykit is compared with the best of them, so its tokens and its time may have
  different opponents. Times within 5 % count as about the same. **Bold** means bykit is better.
- **Agent shell:** the runs set `CLAUDECODE=1`, as in Claude Code, so Vitest and jest print the
  shorter report they have for agents. Without it, their plain output is longer, and bykit's is
  about the same.

### Against the usual way: scripts and standard tools

Workspace: 4,000 source files, a 5,498-line class file, 8 locale files of 3,000 keys, an SQLite
database of 200,000 rows. Windows 11, bare metal; bykit 0.3.0 ([full
report](bench/results/compare-0.3.0-windows.md), which also has a small workspace).

**Reading code and data**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| Find every use of a function (1,600 hits in 800 files) | `git grep -n`: 36,676 tok, 104 ms · fastest `rg -n`: 41,737 tok, 90 ms | `bykit find --all`: 31,557 tok, 62 ms | **−14 % tokens** · **1.5× faster** |
| List the 205 declarations of a 5,498-line file | `rg -n declarations`: 3,962 tok, 21 ms | `bykit read --outline --all`: 4,446 tok, 26 ms | +12 % tokens · 1.2× slower |
| Read one method of that file (31 lines) | `grep -n + sed -n (2 calls)`: 607 tok, 55 ms · fastest `python script`: 622 tok, 51 ms | `bykit read --symbol`: 526 tok, 26 ms | **−13 % tokens** · **1.9× faster** |
| Read `scripts` from `package.json` | `jq`: 65 tok, 19 ms | `bykit json`: 65 tok, 17 ms | same tokens · **1.1× faster** |
| Keys missing in one locale (31 of 3,000) | `node -e`: 214 tok, 65 ms · fastest `python script`: 235 tok, 54 ms | `bykit json --missing-in`: 186 tok, 23 ms | **−13 % tokens** · **2.4× faster** |
| Latest 8 rows of a 200,000-row SQLite table | `sqlite3 -readonly`: 140 tok, 24 ms | `bykit sql`: 143 tok, 21 ms | +2 % tokens · **1.2× faster** |
| SQLite tables with row counts | `sqlite3 .tables + count (2 calls)`: 46 tok, 72 ms · fastest `python script`: 81 tok, 69 ms | `bykit sql (no query)`: 23 tok, 35 ms | **−50 % tokens** · **1.9× faster** |

**Changing files**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| 8 edit tasks, one after another | no complete answer · incomplete `python heredoc`: 1,008 tok, 357 ms (7/8 (1 EOL damage)) · incomplete `node script`: 1,568 tok, 488 ms (7/8) · incomplete `native Edit tool (sim)`: 971 tok (7/8) | `bykit edit (raw patch)`: 672 tok, 194 ms | no other complete answer |
| Change one value in a YAML file | `python regex script`: 89 tok, 53 ms · incomplete `python PyYAML script`: 57 tok, 72 ms (values ok; damage: 7/7 comments lost, 14/26 other lines changed, line endings changed) | `bykit json --set`: 19 tok, 26 ms | **−79 % tokens** · **2.0× faster** |
| Change one value in a TOML file | `python tomlkit script`: 69 tok, 81 ms · fastest `python regex script`: 91 tok, 52 ms · incomplete `python tomllib + tomli_w script`: 51 tok, 65 ms (values ok; damage: 7/7 comments lost, 13/22 other lines changed) | `bykit json --set`: 21 tok, 23 ms | **−70 % tokens** · **2.2× faster** |
| Add one key to 8 locale files (3,000 keys each) | `node -e`: 149 tok, 73 ms | `bykit json --set-each`: 129 tok, 96 ms | **−13 % tokens** · 1.3× slower |
| Rename a name in 800 of 4,000 files | `grep -rl \| xargs sed -i`: 20 tok, 4.5 s · fastest `python script`: 66 tok, 639 ms · incomplete `rg -l \| xargs sed -i`: 15,886 tok, 333 ms (MISMATCH (no-op)) | `bykit replace --apply`: 1,468 tok, 1.8 s | +7,240 % tokens · 2.9× slower |

**Tests and changes**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| What changed? (60 modified files) | `git diff --stat`: 972 tok, 69 ms | `bykit diff`: 1,068 tok, 102 ms | +10 % tokens · 1.5× slower |
| A failing test run, 5,000 lines, 3 different failures | `raw output`: 108,044 tok, 43 ms · incomplete `\| tail -40`: 885 tok, 114 ms (14%) · incomplete `\| grep -E 'FAIL\|Error'`: 108 tok, 161 ms (86%) | `bykit run --`: 760 tok, 101 ms | **−99 % tokens** · 2.4× slower |
| The same, but all 3 failures have the same message | `raw output`: 108,046 tok, 42 ms · incomplete `\| tail -40`: 885 tok, 128 ms (14%) · incomplete `\| grep -E 'FAIL\|Error'`: 109 tok, 164 ms (86%) | `bykit run --`: 504 tok, 99 ms | **−99.5 % tokens** · 2.3× slower |

**Processes and the browser**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| Who is listening on a port? | `PowerShell Get-NetTCPConnection`: 90 tok, 1.1 s · fastest `netstat -ano \| findstr`: 114 tok, 73 ms | `bykit port`: 17 tok, 39 ms | **−81 % tokens** · **1.9× faster** |
| Free a port | `PowerShell Stop-Process`: 41 tok, 1.4 s | `bykit port --kill`: 37 tok, 212 ms | **−10 % tokens** · **6.6× faster** |
| Serve a fixture folder (start to first answer) | `python -m http.server`: 46 tok, 195 ms · fastest `node inline server`: 240 tok, 130 ms | `bykit serve`: 50 tok, 62 ms | +9 % tokens · **2.1× faster** |
| Wait until a server answers | `curl loop (0.5 s)`: 31 tok, 1.3 s · fastest `curl loop (0.1 s)`: 31 tok, 869 ms | `bykit wait URL`: 40 tok, 1.1 s | +29 % tokens · 1.3× slower |
| Screenshot an element, 2 themes × 2 widths | `Python Playwright script`: 144 tok, 2.1 s | `bykit shot URL`: 187 tok, 1.1 s | +30 % tokens · **1.8× faster** |
| Click, read the text, collect console errors | `Python Playwright script`: 187 tok, 1.3 s | `bykit page --click --text --console`: 90 tok, 806 ms | **−52 % tokens** · **1.6× faster** |

<details>
<summary>Tokens per task: bykit and the usual tools (Windows)</summary>

<!-- tokens-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/tokens-windows-dark.svg">
  <img src="assets/tokens-windows-light.svg" alt="Tokens per task: bykit and the usual tools. Windows 11, bare metal. Dot plot on a log scale. Against the best complete answer of any other tool, bykit used fewer tokens in 12 of 20 comparisons, the same number in 1, and more in 7. In 1 more task, no other tool gave a complete answer that could be compared. bykit higher: Understand a file: its declarations (4,446 against 3,962 tokens for rg -n declarations); SQLite: latest sessions (143 against 140 tokens for sqlite3 -readonly); Rename useTranslation → useT (1,468 against 20 tokens for grep -rl | xargs sed -i); What changed? (1,068 against 972 tokens for git diff --stat); Serve a fixture directory (50 against 46 tokens for python -m http.server); Wait until a server answers (40 against 31 tokens for curl loop (0.5 s)); Screenshot one element: 2 themes × 2 widths (187 against 144 tokens for Python Playwright script). Tie: Read scripts from package.json (65 against 65 tokens for jq). bykit lower: Search a repo: every useTranslation (31,557 against 36,676 tokens for git grep -n); Read one method of that file (526 against 607 tokens for grep -n + sed -n (2 calls)); Keys missing in de.json (186 against 214 tokens for node -e); SQLite: tables with row counts (23 against 46 tokens for sqlite3 .tables + count (2 calls)); Change one nested value in a YAML file (19 against 89 tokens for python regex script); Change one nested value in a TOML file (21 against 69 tokens for python tomlkit script); Add one key to every locale file (129 against 149 tokens for node -e); Failing test suite: different failures (760 against 108,044 tokens for raw output); Failing test suite: same message (504 against 108,046 tokens for raw output); Who is listening on a port? (17 against 90 tokens for PowerShell Get-NetTCPConnection); Free a port (37 against 41 tokens for PowerShell Stop-Process); Probe a page: click, text, console errors (90 against 187 tokens for Python Playwright script). Only bykit complete: Edit files: the benchmark edit tasks.">
</picture>

</details>

<details>
<summary>Time per task: bykit and the usual tools (Windows)</summary>

<!-- time-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/time-windows-dark.svg">
  <img src="assets/time-windows-light.svg" alt="Time per task: bykit and the usual tools. Windows 11, bare metal. Dot plot on a log scale. Against the best complete answer of any other tool, bykit was faster in 13 of 20 comparisons, about the same (within 5%) in 0, and slower in 7. In 1 more task, no other tool gave a complete answer that could be compared. bykit higher: Understand a file: its declarations (25.8 against 21.1 ms for rg -n declarations); Add one key to every locale file (96.0 against 73.4 ms for node -e); Rename useTranslation → useT (1,845 against 639 ms for python script); What changed? (102 against 68.6 ms for git diff --stat); Failing test suite: different failures (101 against 42.5 ms for raw output); Failing test suite: same message (99.1 against 42.4 ms for raw output); Wait until a server answers (1,131 against 869 ms for curl loop (0.1 s)). bykit lower: Search a repo: every useTranslation (61.9 against 90.0 ms for rg -n); Read one method of that file (26.2 against 51.0 ms for python script); Read scripts from package.json (16.6 against 18.6 ms for jq); Keys missing in de.json (22.5 against 54.0 ms for python script); SQLite: latest sessions (20.5 against 24.3 ms for sqlite3 -readonly); SQLite: tables with row counts (35.5 against 68.7 ms for python script); Change one nested value in a YAML file (26.0 against 53.3 ms for python regex script); Change one nested value in a TOML file (23.4 against 52.2 ms for python regex script); Who is listening on a port? (39.1 against 73.1 ms for netstat -ano | findstr); Free a port (212 against 1,395 ms for PowerShell Stop-Process); Serve a fixture directory (61.6 against 130 ms for node inline server); Screenshot one element: 2 themes × 2 widths (1,119 against 2,063 ms for Python Playwright script); Probe a page: click, text, console errors (806 against 1,310 ms for Python Playwright script). Only bykit complete: Edit files: the benchmark edit tasks.">
</picture>

</details>

### Against other agent tools: RTK and agent-browser

[RTK](https://github.com/rtk-ai/rtk) shrinks the output of common commands;
[agent-browser](https://github.com/vercel-labs/agent-browser) drives a browser for agents. bykit
0.3.0, RTK 1.2.1 and agent-browser 0.45.0 on the same machine as above, Windows 11, bare metal
([full report](bench/results/compare-rivals-0.3.0-windows.md)). "Plain command" is the same
command without a wrapper.

| Task | RTK / agent-browser | Plain command | bykit | bykit against the best other tool |
|---|---|---|---|---|
| Find every use of a function (1,600 hits) | RTK: no complete answer (`rtk grep -rn (excl. node_modules)`: 4,733 tok, 12%) | `rg -n (no wrapper)`: 41,738 tok, 81 ms | `bykit find --all`: 31,557 tok, 55 ms | **−24 % tokens** · **1.5× faster** |
| List the 205 declarations of a 5,498-line file | `rtk read (default)`: 72,301 tok, 30 ms | — | `bykit read --outline --all`: 4,446 tok, 21 ms | **−94 % tokens** · **1.5× faster** |
| Read `scripts` from `package.json` | `rtk json package.json`: 703 tok, 30 ms | — | `bykit json package.json scripts`: 65 tok, 15 ms | **−91 % tokens** · **2.1× faster** |
| What changed? (60 files) | `rtk git status`: 706 tok, 107 ms | `git diff --stat (no wrapper)`: 972 tok, 60 ms | `bykit diff`: 1,068 tok, 96 ms | +51 % tokens · 1.6× slower |
| Test output of an unknown runner (5,000 lines, 3 failures) | RTK: no complete answer (`rtk test`: 134 tok, 14%) | `raw output`: 108,044 tok, 41 ms | `bykit run --`: 759 tok, 91 ms | **−99 % tokens** · 2.3× slower |
| `pytest`, 300 tests, 3 failing | `rtk pytest`: 194 tok, 974 ms | `raw pytest`: 443 tok, 967 ms | `bykit run -- pytest`: 129 tok, 1.0 s | **−34 % tokens** · 1.1× slower |
| `cargo test`, 300 tests, 3 failing | `rtk cargo test`: 218 tok, 190 ms | `raw cargo test`: 3,000 tok, 150 ms | `bykit run -- cargo test`: 140 tok, 226 ms | **−36 % tokens** · 1.5× slower |
| `tsc` on 40 files, 3 errors | `rtk tsc`: 119 tok, 685 ms | `raw tsc`: 85 tok, 625 ms | `bykit run -- tsc`: 129 tok, 697 ms | +52 % tokens · 1.1× slower |
| ESLint on 40 files, 2 errors and 1 warning | `rtk lint eslint`: 115 tok, 473 ms | `raw eslint`: 165 tok, 418 ms | `bykit run -- eslint`: 125 tok, 481 ms | +9 % tokens · 1.1× slower |
| Vitest, 30 files, 3 failing | RTK: no complete answer (`rtk vitest`: 56 tok, 0%) | `raw vitest`: 723 tok, 905 ms | `bykit run -- vitest`: 160 tok, 968 ms | **−78 % tokens** · 1.1× slower |
| jest through `npm test`, 30 files, 3 failing | `rtk npm test`: 550 tok, 2.0 s · fastest `rtk jest`: 3,655 tok, 1.7 s | `raw npm test`: 560 tok, 2.0 s | `bykit run -- npm test`: 167 tok, 2.0 s | **−70 % tokens** · 1.1× slower |
| Screenshot an element, 2 themes × 2 widths | `agent-browser (12 calls)`: 293 tok, 1.3 s · fastest `agent-browser batch (1 call)`: 299 tok, 1.2 s | — | `bykit shot URL (1 call)`: 184 tok, 1.0 s | **−37 % tokens** · **1.2× faster** |
| Open a page, click, read text and console | `agent-browser (6 calls)`: 88 tok, 1.2 s · fastest `agent-browser batch (1 call)`: 89 tok, 1.1 s | — | `bykit page (1 call)`: 90 tok, 771 ms | +2 % tokens · **1.4× faster** |
| Which requests did a page make, which failed? | `agent-browser (4 calls)`: 190 tok, 985 ms · fastest `agent-browser batch (1 call)`: 192 tok, 871 ms | — | `bykit page (1 call)`: 168 tok, 779 ms | **−12 % tokens** · **1.1× faster** |
| Accessibility tree of a page | `agent-browser (4 calls)`: 178 tok, 974 ms · fastest `agent-browser batch (1 call)`: 180 tok, 915 ms | — | `bykit page (1 call)`: 148 tok, 719 ms | **−17 % tokens** · **1.3× faster** |
| Accessibility tree of one form | `agent-browser (4 calls)`: 131 tok, 987 ms · fastest `agent-browser batch (1 call)`: 132 tok, 930 ms | — | `bykit page (1 call)`: 113 tok, 862 ms | **−14 % tokens** · **1.1× faster** |

`rtk git status` names the files but gives no line counts. RTK's capped search and outline
answers were shorter than bykit's but incomplete, so they don't count (12 % of the search hits
with `rtk rg -n`, 0 % of the declarations with `rtk read -m 100`). Plain `rtk read` prints the
whole file. RTK's Vitest answer held none of the required facts. `agent-browser read` is a plain
HTTP fetch: no click and no console. The second table shows single calls on a page that is
already open in both tools.

| Call on a page that is already open | agent-browser | bykit `--session` | Faster |
|---|---:|---:|---|
| get text body | 25 ms | 25 ms | about the same |
| console | 22 ms | 25 ms | agent-browser, 1.1× |
| screenshot #card | 43 ms | 44 ms | about the same |

<details>
<summary>Tokens: bykit, RTK and agent-browser (Windows)</summary>

<!-- rivals-tokens-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/rivals-tokens-windows-dark.svg">
  <img src="assets/rivals-tokens-windows-light.svg" alt="Tokens: bykit, RTK and agent-browser. Windows 11, bare metal. Dot plot on a log scale. Against the best complete answer of any other tool, bykit used fewer tokens in 12 of 16 comparisons, the same number in 0, and more in 4. bykit higher: What changed? (1,068 against 706 tokens for rtk git status); TypeScript: tsc (129 against 85 tokens for raw tsc); ESLint (125 against 115 tokens for rtk lint eslint); Probe a page: click, text, console errors (90 against 88 tokens for agent-browser (6 calls)). bykit lower: Search: every useTranslation (31,557 against 41,738 tokens for rg -n (no wrapper)); Understand a file: its declarations (4,446 against 72,301 tokens for rtk read (default)); Read scripts from package.json (65 against 703 tokens for rtk json package.json); Generic test output, not a known runner (759 against 108,044 tokens for raw output); Real pytest suite (129 against 194 tokens for rtk pytest); Real cargo test suite (140 against 218 tokens for rtk cargo test); Vitest (160 against 723 tokens for raw vitest); jest through npm test (167 against 550 tokens for rtk npm test); Screenshot one element: 2 themes × 2 widths (184 against 293 tokens for agent-browser (12 calls)); Network: page requests and failures (168 against 190 tokens for agent-browser (4 calls)); Accessibility tree of the whole page (148 against 178 tokens for agent-browser (4 calls)); Accessibility tree of one form (113 against 131 tokens for agent-browser (4 calls)).">
</picture>

</details>

<details>
<summary>Time: bykit, RTK and agent-browser (Windows)</summary>

<!-- rivals-time-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/rivals-time-windows-dark.svg">
  <img src="assets/rivals-time-windows-light.svg" alt="Time: bykit, RTK and agent-browser. Windows 11, bare metal. Dot plot on a log scale. Against the best complete answer of any other tool, bykit was faster in 8 of 19 comparisons, about the same (within 5%) in 2, and slower in 9. bykit higher: What changed? (95.9 against 59.6 ms for git diff --stat (no wrapper)); Generic test output, not a known runner (91.4 against 40.6 ms for raw output); Real pytest suite (1,050 against 967 ms for raw pytest); Real cargo test suite (226 against 150 ms for raw cargo test); TypeScript: tsc (697 against 625 ms for raw tsc); ESLint (481 against 418 ms for raw eslint); Vitest (968 against 905 ms for raw vitest); jest through npm test (2,004 against 1,745 ms for rtk jest); console (25.3 against 22.3 ms for agent-browser). Tie: get text body (25.3 against 25.4 ms for agent-browser); screenshot #card (44.2 against 42.9 ms for agent-browser). bykit lower: Search: every useTranslation (54.8 against 80.5 ms for rg -n (no wrapper)); Understand a file: its declarations (20.8 against 30.4 ms for rtk read (default)); Read scripts from package.json (14.5 against 30.2 ms for rtk json package.json); Screenshot one element: 2 themes × 2 widths (1,040 against 1,198 ms for agent-browser batch (1 call)); Probe a page: click, text, console errors (771 against 1,091 ms for agent-browser batch (1 call)); Network: page requests and failures (779 against 871 ms for agent-browser batch (1 call)); Accessibility tree of the whole page (719 against 915 ms for agent-browser batch (1 call)); Accessibility tree of one form (862 against 930 ms for agent-browser batch (1 call)).">
</picture>

</details>

Only bykit has exact multi-file edits, renames, one declaration by name, JSON and locale edits,
read-only SQLite, freeing a port, a fixture server and cropping PNG files (both bykit and
agent-browser can compare screenshots). Only RTK has filters for 100+ tools (kubectl, …), a hook
that rewrites the agent's commands automatically and a token-savings history. Only agent-browser
has recordings, element references for later clicks, mocked requests, HAR files, traces, web
vitals and PDFs. Both fill forms and press keys (bykit since 0.2.5), and both drag, use several
tabs, print the accessibility tree and list network requests (bykit since 0.3.0: `page --drag`,
`--tab`, `--a11y`, `--network`; limits [below](#where-bykit-does-not-win)).

### 0.3.0 against 0.2.5

The two versions ran the same calls in turns, 30 timed runs each. The difference is the new
version's time minus the old one's in each round, as the median of the 30 rounds. It can differ
from the gap between the two medians in the table. A negative number means 0.3.0 is faster; if
its 95 % interval includes 0, there is no clear difference. In all 6 calls, the exit code, the
output and the PNG files were the same in every run. ([Full
report](bench/results/ab-0.3.0-windows.md).)

| Call | 0.2.5 | 0.3.0 | 0.3.0 − 0.2.5, with 95 % interval | Result |
|---|---:|---:|---:|---|
| diff (60 changed files, large workspace) | 104 ms | 87 ms | −15.9 ms (−24.1 to −13.3) | **faster** |
| find useTranslation --all (large workspace) | 51 ms | 48 ms | −2.3 ms (−3.6 to −0.6) | **faster** |
| page URL (cold: one browser per call) | 1.2 s | 674 ms | −478.8 ms (−507.5 to −459.9) | **faster** |
| shot URL (cold: one browser per call) | 1.4 s | 935 ms | −466.9 ms (−501.5 to −405.2) | **faster** |
| page --session, warm, no --click | 30 ms | 30 ms | −1.1 ms (−1.6 to +3.7) | no clear difference |
| page --session, warm, with --click | 93 ms | 91 ms | −0.7 ms (−8.5 to +1.8) | no clear difference |

<details>
<summary>Time per call: old bykit and new bykit (Windows)</summary>

<!-- versions-windows -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/versions-windows-dark.svg">
  <img src="assets/versions-windows-light.svg" alt="Time per call: old bykit and new bykit. Windows 11, bare metal. Dots with ranges, in percent of the old version&#x27;s median. Old is bykit 0.2.5, new is bykit 0.3.0. Of 6 scenarios, new was faster in 4, slower in 0, and had no clear difference in 2 (the 95% interval of the difference includes 0). diff (60 changed files, large workspace): old 104 ms, new 86.8 ms, new − old: −15.9 ms (95% interval −24.1 to −13.3): new faster. find useTranslation --all (large workspace): old 50.5 ms, new 48.3 ms, new − old: −2.3 ms (95% interval −3.6 to −0.6): new faster. page URL (cold: one browser per call): old 1,167 ms, new 674 ms, new − old: −479 ms (95% interval −508 to −460): new faster. shot URL (cold: one browser per call): old 1,406 ms, new 935 ms, new − old: −467 ms (95% interval −502 to −405): new faster. page --session, warm, no --click: old 29.5 ms, new 29.6 ms, new − old: −1.1 ms (95% interval −1.6 to +3.7): no clear difference. page --session, warm, with --click: old 92.7 ms, new 91.1 ms, new − old: −0.7 ms (95% interval −8.5 to +1.8): no clear difference.">
</picture>

</details>

### Linux in Docker

These results come from a Docker container in the WSL2 virtual machine of the same Windows
machine, not from Linux on bare metal. They use the same benchmark scripts and bykit version,
built in the container, with Chromium as the browser. Compare them only with each other, never
with the Windows numbers above.

<details>
<summary>Linux in Docker: charts and tables</summary>

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

Tokens for one task per kind of work, against **the best other tool**: the lowest complete
answer of any command, script, RTK or agent-browser.

<!-- summary-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/summary-linux-dark.svg">
  <img src="assets/summary-linux-light.svg" alt="bykit: fewer tokens in 2 tasks, more in 4. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Bar chart, each task on its own scale from zero. 7 tasks, each against the best other tool. Same in 0, not compared in 1. Search a repo: bykit 31,557 tokens, git grep -n 36,676 tokens, −14% (fewer). Outline a file: bykit 4,446 tokens, rg -n declarations 3,962 tokens, +12% (more). Read JSON values: bykit 65 tokens, jq 64 tokens, +2% (more). Edit files: bykit 672 tokens, no other complete answer. See what changed: bykit 1,068 tokens, rtk git status 706 tokens, +51% (more). Run failing tests: bykit 749 tokens, raw output 108,043 tokens, −99% (fewer). Check a web page: bykit 90 tokens, agent-browser (6 calls) 88 tokens, +2% (more). All tasks, in the detailed charts: bykit used more in 9 of 20 against usual tools, 3 of 16 against agent tools.">
</picture>

Tokens for every measured task from the [table above](#why-what-agents-were-actually-doing),
against **the kind of script agents usually write** (the benchmark's own examples).

<!-- scripts-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/scripts-linux-dark.svg">
  <img src="assets/scripts-linux-light.svg" alt="bykit against agents&#x27; usual scripts: fewer tokens in 7 tasks, more in 4. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Bar chart, each task on its own scale from zero. 12 tasks, each against the best script. Same in 0, not compared in 1. Scripts only: the best other tools are in the summary chart. Edit files: bykit 672 tokens, bykit: 8 of 8, script: 7 of 8 edits correct. Rename across files: bykit 1,468 tokens, python script 66 tokens, +2,124% (more). Take screenshots: bykit 176 tokens, Python Playwright script 143 tokens, +23% (more). Check a web page: bykit 90 tokens, Python Playwright script 186 tokens, −52% (fewer). Read JSON values: bykit 65 tokens, node -e 78 tokens, −17% (fewer). Find missing keys: bykit 186 tokens, node -e 214 tokens, −13% (fewer). Add a locale key: bykit 129 tokens, node -e 149 tokens, −13% (fewer). Query SQLite rows: bykit 143 tokens, python script 195 tokens, −27% (fewer). Count SQLite rows: bykit 23 tokens, python script 80 tokens, −71% (fewer). Serve test files: bykit 39 tokens, node inline server 240 tokens, −84% (fewer). Who uses a port: bykit 74 tokens, lsof -i 71 tokens, +4% (more). Free a port: bykit 93 tokens, lsof -t | xargs kill 18 tokens, +417% (more). Against the best usual tool, script or not, bykit used more in 6 of these 11 and the same in 0. The result changes for: Read JSON values, Query SQLite rows. Not compared: Edit files (no complete script). In the README&#x27;s “Why” table, but not measured: JSON updates (except locales); image crops. The scripts are the benchmark&#x27;s examples, not from the transcripts.">
</picture>

Full reports: [usual tools](bench/results/compare-0.3.0-linux-docker.md), [RTK and
agent-browser](bench/results/compare-rivals-0.3.0-linux-docker.md), [0.2.5 against
0.3.0](bench/results/ab-0.3.0-linux-docker.md).

Reading code and data:

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| Find every use of a function (1,600 hits in 800 files) | `git grep -n`: 36,676 tok, 226 ms · fastest `rg -n`: 38,275 tok, 24 ms | `bykit find --all`: 31,557 tok, 18 ms | **−14 % tokens** · **1.4× faster** |
| List the 205 declarations of a 5,498-line file | `rg -n declarations`: 3,962 tok, 2.4 ms | `bykit read --outline --all`: 4,446 tok, 6.7 ms | +12 % tokens · 2.8× slower |
| Read one method of that file (31 lines) | `grep -n + sed -n (2 calls)`: 607 tok, 4.1 ms | `bykit read --symbol`: 526 tok, 7.3 ms | **−13 % tokens** · 1.8× slower |
| Read `scripts` from `package.json` | `jq`: 64 tok, 2.3 ms · fastest `cat`: 1,336 tok, 2.0 ms | `bykit json`: 65 tok, 2.0 ms | +2 % tokens · about as fast |
| Keys missing in one locale (31 of 3,000) | `node -e`: 214 tok, 26 ms · fastest `python script`: 234 tok, 16 ms | `bykit json --missing-in`: 186 tok, 4.1 ms | **−13 % tokens** · **4.0× faster** |
| Latest 8 rows of a 200,000-row SQLite table | `sqlite3 -readonly`: 139 tok, 2.0 ms | `bykit sql`: 143 tok, 2.1 ms | +3 % tokens · about as fast |
| SQLite tables with row counts | `sqlite3 .tables + count (2 calls)`: 45 tok, 16 ms | `bykit sql (no query)`: 23 tok, 9.6 ms | **−49 % tokens** · **1.7× faster** |

Changing files:

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| 8 edit tasks, one after another | no complete answer · incomplete `python heredoc`: 1,008 tok, 77 ms (7/8 (1 EOL damage)) · incomplete `node script`: 1,568 tok, 193 ms (7/8) · incomplete `native Edit tool (sim)`: 971 tok (7/8) | `bykit edit (raw patch)`: 672 tok, 36 ms | no other complete answer |
| Change one value in a YAML file | `python regex script`: 89 tok, 15 ms · incomplete `python PyYAML script`: 57 tok, 24 ms (values ok; damage: 7/7 comments lost, 14/26 other lines changed) | `bykit json --set`: 19 tok, 4.5 ms | **−79 % tokens** · **3.3× faster** |
| Change one value in a TOML file | `python tomlkit script`: 69 tok, 32 ms · fastest `python regex script`: 91 tok, 16 ms · incomplete `python tomllib + tomli_w script`: 51 tok, 21 ms (values ok; damage: 7/7 comments lost, 13/22 other lines changed) | `bykit json --set`: 21 tok, 4.3 ms | **−70 % tokens** · **3.7× faster** |
| Add one key to 8 locale files (3,000 keys each) | `node -e`: 149 tok, 37 ms · fastest `python script`: 158 tok, 25 ms | `bykit json --set-each`: 129 tok, 15 ms | **−13 % tokens** · **1.7× faster** |
| Rename a name in 800 of 4,000 files | `grep -rl \| xargs sed -i`: 20 tok, 126 ms · fastest `rg -l \| xargs sed -i`: 20 tok, 117 ms | `bykit replace --apply`: 1,468 tok, 408 ms | +7,240 % tokens · 3.5× slower |

Tests and changes:

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| What changed? (60 modified files) | `git diff --stat`: 972 tok, 12 ms | `bykit diff`: 1,068 tok, 18 ms | +10 % tokens · 1.5× slower |
| A failing test run, 5,000 lines, 3 different failures | `raw output`: 108,043 tok, 13 ms · incomplete `\| tail -40`: 884 tok, 15 ms (14%) · incomplete `\| grep -E 'FAIL\|Error'`: 108 tok, 15 ms (86%) | `bykit run --`: 749 tok, 29 ms | **−99 % tokens** · 2.2× slower |
| The same, but all 3 failures have the same message | `raw output`: 108,045 tok, 12 ms · incomplete `\| tail -40`: 884 tok, 13 ms (14%) · incomplete `\| grep -E 'FAIL\|Error'`: 109 tok, 12 ms (86%) | `bykit run --`: 490 tok, 27 ms | **−99.5 % tokens** · 2.3× slower |

Processes and the browser:

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Task | Other tools | bykit | bykit against the best other tool |
|---|---|---|---|
| Who is listening on a port? | `lsof -i`: 71 tok, 6.4 ms | `bykit port`: 74 tok, 7.4 ms | +4 % tokens · 1.1× slower |
| Free a port | `lsof -t \| xargs kill`: 18 tok, 34 ms | `bykit port --kill`: 93 tok, 126 ms | +417 % tokens · 3.7× slower |
| Serve a fixture folder (start to first answer) | `python -m http.server`: 46 tok, 39 ms · fastest `node inline server`: 240 tok, 36 ms | `bykit serve`: 39 tok, 11 ms | **−15 % tokens** · **3.3× faster** |
| Wait until a server answers | `curl loop (0.5 s)`: 31 tok, 1.0 s · fastest `python polling script (0.1 s)`: 56 tok, 754 ms | `bykit wait URL`: 40 tok, 806 ms | +29 % tokens · 1.1× slower |
| Screenshot an element, 2 themes × 2 widths | `Python Playwright script`: 143 tok, 1.4 s | `bykit shot URL`: 176 tok, 496 ms | +23 % tokens · **2.8× faster** |
| Click, read the text, collect console errors | `Python Playwright script`: 186 tok, 766 ms | `bykit page --click --text --console`: 90 tok, 371 ms | **−52 % tokens** · **2.1× faster** |

<details>
<summary>Tokens per task: bykit and the usual tools (Linux in Docker)</summary>

<!-- tokens-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/tokens-linux-dark.svg">
  <img src="assets/tokens-linux-light.svg" alt="Tokens per task: bykit and the usual tools. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Dot plot on a log scale. Against the best complete answer of any other tool, bykit used fewer tokens in 11 of 20 comparisons, the same number in 0, and more in 9. In 1 more task, no other tool gave a complete answer that could be compared. bykit higher: Understand a file: its declarations (4,446 against 3,962 tokens for rg -n declarations); Read scripts from package.json (65 against 64 tokens for jq); SQLite: latest sessions (143 against 139 tokens for sqlite3 -readonly); Rename useTranslation → useT (1,468 against 20 tokens for grep -rl | xargs sed -i); What changed? (1,068 against 972 tokens for git diff --stat); Who is listening on a port? (74 against 71 tokens for lsof -i); Free a port (93 against 18 tokens for lsof -t | xargs kill); Wait until a server answers (40 against 31 tokens for curl loop (0.5 s)); Screenshot one element: 2 themes × 2 widths (176 against 143 tokens for Python Playwright script). bykit lower: Search a repo: every useTranslation (31,557 against 36,676 tokens for git grep -n); Read one method of that file (526 against 607 tokens for grep -n + sed -n (2 calls)); Keys missing in de.json (186 against 214 tokens for node -e); SQLite: tables with row counts (23 against 45 tokens for sqlite3 .tables + count (2 calls)); Change one nested value in a YAML file (19 against 89 tokens for python regex script); Change one nested value in a TOML file (21 against 69 tokens for python tomlkit script); Add one key to every locale file (129 against 149 tokens for node -e); Failing test suite: different failures (749 against 108,043 tokens for raw output); Failing test suite: same message (490 against 108,045 tokens for raw output); Serve a fixture directory (39 against 46 tokens for python -m http.server); Probe a page: click, text, console errors (90 against 186 tokens for Python Playwright script). Only bykit complete: Edit files: the benchmark edit tasks.">
</picture>

</details>

<details>
<summary>Time per task: bykit and the usual tools (Linux in Docker)</summary>

<!-- time-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/time-linux-dark.svg">
  <img src="assets/time-linux-light.svg" alt="Time per task: bykit and the usual tools. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Dot plot on a log scale. Against the best complete answer of any other tool, bykit was faster in 9 of 20 comparisons, about the same (within 5%) in 2, and slower in 9. In 1 more task, no other tool gave a complete answer that could be compared. bykit higher: Understand a file: its declarations (6.7 against 2.4 ms for rg -n declarations); Read one method of that file (7.3 against 4.1 ms for grep -n + sed -n (2 calls)); Rename useTranslation → useT (408 against 117 ms for rg -l | xargs sed -i); What changed? (18.0 against 11.9 ms for git diff --stat); Failing test suite: different failures (29.4 against 13.2 ms for raw output); Failing test suite: same message (27.1 against 12.0 ms for raw output); Who is listening on a port? (7.4 against 6.4 ms for lsof -i); Free a port (126 against 34.3 ms for lsof -t | xargs kill); Wait until a server answers (806 against 754 ms for python polling script (0.1 s)). Tie: Read scripts from package.json (2.0 against 2.0 ms for cat); SQLite: latest sessions (2.1 against 2.0 ms for sqlite3 -readonly). bykit lower: Search a repo: every useTranslation (17.6 against 24.2 ms for rg -n); Keys missing in de.json (4.1 against 16.3 ms for python script); SQLite: tables with row counts (9.6 against 16.3 ms for sqlite3 .tables + count (2 calls)); Change one nested value in a YAML file (4.5 against 15.0 ms for python regex script); Change one nested value in a TOML file (4.3 against 15.9 ms for python regex script); Add one key to every locale file (15.0 against 25.5 ms for python script); Serve a fixture directory (11.0 against 35.9 ms for node inline server); Screenshot one element: 2 themes × 2 widths (496 against 1,390 ms for Python Playwright script); Probe a page: click, text, console errors (371 against 766 ms for Python Playwright script). Only bykit complete: Edit files: the benchmark edit tasks.">
</picture>

</details>

RTK and agent-browser:

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Task | RTK / agent-browser | Plain command | bykit | bykit against the best other tool |
|---|---|---|---|---|
| Find every use of a function (1,600 hits) | RTK: no complete answer (`rtk rg -n`: 4,728 tok, 12%) | `rg -n (no wrapper)`: 38,276 tok, 22 ms | `bykit find --all`: 31,557 tok, 17 ms | **−18 % tokens** · **1.3× faster** |
| List the 205 declarations of a 5,498-line file | `rtk read (default)`: 72,301 tok, 8.7 ms | — | `bykit read --outline --all`: 4,446 tok, 6.0 ms | **−94 % tokens** · **1.4× faster** |
| Read `scripts` from `package.json` | `rtk json package.json`: 703 tok, 8.6 ms | — | `bykit json package.json scripts`: 65 tok, 1.9 ms | **−91 % tokens** · **4.6× faster** |
| What changed? (60 files) | `rtk git status`: 706 tok, 29 ms | `git diff --stat (no wrapper)`: 972 tok, 8.8 ms | `bykit diff`: 1,068 tok, 13 ms | +51 % tokens · 1.5× slower |
| Test output of an unknown runner (5,000 lines, 3 failures) | RTK: no complete answer (`rtk summary`: 128 tok, 57%) | `raw output`: 108,043 tok, 11 ms | `bykit run --`: 747 tok, 24 ms | **−99 % tokens** · 2.1× slower |
| `pytest`, 300 tests, 3 failing | `rtk pytest`: 194 tok, 371 ms | `raw pytest`: 393 tok, 373 ms | `bykit run -- pytest`: 117 tok, 355 ms | **−40 % tokens** · about as fast |
| `cargo test`, 300 tests, 3 failing | `rtk cargo test`: 218 tok, 66 ms | `raw cargo test`: 2,996 tok, 45 ms | `bykit run -- cargo test`: 130 tok, 74 ms | **−40 % tokens** · 1.6× slower |
| `tsc` on 40 files, 3 errors | `rtk tsc`: 119 tok, 851 ms | `raw tsc`: 82 tok, 826 ms | `bykit run -- tsc`: 117 tok, 876 ms | +43 % tokens · 1.1× slower |
| ESLint on 40 files, 2 errors and 1 warning | `rtk lint eslint`: 116 tok, 197 ms | `raw eslint`: 126 tok, 192 ms | `bykit run -- eslint`: 110 tok, 213 ms | **−5 % tokens** · 1.1× slower |
| Vitest, 30 files, 3 failing | RTK: no complete answer (`rtk vitest`: 46 tok, 0%) | `raw vitest`: 713 tok, 564 ms | `bykit run -- vitest`: 148 tok, 565 ms | **−79 % tokens** · about as fast |
| jest through `npm test`, 30 files, 3 failing | `rtk npm test`: 555 tok, 1.1 s · fastest `rtk jest`: 1,309 tok, 978 ms | `raw npm test`: 565 tok, 1.0 s | `bykit run -- npm test`: 155 tok, 1.1 s | **−72 % tokens** · 1.1× slower |
| Screenshot an element, 2 themes × 2 widths | `agent-browser (12 calls)`: 253 tok, 1.1 s · fastest `agent-browser batch (1 call)`: 259 tok, 699 ms | — | `bykit shot URL (1 call)`: 174 tok, 645 ms | **−31 % tokens** · **1.1× faster** |
| Open a page, click, read text and console | `agent-browser (6 calls)`: 88 tok, 810 ms · fastest `agent-browser batch (1 call)`: 89 tok, 580 ms | — | `bykit page (1 call)`: 90 tok, 394 ms | +2 % tokens · **1.5× faster** |
| Which requests did a page make, which failed? | `agent-browser batch (1 call)`: 188 tok, 547 ms | — | `bykit page (1 call)`: 168 tok, 369 ms | **−11 % tokens** · **1.5× faster** |
| Accessibility tree of a page | `agent-browser (4 calls)`: 178 tok, 653 ms · fastest `agent-browser batch (1 call)`: 180 tok, 557 ms | — | `bykit page (1 call)`: 148 tok, 365 ms | **−17 % tokens** · **1.5× faster** |
| Accessibility tree of one form | `agent-browser (4 calls)`: 131 tok, 660 ms · fastest `agent-browser batch (1 call)`: 132 tok, 550 ms | — | `bykit page (1 call)`: 113 tok, 331 ms | **−14 % tokens** · **1.7× faster** |

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Call on a page that is already open | agent-browser | bykit `--session` | Faster |
|---|---:|---:|---|
| get text body | 37 ms | 14 ms | bykit, 2.7× |
| console | 32 ms | 14 ms | bykit, 2.2× |
| screenshot #card | 68 ms | 51 ms | bykit, 1.3× |

<details>
<summary>Tokens: bykit, RTK and agent-browser (Linux in Docker)</summary>

<!-- rivals-tokens-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/rivals-tokens-linux-dark.svg">
  <img src="assets/rivals-tokens-linux-light.svg" alt="Tokens: bykit, RTK and agent-browser. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Dot plot on a log scale. Against the best complete answer of any other tool, bykit used fewer tokens in 13 of 16 comparisons, the same number in 0, and more in 3. bykit higher: What changed? (1,068 against 706 tokens for rtk git status); TypeScript: tsc (117 against 82 tokens for raw tsc); Probe a page: click, text, console errors (90 against 88 tokens for agent-browser (6 calls)). bykit lower: Search: every useTranslation (31,557 against 38,276 tokens for rg -n (no wrapper)); Understand a file: its declarations (4,446 against 72,301 tokens for rtk read (default)); Read scripts from package.json (65 against 703 tokens for rtk json package.json); Generic test output, not a known runner (747 against 108,043 tokens for raw output); Real pytest suite (117 against 194 tokens for rtk pytest); Real cargo test suite (130 against 218 tokens for rtk cargo test); ESLint (110 against 116 tokens for rtk lint eslint); Vitest (148 against 713 tokens for raw vitest); jest through npm test (155 against 555 tokens for rtk npm test); Screenshot one element: 2 themes × 2 widths (174 against 253 tokens for agent-browser (12 calls)); Network: page requests and failures (168 against 188 tokens for agent-browser batch (1 call)); Accessibility tree of the whole page (148 against 178 tokens for agent-browser (4 calls)); Accessibility tree of one form (113 against 131 tokens for agent-browser (4 calls)).">
</picture>

</details>

<details>
<summary>Time: bykit, RTK and agent-browser (Linux in Docker)</summary>

<!-- rivals-time-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/rivals-time-linux-dark.svg">
  <img src="assets/rivals-time-linux-light.svg" alt="Time: bykit, RTK and agent-browser. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Dot plot on a log scale. Against the best complete answer of any other tool, bykit was faster in 11 of 19 comparisons, about the same (within 5%) in 2, and slower in 6. bykit higher: What changed? (13.4 against 8.8 ms for git diff --stat (no wrapper)); Generic test output, not a known runner (24.0 against 11.5 ms for raw output); Real cargo test suite (73.9 against 44.8 ms for raw cargo test); TypeScript: tsc (876 against 826 ms for raw tsc); ESLint (213 against 192 ms for raw eslint); jest through npm test (1,088 against 978 ms for rtk jest). Tie: Real pytest suite (355 against 371 ms for rtk pytest); Vitest (565 against 564 ms for raw vitest). bykit lower: Search: every useTranslation (16.9 against 22.5 ms for rg -n (no wrapper)); Understand a file: its declarations (6.0 against 8.7 ms for rtk read (default)); Read scripts from package.json (1.9 against 8.6 ms for rtk json package.json); Screenshot one element: 2 themes × 2 widths (645 against 699 ms for agent-browser batch (1 call)); Probe a page: click, text, console errors (394 against 580 ms for agent-browser batch (1 call)); Network: page requests and failures (369 against 547 ms for agent-browser batch (1 call)); Accessibility tree of the whole page (365 against 557 ms for agent-browser batch (1 call)); Accessibility tree of one form (331 against 550 ms for agent-browser batch (1 call)); get text body (13.8 against 37.4 ms for agent-browser); console (14.5 against 32.1 ms for agent-browser); screenshot #card (50.7 against 68.4 ms for agent-browser).">
</picture>

</details>

0.3.0 against 0.2.5:

In all 6 calls, the exit code, the output and the PNG files were the same in every run.

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Call | 0.2.5 | 0.3.0 | 0.3.0 − 0.2.5, with 95 % interval | Result |
|---|---:|---:|---:|---|
| diff (60 changed files, large workspace) | 13 ms | 18 ms | +1.0 ms (−0.0 to +4.8) | no clear difference |
| find useTranslation --all (large workspace) | 17 ms | 18 ms | +1.1 ms (−0.2 to +2.0) | no clear difference |
| page URL (cold: one browser per call) | 332 ms | 332 ms | −6.3 ms (−16.7 to +4.9) | no clear difference |
| shot URL (cold: one browser per call) | 385 ms | 379 ms | −6.5 ms (−14.3 to +11.7) | no clear difference |
| page --session, warm, no --click | 13 ms | 13 ms | +0.2 ms (−0.9 to +1.0) | no clear difference |
| page --session, warm, with --click | 71 ms | 71 ms | −0.0 ms (−1.0 to +1.0) | no clear difference |

<details>
<summary>Time per call: old bykit and new bykit (Linux in Docker)</summary>

<!-- versions-linux -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/versions-linux-dark.svg">
  <img src="assets/versions-linux-light.svg" alt="Time per call: old bykit and new bykit. Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows. Dots with ranges, in percent of the old version&#x27;s median. Old is bykit 0.2.5, new is bykit 0.3.0. Of 6 scenarios, new was faster in 0, slower in 0, and had no clear difference in 6 (the 95% interval of the difference includes 0). diff (60 changed files, large workspace): old 13.3 ms, new 18.0 ms, new − old: +1.0 ms (95% interval −0.034 to +4.8): no clear difference. find useTranslation --all (large workspace): old 16.8 ms, new 17.5 ms, new − old: +1.1 ms (95% interval −0.2 to +2.0): no clear difference. page URL (cold: one browser per call): old 332 ms, new 332 ms, new − old: −6.3 ms (95% interval −16.7 to +4.9): no clear difference. shot URL (cold: one browser per call): old 385 ms, new 379 ms, new − old: −6.5 ms (95% interval −14.3 to +11.7): no clear difference. page --session, warm, no --click: old 13.0 ms, new 13.0 ms, new − old: +0.2 ms (95% interval −0.9 to +1.0): no clear difference. page --session, warm, with --click: old 71.1 ms, new 71.2 ms, new − old: −0.0025 ms (95% interval −1.0 to +1.0): no clear difference.">
</picture>

</details>

Where bykit does not win on Linux in Docker (the same rule as [for
Windows](#where-bykit-does-not-win)):

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Against the usual tools | More tokens | Slower (by more than 5 %) |
|---|---|---|
| List the 205 declarations of a 5,498-line file | 4,446 against 3,962 (`rg -n declarations`), +12 % | 6.7 ms against 2.4 ms (`rg -n declarations`), 2.8× slower |
| Read one method of that file (31 lines) | — | 7.3 ms against 4.1 ms (`grep -n + sed -n (2 calls)`), 1.8× slower |
| Read `scripts` from `package.json` | 65 against 64 (`jq`), +2 % | — |
| Latest 8 rows of a 200,000-row SQLite table | 143 against 139 (`sqlite3 -readonly`), +3 % | — |
| Rename a name in 800 of 4,000 files | 1,468 against 20 (`grep -rl \| xargs sed -i`), +7,240 % | 408 ms against 117 ms (`rg -l \| xargs sed -i`), 3.5× slower |
| What changed? (60 modified files) | 1,068 against 972 (`git diff --stat`), +10 % | 18 ms against 12 ms (`git diff --stat`), 1.5× slower |
| A failing test run, 5,000 lines, 3 different failures | — | 29 ms against 13 ms (`raw output`), 2.2× slower |
| The same, but all 3 failures have the same message | — | 27 ms against 12 ms (`raw output`), 2.3× slower |
| Who is listening on a port? | 74 against 71 (`lsof -i`), +4 % | 7.4 ms against 6.4 ms (`lsof -i`), 1.1× slower |
| Free a port | 93 against 18 (`lsof -t \| xargs kill`), +417 % | 126 ms against 34 ms (`lsof -t \| xargs kill`), 3.7× slower |
| Wait until a server answers | 40 against 31 (`curl loop (0.5 s)`), +29 % | 806 ms against 754 ms (`python polling script (0.1 s)`), 1.1× slower |
| Screenshot an element, 2 themes × 2 widths | 176 against 143 (`Python Playwright script`), +23 % | — |

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within
this table only, never with the Windows rows.**

| Against RTK, agent-browser and the plain commands | More tokens | Slower (by more than 5 %) |
|---|---|---|
| What changed? (60 files) | 1,068 against 706 (`rtk git status`), +51 % | 13 ms against 8.8 ms (`git diff --stat (no wrapper)`), 1.5× slower |
| Test output of an unknown runner (5,000 lines, 3 failures) | — | 24 ms against 11 ms (`raw output`), 2.1× slower |
| `cargo test`, 300 tests, 3 failing | — | 74 ms against 45 ms (`raw cargo test`), 1.6× slower |
| `tsc` on 40 files, 3 errors | 117 against 82 (`raw tsc`), +43 % | 876 ms against 826 ms (`raw tsc`), 1.1× slower |
| ESLint on 40 files, 2 errors and 1 warning | — | 213 ms against 192 ms (`raw eslint`), 1.1× slower |
| jest through `npm test`, 30 files, 3 failing | — | 1.1 s against 978 ms (`rtk jest`), 1.1× slower |
| Open a page, click, read text and console | 90 against 88 (`agent-browser (6 calls)`), +2 % | — |

</details>

### macOS

macOS was not measured. There is a benchmark workflow that can be started by hand
([bench.yml](.github/workflows/bench.yml)), but it has never been run, so none of these
benchmark results apply to macOS.

### On a real repository

Measured with **bykit 0.2.3** on the transcripts described
[above](#why-what-agents-were-actually-doing) (real files and real edits), and **not measured
again for 0.3.0**. Do not compare these numbers with the tables above.

| Scenario | Usual way | bykit | Change |
|---|---:|---:|---:|
| 43 real edits replayed from transcripts | Python heredoc | raw patch | **−20 %**, cheaper on all 43; 0 line-ending damage against 31 |
| | native Edit tool (simulated) | raw patch | −36 % |
| Understand a 5,000-line file | `cat` 46,656 | `read --outline` 979 | **−98 %** (whether that outline was paged was not recorded) |
| Read one method of it | `grep` + `sed` 296 | `read --symbol` 133 | −55 % |
| Rename across files | Python 159 | `replace --apply` 93 | −42 % |
| Add a key to 8 locale files | Python 122 | `json --set-each` 94 | −23 %, byte-identical files |
| Screenshot one element, 2 themes × 2 widths | Playwright script 530 written | `shot URL` 58 written | **9× less to write** |
| Free a port | about 85 (PowerShell one-liner) | `port N --kill` 8 | −90 % |
| Fixture server (32 real scripts) | median 702 | `serve DIR` about 10 | −98 % |
| 211 real page-probe scripts | 106,266 | `page` about 39,800 | about −63 %, an upper-bound estimate |

### Where bykit does not win

Windows 11, every task where bykit used more tokens than the best other complete answer, or was
more than 5 % slower. The same task can be in both tables, because the two reports have
different opponents. The Linux ones are [in that section](#linux-in-docker).

| Against the usual tools | More tokens | Slower (by more than 5 %) |
|---|---|---|
| List the 205 declarations of a 5,498-line file | 4,446 against 3,962 (`rg -n declarations`), +12 % | 26 ms against 21 ms (`rg -n declarations`), 1.2× slower |
| Latest 8 rows of a 200,000-row SQLite table | 143 against 140 (`sqlite3 -readonly`), +2 % | — |
| Add one key to 8 locale files (3,000 keys each) | — | 96 ms against 73 ms (`node -e`), 1.3× slower |
| Rename a name in 800 of 4,000 files | 1,468 against 20 (`grep -rl \| xargs sed -i`), +7,240 % | 1.8 s against 639 ms (`python script`), 2.9× slower |
| What changed? (60 modified files) | 1,068 against 972 (`git diff --stat`), +10 % | 102 ms against 69 ms (`git diff --stat`), 1.5× slower |
| A failing test run, 5,000 lines, 3 different failures | — | 101 ms against 43 ms (`raw output`), 2.4× slower |
| The same, but all 3 failures have the same message | — | 99 ms against 42 ms (`raw output`), 2.3× slower |
| Serve a fixture folder (start to first answer) | 50 against 46 (`python -m http.server`), +9 % | — |
| Wait until a server answers | 40 against 31 (`curl loop (0.5 s)`), +29 % | 1.1 s against 869 ms (`curl loop (0.1 s)`), 1.3× slower |
| Screenshot an element, 2 themes × 2 widths | 187 against 144 (`Python Playwright script`), +30 % | — |

| Against RTK, agent-browser and the plain commands | More tokens | Slower (by more than 5 %) |
|---|---|---|
| What changed? (60 files) | 1,068 against 706 (`rtk git status`), +51 % | 96 ms against 60 ms (`git diff --stat (no wrapper)`), 1.6× slower |
| Test output of an unknown runner (5,000 lines, 3 failures) | — | 91 ms against 41 ms (`raw output`), 2.3× slower |
| `pytest`, 300 tests, 3 failing | — | 1.0 s against 967 ms (`raw pytest`), 1.1× slower |
| `cargo test`, 300 tests, 3 failing | — | 226 ms against 150 ms (`raw cargo test`), 1.5× slower |
| `tsc` on 40 files, 3 errors | 129 against 85 (`raw tsc`), +52 % | 697 ms against 625 ms (`raw tsc`), 1.1× slower |
| ESLint on 40 files, 2 errors and 1 warning | 125 against 115 (`rtk lint eslint`), +9 % | 481 ms against 418 ms (`raw eslint`), 1.1× slower |
| Vitest, 30 files, 3 failing | — | 968 ms against 905 ms (`raw vitest`), 1.1× slower |
| jest through `npm test`, 30 files, 3 failing | — | 2.0 s against 1.7 s (`rtk jest`), 1.1× slower |
| Open a page, click, read text and console | 90 against 88 (`agent-browser (6 calls)`), +2 % | — |
| console (page already open) | — | 25 ms against 22 ms (`agent-browser`), 1.1× slower |

What is known about the reasons (from the outputs, the notes in the reports and the source code;
where a reason is missing, it is not known):

- **`replace` lists every changed file.** The working `sed` pipelines and the Python script
  print nothing, so they don't show what changed. bykit also does more work per file: it writes
  every new file to disk with an undo copy before it renames any of them into place, while the
  Python script writes over each file. How much of the extra time this explains was not
  measured.
- **`read --outline` also lists the fields of interfaces**, which the `rg` and `grep` patterns
  leave out.
- **`diff` shows more than `git diff --stat`:** full paths (`--stat` can shorten them), added
  and removed lines separately, and the number of untracked files. It runs two git commands at
  the same time, the status and a line count. In the comparison of the two bykit versions, these
  two alone took 64 ms, `git diff --stat` 57 ms and all of `bykit diff` 87 ms.
- **`run` keeps the full log on disk**, the plain command doesn't. Its last lines (summary, log
  path, exit code) also make it longer than plain `tsc`, which prints no total, and on Windows
  longer than RTK's `tsc`.
- **On Windows, RTK's ESLint answer is shorter because it leaves out more.** It names the files,
  rules and counts, but not the line or the message of a problem. The benchmark doesn't require
  those; bykit prints both.
- **`sql` prints the column names and the number of rows**, `sqlite3` only the rows.
- **`shot` reports every file and element box:** 145 tokens to read, where the Playwright script
  prints 5. bykit's command is shorter (42 tokens against 139), but not by as much.
- **`wait` says what answered.** The loops print nothing, and they never stop if the server
  doesn't start. Why it was slower than the fastest loop, which pauses for 0.1 s, is not known:
  bykit also tries every 100 ms.
- **On Linux, `port` also prints the whole command line of the process**, on Windows only its
  name. `port --kill` reports what it stopped; `lsof … | xargs kill` prints nothing.
- **`run` adds time:** 51 to 259 ms on Windows, in all seven test, type-check and lint runs of
  the RTK comparison. On Linux in Docker, it was slower in five of those seven and about as fast
  for `pytest` and Vitest. How much of it comes from starting the wrapper, reading the output or
  writing the log was not measured.
- **`rtk git status` is shorter than `diff`** because it has no line counts.
- **The page check** is 65 tokens to read against 52 for agent-browser's six calls; bykit's
  single command is shorter (25 against 36), but not by as much.

Limits that no benchmark row shows:

- **RTK covers many more tools.** bykit summarizes `pytest`, `cargo test`, `tsc`, ESLint,
  Vitest, jest and `go test` (also through npm, pnpm and yarn v1 scripts), `npm install` and
  plain `docker build` output; for other runners and CLIs (ruff, mypy, kubectl, …) RTK's own
  filters can print less than bykit's general error selection. RTK also rewrites the agent's
  commands automatically through a hook; bykit relies on the guidance `bykit init` writes.
- **`page` has limits.** There are no recordings. `--a11y` does not show iframe contents,
  `--network` does not cover workers' own requests or the insides of cross-site iframes, and
  `--drag` does not support long-press drags. `--click` is a scripted click, so Chrome can block
  a popup it opens; `--real-click` and `--press Enter` are real input. A dialog that opens
  between two session calls is not answered.
- **Every browser start costs time.** Each `shot` call, and each `page` call without
  `--session`, starts a browser: 1.1 s for four screenshots and 806 ms for a page check in these
  Windows runs.
- **Paging costs a call.** `find` page 1 and `read --outline` page 1 are summaries: for 1,600
  hits page 1 holds 4 % of them, for 205 declarations 18 %. `--page 2` or `--all` gets the rest.
  This keeps long answers out of the context (31,557 tokens for all 1,600 hits), but it is one
  more call when the agent needs everything. In earlier usage logs that extra call was rare: 24
  of 7,765 `read` and `find` calls asked for page 2 or later (not counted again for 0.3.0).
- **Little gain over a good built-in edit tool.** For an agent whose own edit tool is already
  efficient (Claude Code), `bykit edit` saves little per edit; the win is ending script-based
  edits and their failures.
- **Estimates.** The page-probe figure on the real repository keeps each script's `evaluate`
  body and drops only the boilerplate, so it is an upper bound; scripts with loops or several
  evaluates save less.
- **Not measured:** macOS, and Linux outside Docker. The Windows results come from one machine.

### Run the benchmarks yourself

```sh
cargo build --release
python bench/run.py --bykit target/release/bykit      # tokens on small fixtures
python bench/compare.py                               # speed and tokens against the usual tools
python bench/compare_rivals.py --rtk PATH/rtk --agent-browser PATH/agent-browser
```

Inputs are generated in a temp folder and removed afterwards; nothing is downloaded.
Details and options: [bench/README.md](bench/README.md). Results of the runs above:
[bench/results/](bench/results/README.md).

## Install

**Prebuilt binary.** Each [release](https://github.com/bahadryalcn/bykit/releases) has
`bykit-vX.Y.Z-<target>.tar.gz` (macOS Apple Silicon `aarch64-apple-darwin`, macOS Intel
`x86_64-apple-darwin`, Linux `x86_64-unknown-linux-gnu`) or `.zip` (Windows
`x86_64-pc-windows-msvc`) and a `SHA256SUMS` file. Check the archive with
`sha256sum -c SHA256SUMS --ignore-missing` (macOS: `shasum -a 256 -c SHA256SUMS --ignore-missing`), unpack it and
put `bykit` (`bykit.exe`) on your `PATH`.

**From source.** bykit builds with a recent stable Rust (1.88 or newer) on macOS (Apple
Silicon and Intel), Linux and Windows. SQLite is bundled, so nothing else is needed.

1. Install Rust if `cargo --version` fails:
   - macOS / Linux: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`,
     then open a new terminal. On macOS, `xcode-select --install` provides the C
     compiler if it is missing.
   - Windows: install from <https://rustup.rs> (MSVC build tools).
2. Install bykit:

   ```sh
   cargo install --git https://github.com/bahadryalcn/bykit --locked
   ```

   The binary lands in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows), which
   rustup puts on `PATH`. Check with `bykit --version`.
3. Update later by running the same command with `--force`.

From a checkout: `cargo install --path . --locked`, or `cargo build --release` for
`target/release/bykit` (`bykit.exe` on Windows). MSVC builds statically link the C
runtime.

Run `bykit init` in a repository to add a starter `bykit.json` and the agent guidance
block to existing `AGENTS.md` / `CLAUDE.md`.

[skills/bykit](skills/bykit/SKILL.md) is a short skill that tells agents which command fits,
how patches look and how to fix common errors. To use it in every project, copy that folder
to the skill folder of your agent, for example `~/.claude/skills/` for Claude Code.
`bykit --help` has the same guide to the commands.

`page` and `shot URL` use an installed Edge, Chrome or Chromium (set `BYKIT_BROWSER`
for another one); nothing is downloaded.

## Commands at a glance

| Group | Command | What it is for |
|---|---|---|
| Change files | `edit` | Exact edits from a raw patch or JSON plan; all or nothing, every failure listed at once with the closest line |
| | `replace` | Literal or regex rename across files; dry run unless `--apply` |
| | `mv` | Move a file or directory without ever overwriting; `--refs` lists text that still mentions the old path |
| Read and search | `read` | Whole file if small; else outline, a line range, or one declaration by `Class.method` |
| | `find` | Ignore-aware search, paged, with a per-directory summary |
| | `diff` | One row per changed file, or one file's unified diff |
| Data | `json` | Query and edit JSON/JSONC/YAML/TOML; YAML/TOML edits keep comments and layout; locale comparisons |
| | `sql` | Read-only SQLite queries; tables with row counts |
| Browser and images | `shot` | Inspect, compare and crop PNGs, or capture a URL in several themes and sizes |
| | `page` | A live page's text, HTML, script result, console, accessibility tree and network requests, after clicks, fills, key presses and drags; `--session` keeps the page and its tabs open between calls |
| | `serve` | Static server for fixtures on 127.0.0.1 |
| Processes | `run` / `check` | Run a command with a deadline; show errors, keep the full log |
| | `port` | Who listens on a port; `--kill` frees it |
| | `wait` | Wait for a port, URL or file before the next step, instead of `sleep` |
| Decisions | `ask` | Check a typed question, send it to your own program and print its JSON answer |
| Setup | `init`, `stats` | Starter config and agent instructions; local usage and failure statistics |

Output is always bounded: results page by `--budget` (`--page N`, `--all`), and
`run`/`check` print only the error lines and keep the full log on disk. Exit codes: 0
success, 1 operation failure, 2 invalid input.

## Commands

### edit

*Replaces:* Python/Node heredocs that read a file, assert the old text, replace it and
write it back. Unlike those, a failed edit writes nothing, reports every failing edit
with the closest matching line, and keeps LF/CRLF, BOM and encoding.

Pass a raw patch (cheapest: no JSON escaping, unchanged context written once) or a
JSON plan, on stdin or with `--file`. Input starting with `{` is a JSON plan,
anything else a patch:

Framed patches use `*** Begin Patch`, `*** Add File: PATH` with `+`-prefixed
content or `*** Update File: PATH` with exact hunks, and `*** End Patch`.
Deletes, moves and `*** End of File` report an unsupported directive.

```
*** src/a.ts
 context line (leading space)
-removed line
+added line
@@
 another hunk in the same file
*** append src/a.ts
text added at the end of the file (a bare `+` hunk line is a blank added line;
a leading `@@` or `@@ -8,3 +8,3 @@` before a first hunk is ignored)
*** create src/new.ts
whole file content verbatim until the next *** line or end
```

A fragment block replaces exact text, like JSON `old`/`new`; it may start or end
mid-line and may be mixed with line hunks in the same file section:

```
*** src/a.ts
@@ old
itemList
@@ new
entries
@@ end
```

The text is the lines between the markers joined with `\n`, with no trailing
newline (an empty line before the marker adds one). It must match exactly once;
`@@ old all` replaces every match. Inside a fragment only the exact lines `@@ new`
and `@@ end` are markers, and an `@@ old` after `@@ new` starts the next fragment;
other `@@` and `***` lines are plain text. Empty `old` and a missing final `@@ end`
are rejected.

A hunk's old text is its context and `-` lines, its new text its context and `+`
lines. That block of whole lines must occur exactly once in the file (add context
to make it unique; at least one context or `-` line is required). A completely
empty line inside a hunk is a blank context line; a line that itself starts with
`-`, `+` or `***` is written `-…`, `+…`, ` …` with the prefix first. `create`
content runs to the next `*** ` line or the end. Every hunk and create is one
"edit N" in the all-errors-at-once report; malformed lines are rejected with their
line number. All other rules below (all-or-nothing, encoding, formatters) apply.

JSON plan:

```json
{"edits":[
  {"path":"src/a.ts","old":"exact text","new":"replacement"},
  {"path":"src/a.ts","old":"x","new":"y","all":true},
  {"path":"src/new.ts","create":"whole file content\n"}
]}
```

Anchors must match exactly once (overlapping matches count: `aa` matches `aaa` twice),
or at least once with `all`. If `old` is missing but `new` (10 or more characters besides
whitespace) is in the file exactly once, the error says at which line. Edits to the same
file run in plan order. CRLF and LF count as the same in files and anchors. In a file
with both, every untouched line keeps its own ending, and a new line takes that of the
line it replaces or of the line above. A `\r` outside a CRLF is text and stays in
untouched lines, also the first one of `\r\r\n`.
Empty anchors and ambiguous/missing matches fail with exit 2.
`create` requires a nonexistent file unless `overwrite: true`. It makes missing parent
directories, and never replaces a file that another process creates meanwhile. All edits
validate before any write, then outputs and rollback copies are staged in each
destination directory. Write failures restore earlier files and remove the new files and
empty directories of that call, but not a directory that replaced one of them. If a new
directory is replaced before its file is written, also by a link, the call fails. Bykit
works with paths, so it cannot rule out every change by another program between a check
and the write.
Each file prints `path  +A -R lines` using a line diff.

Configured formatters receive matching touched files as separate arguments after
the configured command, with an empty stdin. Formatter output is captured; failure exits 1
and reports that edits were written. Original encoding and newline style are restored after
formatting, even when the formatter exits unsuccessfully.

### replace

*Replaces:* rename scripts over many files.

```sh
bykit replace old new src '*.md'
bykit replace 'foo(\d+)' 'bar${1}' src --regex --apply --max 100
```

Literal by default; regex mode supports capture replacements. Default is a dry
run: match/file counts and first three matches per file. Only `--apply` writes, and
it prints one `path: count` line per file;
more than `--max` matches (default 2000) refuses the entire operation. Paths and
globs respect ignore rules. Binary and unsupported-encoding files are skipped. Broken
ignore rules at or below a path are skipped with a note. If a file with a match is in or
below the folder of such a rule, `--apply` writes nothing and exits 1.

### mv

*Replaces:* `mv`/`Move-Item` followed by a search for the old path.

```sh
bykit mv src/old.ts src/new/name.ts          # creates src/new
bykit mv src/old.ts src/new.ts --refs        # also lists text that still mentions the old path
bykit mv src/old.ts src/new.ts --refs --page 2   # only lists; never moves again
```

Moves one file or directory, creates missing parent folders and never overwrites: an
existing destination exits 1, and the rename itself refuses to replace anything. A rename
that changes only letter case works. Across drives only regular files move: they are copied,
compared byte by byte and only then deleted at the source; ownership, ACLs, extended
attributes and alternate data streams are not kept. Git's index is untouched.

`--refs` searches the current directory for the old path and for quoted paths ending in the
file's name, as imports do. It is a text search with `find`'s ignore rules and deadline, so
it can miss or over-report references. Nothing is rewritten. If it skipped broken ignore
rules, it says so.

### find

*Replaces:* `grep -rn`/`rg` runs whose output fills the context.

```sh
bykit find 'TODO|FIXME' src --glob '*.rs'
bykit find needle . -i --type rust --count
bykit find 'literal[' . -F --files
bykit find needle . --glob '!*.lock'
bykit find needle src -C 3                   # with 3 lines around each match (at most 20)
```

Regex by default (`--regex` explicitly selects it); `-F`/`--literal` selects
literal matching. Gitignore-aware, including outside Git repositories. Hidden files
and directories are searched too, except `.git`; explicit files can be searched.
Results are sorted/grouped by path with 1-based line numbers; text clips at 200
Unicode characters. `--files` lists files, `--count` prints matching-line counts
per file. `--glob` and `--type` can repeat. No matches prints `no matches` and exits 1.
`-C N` shows the lines around a match as `  41- text`, with `  --` between separate groups
(`-B N`: only before it, `-A N`: only after it); totals count only matches. If only some of
the given paths do not exist, the others are searched, the first line names the missing
ones, and the call exits 2. `$` also matches before CRLF line ends. The search is line by
line, so a pattern that needs a line break (`a\nb`, `[\n]`, `(?m)a$\s^b`, `a\b\n?b`) exits 2. Invalid
UTF-8 is shown as `�`.

Files that cannot be read, directories that cannot be listed and broken ignore rules
are skipped, never silently: the footer of every page (with `--all`,
a line above the results) gives their number and one example with its reason, and
`--json` has `partial: true`. `replace` instead stops, before it writes anything, at the
first directory it cannot list, file it cannot read or broken rule above a root.

Parallel ignore-aware enumeration, sorted batches of 64 files, up to eight search
workers. The scan runs to the end so totals are exact, with a 2-second deadline
(between batches): when hit, the footer reads `page 1/≥7 · … · scan stopped after 2s,
narrow the query` and pages cover only what was scanned. `--all` has no deadline.
Multi-page footers are `page 1/7 · 412 matches in 63 files · next: --page 2` plus
`most: src/features/chat 180 · src/shared/ui 95 · host 60 · other 77` (matches grouped
by directory below the common prefix, top 4). `--files` stops each file at its first
match; `--count` counts all matching lines. Binary NUL stops search; BOM UTF-16 is decoded.

### diff

*Replaces:* reading the whole `git diff` to learn what changed.

```sh
bykit diff src
bykit diff --staged
bykit diff --base main
bykit diff --file src/main.rs --budget 8000
```

Sorted Git status rows: `path  XY  +A -R`, rename rows `old -> new`, then
`untracked: N`. Default counts sum staged and unstaged changes; binary textual counts
are zero. `--staged` shows index status/counts only (untracked count still reported).
Positional Git pathspecs filter summary. `--file` exclusively selects one tracked
file's unified unstaged diff, or staged diff with `--staged`; a file whose changes are all
staged shows that staged diff, and with `--base` the diff is against the merge base. If it has
both, a first line says so: `--staged` shows only the staged changes, and `--base HEAD` shows
all of them in one diff. Its path
starts at the current directory or, if Git knows nothing there, at the repository root, so a
path from the list works in any directory, also a whole row, `old -> new`, which shows the
rename. If both exist, the current directory wins, and a first line says when the other one has
changes. The path is a plain name; only if no such file exists can it be a pattern. A file
deleted in the index shows that deletion. An untracked file prints
`untracked file, no diff: PATH` (exit 0), and an unknown one exits 2. `--base REV` can be
combined with `--staged` (the merge base against the index); with several merge bases, its
first line says how many; a renamed file shows as a rename with `--base --file`.
Works in unborn repositories. Git commands have 30-second deadlines and disable
external diffs/textconv. Git errors/deadlines exit 1. NUL-delimited parsing supports
spaces/tabs/renames; paths decode lossily as UTF-8. Git is told not to ask for credentials in
the terminal, and Git Credential Manager not to open a window. Askpass programs and ssh's
own prompts are left as you set them up.

### json

*Replaces:* scripts that load JSON/YAML/TOML to print or change one value, and locale
scripts that compare files, add a key to every language or hunt for unused keys.

```sh
bykit json package.json scripts.build
bykit json data.json 'a.b[0].c'
bykit json config.yaml --keys
bykit json en.json --missing-in tr.json
bykit json data.json --set 'a.b[0].c=true'
bykit json data.json --delete 'a.b[1]'
bykit json en.json --delete 'Copy link' --delete 'A whole sentence.'
bykit json compose.yaml --set services.web.image=nginx:1.27   # comments and layout stay
bykit json src/locales --set-each '{"de.json": {"Save": "Speichern"}, "fr.json": {"Save": "Enregistrer"}}'
bykit json src/locales/en.json --unused-in src host
bykit json de.json --expect Save=Sichern --set Save=Speichern   # only while Save is still Sichern
```

JSON, JSONC comments/trailing commas (JSON5-compatible), YAML and TOML input;
extension selects parser. Other extensions use JSON. Query defaults to root; values
print as JSON, strings included. Dotted keys/bracket indices are zero-based. A root key
that holds dots (`settings.title`, `Copy link.`) is matched literally first by queries,
`--set path=value` and `--delete`; otherwise the dots walk into objects. Missing/malformed
paths exit 2. Paths: `a.b[0]`, `.a.b` / `$.a` (jq/JSONPath style), `items[-1]`,
`a["key.with.dots"]`; no wildcards (use `--keys`). Windows PowerShell 5.1 removes `"` inside
arguments; `"a['key.with.dots']"` works in every shell. If the root has a key `$`, a leading
`$` means that key; when a `--set` adds the key, this holds for the later `--set`s of the
call, not for that one. A missing path names the segment and lists the keys that are there.

`--keys` lists immediate keys in JSON document order, or array indices. Scalars fail.
`--missing-in` lists sorted recursive dotted/bracket paths, containers included,
missing from another supported file; values are ignored. YAML/TOML key order is
parser-dependent. `--set` splits at the first `=` outside `[...]` (so `a["x=y"]=1`
works) and parses right side as JSON, else string; parent must exist (where it can, the
error suggests tested `--set`s that create every missing parent of the call, e.g.
`--set 'a={}' --set 'a.b={}'` for `a.b.c=1`; they work pasted as is in bash, PowerShell 7 and Windows PowerShell 5.1),
final object keys may be new, array index must exist. `--delete` removes existing
key/element; it can be repeated (in order, all or nothing), and array indices shift. Root mutation is rejected. Mutation/missing modes
are mutually exclusive and cannot combine with query/keys. `--set-each` takes a
directory and `{file: {rootKey: value}}` (or `-` for stdin): one call sets root keys in
many files, all or nothing, each file keeping its own formatting; formats can be mixed.
Naming one file twice (another spelling or a link counts) is an error.
`--expect path=value` (with `--set`/`--delete`, or alone to only check) and
`--expect-each {file: {rootKey: value}}` (with `--set-each`) name the values the files
must still hold: if one differs, the call exits 1, lists each difference and writes
nothing, so an agent does not overwrite a change made since it read the file.
`--unused-in PATHS`
lists the leaf keys that no file under PATHS (ignore files respected, the locale's own
directory skipped) holds as a quoted literal (`"key"`, `'key'` or `` `key` ``), after a
`N of M keys unused in F files` line; keys built at runtime cannot be seen and show as
unused. If something could not be read, or an ignore rule above PATHS is broken, the
first line says that the list is incomplete and why, `--json` has `partial: true`, and it
exits 1 with the list on stderr: do not delete keys based on it.

JSON/JSONC writes are atomic, preserve key order, detected indentation, compact style,
final newline, encoding/BOM and LF/CRLF. New keys append; deletion keeps remaining
order. JSONC writes discard comments and output strict JSON.

YAML/TOML writes change only the edited text, so comments and layout stay. An edit that
cannot be made safely exits 2 with the reason and writes nothing. Comments on or inside
deleted lines go; those above and below stay. YAML takes scalars, `{}` and `[]`, and turns
an empty `{}` into a block when it gets its first key. Next to a `<<`, only values written
there can be replaced. Text such as `no` is put in quotes, even when it is already there
without them; if the quotes cannot be added safely, setting that same text is refused with
the reason. Not supported: new entries inside flow collections, block scalars (`|`, `>`),
anchors, aliases, tags or numeric keys on the path, or files with several documents. TOML
writes objects as inline tables, or as a new section at the end when the parent table has no
header of its own; it replaces a date only with another date, and has no null.

### check and run

*Replaces:* `CMD 2>&1 | grep error | tail -50`, which hides the context of a failure
and loses the rest.

```sh
bykit check
bykit check full --timeout 600
bykit check lint test --keep-going
bykit run --timeout 60 -- cargo test
```

`check` selects arbitrary named command arrays from merged `checks` configuration;
default `changed`. Unknown/empty checks exit 2; for an unknown one, the error lists the
configured names (at most 20). `run` accepts an argument vector after
`--`; no implicit shell. Both inherit environment/current directory, close stdin,
support Windows package-manager shims, and default to a 300-second deadline.
`--timeout` takes positive integer seconds. A deadline exits 124 with a
`(deadline exceeded)` notice. Unix sends SIGKILL to the process group by default.
Use `--grace SECONDS` (1–60) for SIGTERM before SIGKILL. Windows rejects the flag and
reports if its bounded tree-termination attempt could have left processes running.
Other exit codes pass through. Unix signals print the signal number and exit with
128 plus that number. A command that exits 124 itself gets no deadline notice.
Several names, as in `bykit check lint test`, run in that order. An unknown, repeated or empty
check is refused (exit 2) before any check starts. The call stops at the first failed
check and says which ones did not run; with `--keep-going` all run. Each check has its own
log and exit code; the call exits with the code of the first failed check. `--timeout` and
`--grace` apply to each check. The output starts with a line per check (name, exit code,
log path); below it, each failed check has its output under a heading with its name. All
checks share the budget: every failed check gets the same number of characters, so
the first failure cannot use it all, and the lines stay whole as long as the budget allows.
Spawn failure exits 1. A process the command
leaves running does not keep bykit's output open. The exception on Windows: a program that
reads the output of PowerShell or a `cmd` pipeline that ran bykit may still wait for that process.

Full stdout/stderr goes to a persistent log created before the command starts.
On Windows the directory is `%LOCALAPPDATA%/bykit/logs` or OS temp/bykit/logs.
On Unix it is `$XDG_STATE_HOME/bykit/logs`, a private `~/.local/state/bykit/logs`,
or a private `bykit-UID/logs` under OS temp if that one cannot be used. The log
can be found there if bykit is stopped before it prints the footer. On startup,
`BYKIT_RUN_LOG_MAX_AGE_DAYS=N` opts in to deleting eligible closed logs older
than N days. Existing untracked log names stay in place. On Unix, the
inherited redirect protects the log from pruning. A separate open by pathname
can keep its descriptor after pruning removes the name. Leave pruning off if
another process needs to reopen old logs. Unix skips pruning under untrusted
ancestors while continuing to write new logs.
Only lines containing `error`/`fail`/`✖`/`panicked`/`assert` (case-insensitive), plus
two context lines each side, print within budget. Output ends with log path and exit
code. Failure summaries use stderr. JSON escaping counts against the output budget.
Clipping prioritizes the footer and the last rows, including totals. Small budgets
can reduce the footer to the exit line or a minimal output. JSON stays valid.
The diagnostic selection strips terminal escapes and checks each state of a redrawn
line. It preserves up to 300 characters around a selected failure, checks very long
lines completely and shows up to ten failures of one line or state. The selection
reports that long lines may contain additional hits and when the diagnostic block limit
leaves hits out. With `--json`, the selection leaves room for the escapes. The last
eight lines are kept as budget permits, up to 200 characters each. UTF-16 with a BOM
is decoded for display. The log keeps every byte.

Logs of `pytest`, `cargo test`, `tsc`, ESLint (default `stylish` format), Vitest
(default reporter), jest (default reporter) and `go test` (plain or `-v`) are recognised from their output, so `uv run pytest`, `npx tsc` or
`pnpm vitest run` count too. They print one line per failing test or error with its
reason and location, then the tool's totals; a clean run prints only the totals.
The general selection above is used instead when the summary does not fit the log: counts
that do not add up, several pytest sessions, a crashed test binary, a compile or collection
error, or a `go test` run where a package had no tests to run. The same goes for output from
another program, such as ruff or a traceback around pytest or cargo. In a failing pytest or
cargo run, it counts only if the general selection would show it, so other lines may be only
in the log. So may pytest's own warnings summary when nothing in it looks like a failure;
the totals still count the warnings. Other runners (ruff, mypy, …) use the general selection.

These tools are also recognised inside npm, pnpm and yarn v1 scripts (up to three nested
levels), with the script line shown first. `npm install`/`npm ci` and BuildKit's `docker
build --progress=plain` are summarised too: a failed build shows the whole failing step, or
uses the general output if it doesn't fit. These newer summaries are skipped when the
general output is known to be as short or shorter, so the warnings of a successful `npm
install` may be only in the log. Their script, npm and docker step lines show URL logins,
`Authorization` values, known token formats and the values of names such as `API_KEY` or
`--password` as `***`. In rows of failing tests and lint problems, only known token formats
are masked. Names like `DB_PASS` and options like `-u user:pass` are not recognised, and the
general selection and the log files are not masked.

A command that reaches its deadline (exit 124) gets a hint to raise `--timeout`
or start a long-running server in the background and use `bykit wait PORT`.

### read

*Replaces:* `cat` of a large file, or `grep -n` + `sed -n` to cut one function out.

```sh
bykit read src/main.rs
bykit read src/main.rs --lines 10:40 --tag
bykit read src/main.rs --outline
bykit read src/main.rs --symbol main
```

Whole-file output when it fits; otherwise an outline and initial lines, with the total
page count in the footer. `bykit read FILE --page 3` returns page 3 of the whole file
with line numbers; `--lines`, `--symbol` and `--outline` page the same way when they
overflow. `--all` prints the whole file. Ranges are inclusive and 1-based.
Copy the 16-digit value from `tag: HEX` into a JSON lines edit's optional
`"tag"` field to catch accidental changes to that range before the edit.
Regex-based outlines cover top-level
TS/JS declarations/exports, Rust declarations, Python functions/classes (also in `.pyi`
files), and Markdown headings, with the members of classes, interfaces, TS namespaces, Rust
`impl`/`trait`/`mod` and Python classes indented under them, at any depth. For Go, they cover
the top level, with methods as `Type.Method`, and for Java the types, also nested ones
(found by their brackets, not by their indentation); a first line
such as `(top level only)` says so. The outline of any other file starts with
`(may be incomplete: no rules for this file type)`. If it is empty, the note follows
`0 declarations`.
A JS/TS default export without a name is listed as `default`, and a Rust raw name such as
`r#type` as `type` (`--symbol` accepts both). Declarations can follow attributes or
decorators on the same line. Rust container headers can put `where` or the
opening brace on its own line. Use `B.method` to select a method of
`impl a::B`. Macro calls inside a container are omitted from the outline.
Text that looks like a declaration in a comment or a string over several lines is left out
where the scan is sure, but not after JSX whose tags do not fit together, for example.
`--symbol Class.method` selects a member (`Outer.Inner.method` or `a::X::f` when nested;
the last parts of the owner path are enough when unambiguous). TypeScript overload
signatures fold into their implementation (`(+2 overloads)` in the outline; the symbol
block starts at the first signature). A name with several declarations exits 2 listing
the exact selector of each, such as `Engine.open` or `parse#2` (the second `parse`).
Symbols return numbered declaration blocks. In TS/JS, Rust, Python, Go and Java, they start
with the doc comments, attributes and decorators directly above the declaration. Markdown
includes subheadings and ignores `#` lines in fenced code blocks. Symbol extraction scans
brackets (or uses indentation for Python); it is not a language parser. The scan skips
comments, strings, template literals, JSX elements and the regular expressions it
recognises. When the brackets do not fit together, or it is unclear whether a `/` is a
division, it shows everything up to the next declaration and its docs. Some cases can still
cut a block, such as quotes in JSX whose tags do not fit together; SPEC.md lists them.
Missing or ambiguous symbols exit 2.

### init

```sh
bykit init
```

Finds the current Git repository root. Writes a starter `bykit.json` only when
absent, detects npm/pnpm/yarn/bun and obvious check scripts, and appends SPEC's
agent guidance to existing `AGENTS.md` and `CLAUDE.md`. It refreshes an unchanged
copy of an earlier generated block, so run it again after upgrading from 0.3.2 or older. The
text is the same on every machine: it mentions `ask` only for users who say it is set
up. Existing configuration and customized guidance are preserved. Repeated runs make
no changes.

`bykit init --skill` installs the bundled skill for agents in the repository.
Claude Code users can opt into compact Bash output for simple commands with
`bykit hook install`, and remove the hook with `bykit hook uninstall`.

### sql

SQLite queries use the read-only database connection and accept one statement
with optional trailing comments. `--schema TABLE` includes its explicit
indexes and triggers. Large results give an error if they exceed the 16 MiB or
250,000-line buffer limit. Individual SQLite values and rows have a 64 MiB limit.
WAL queries can create `-wal` and `-shm` files and update the WAL index. SQLite's
normal close-time cleanup can also change those sidecars. See [SPEC.md](SPEC.md).

### shot

*Replaces:* Playwright screenshot scripts, and PIL/numpy code to crop or diff images.

Inspect, compare or crop PNG screenshots (`bykit shot a.png`, `--compare b.png --out
diff.png`, `--crop x,y,w,h --out c.png`). `--compare` prints the box around all changes and,
if there are several separate ones, the largest boxes. `--ignore x,y,w,h` (repeatable) leaves
out areas that always change, such as a clock, and the output says how many pixels were
ignored. Or capture a page: when the first argument is
an `http://`, `https://` or `file://` URL, `shot` drives an installed Edge, Chrome or
Chromium (headless, throwaway profile, killed on exit or `--timeout`; no download, no
Node). Set `BYKIT_BROWSER` to a specific executable.

```
bykit shot http://127.0.0.1:1468/app.html --out app.png \
  --size 1280x900,800x900 --theme light,dark --selector '#panel' --reduced-motion
```

Options: `--size WxH[,WxH…]` (default 1280x900; a bare width keeps height 900),
`--theme light|dark[,…]` (default: browser setting), `--selector CSS` (capture that
element; its box is printed), `--wait MS`, `--wait-for CSS`, `--full-page`,
`--reduced-motion`, `--timeout SECONDS` (default 30). One file is written per theme ×
size in one browser session: with `--out app.png`, a single combination is `app.png`;
otherwise `app-dark-1280.png` (theme part only with several themes, size part only
with several sizes; `-1280x900` if two sizes share a width). One line per file,
`path: W×H px`, plus `· CSS at x, y, W×H` for `--selector`; several files in one folder
print `N files in DIR` once and then file names only. JavaScript dialogs are dismissed and
listed by kind below the files. Errors: no browser found, cannot load URL, selector not
found, timed out. If some files were already written, the error names them. Images and
captures can have at most 268,435,456 pixels (16,384 × 16,384).
Failed reservations for large PNG buffers report a file error. The PNG codec
and operating system can still run out of memory independently.

`shot --session NAME` uses the same kept browser as `page --session`: with a URL the tab
navigates there first, without one it captures the page as it is (after the clicks and
fills of earlier `page` calls), with no browser start.

### page

*Replaces:* Playwright/CDP scripts that open a page to print its text, an element's
HTML, an `evaluate` result or the console errors.

```sh
bykit page http://127.0.0.1:5173/                       # title, URL and visible text
bykit page http://127.0.0.1:5173/ --console             # console, exceptions, failed loads
bykit page URL --click '#settings' --wait-for '.panel' --text .panel
bykit page URL --eval 'document.querySelectorAll("li").length'
bykit page URL --html 'main > header' --theme dark --size 800x900
bykit page URL --fill '#email=a@b.c' --fill '#pass=secret' --press Enter --wait-for .welcome
bykit page URL --drag '#card' '#done' --text '#done'
bykit page URL --hover '#menu' --real-click '#save'     # real mouse input
bykit page URL --select '#lang=de' --dialog accept      # accept confirm() and other dialogs
bykit page URL --a11y                                   # accessibility tree; --a11y=CSS for one part
bykit page URL --click-role 'button=Save'               # role and name as --a11y prints them
bykit page URL --session demo --a11y                    # snapshot labels interactive elements
bykit page --session demo --click-ref '@e1'             # click a label from that snapshot
bykit page URL --network                                # requests, failures first, secrets redacted
```

Reads a live page in the same headless browser `shot` uses. Order: load, the actions
in the order they are given, `--wait-for`, `--wait`, then output. Actions (all
repeatable): `--click CSS` waits for its element, scrolls it into view, focuses and
clicks it; `--fill CSS=TEXT` sets a text field, text area or editable element the way
typing would (frameworks see the change); `--select CSS=VALUE` makes one option of a
`<select>` the only selected one, by its value or else by a label that only one option
has; `--press KEY` sends a key (`Enter`, `Tab`,
`Escape`, arrows, a single character) to the focused element. The first line is `title · final URL · W×H`, followed by one
section per request: `--console` (console calls, uncaught exceptions and browser log
entries such as failed requests, one line each with `(file:line)`; the automatic
favicon request is left out; of more than 5,000 messages, the first and last 2,500 are shown
with a count of the rest), `--eval JS` (promises are awaited; strings print raw,
other values as compact JSON), `--html CSS` (outerHTML) and `--text [CSS]` (innerText,
the whole body without a selector). With none of these, nor `--a11y` or `--network`,
`--text` is the default.
Errors: no browser, cannot load URL, a selector that matches nothing, a script that
throws, timed out. If something fails after some actions, the line below the error says how
many were completed: `1 of 3 actions completed before this error`. The action that failed is
not counted. If its click, input or change was already sent, the error says that it can
still take effect, so check the page before you repeat it. A `--drag` that runs out of time
only says that this was during the drag.

`--click-role ROLE=NAME` works like `--click`, but finds the element by the role and name
that `--a11y` prints. The whole name must match. If several elements match, it clicks
nothing and lists up to five of them. Shortened or masked names are refused, and the
contents of iframes are not searched. The page can still change between this check and the
click, for example if it reuses the same element for another button.

`--real-click CSS` and `--hover CSS` use real mouse input, for pages that check for it or
show menus on hover. They wait until the element is visible and still. If it is disabled or
covered, they fail, and `covered by div#id` names what is in the way. A click checks this
again once the mouse is there, so something that only appears on hover can also stop it. The
button is then pressed and released once. A click that would open a native list or a file
dialog is refused, also through a label, as bykit cannot use these: choose an option with
`--select`. These checks cannot look into closed shadow roots.

JavaScript dialogs that open during a `page` call are dismissed, or accepted with
`--dialog accept`, and listed by kind (`confirm: dismissed`), never with their text. A page
with unsaved changes that asks before closing (`beforeunload`) therefore stays open. If that
stops your URL from loading, the call fails and says so. Accepting allows the navigation,
which can discard the changes. `shot` always dismisses dialogs. If a page keeps opening
them, the call still ends and says that the page can stay blocked. bykit cannot see or close
a dialog from before the call. If a session's tab does not answer at all, the error names
this as a possible cause, with the option that closes the tab or ends the session. If a
dialog was open when the browser answered a real click, hover or key, the page may have
ignored it. Then the action fails and says so, and the input is not sent again. Only the mouse
move before a click is repeated.

`--drag FROM TO` drags with real mouse input, including HTML5 drag and drop; both elements
must fit in the viewport (try a larger `--size`). `--a11y[=CSS]` prints roles, names, states
and values; password values are hidden and iframe contents are not shown. `--network` lists
this call's requests, failures first, without headers, cookies, bodies, userinfo, fragments
or query values. A path that contains another URL with a login is hidden, also if that URL
is percent-encoded, and so are path segments with well-known kinds of tokens, such as
GitHub tokens and JWTs. Hosts, ordinary parameter names, and other path segments
stay visible and can contain custom secrets. With `--network`, recognizable tokens, including
GitHub tokens and JWTs, are also hidden in titles, errors and `--console` text. Redaction
replaces inputs over 4 KiB with `(N characters, too long to redact)`, but shows the start of a
long console message if it can be cut safely. Browsers accept spaces and quotes in a URL's login,
so in console text
everything up to the last `@` that could end it becomes `http://…`, even if that also hides
ordinary text. `--a11y` has its own password masking.

`--session NAME` keeps one headless browser and its tabs running between calls, so
follow-up calls skip the browser start and act on the page as it is, without a reload:

```sh
bykit page --session app http://127.0.0.1:5173/ --click '#save'   # starts the session
bykit page --session app --text .toast --console                  # same tab, no URL, no reload
bykit page --session app --tab admin http://127.0.0.1:5173/admin  # open a named tab
bykit page --session app --tab popup                              # adopt the only unnamed popup
bykit page --session app --tabs                                   # list the tabs
bykit page --session app --close-tab admin
bykit page --session app --close
```

The session lives under bykit's state directory (its own profile, never yours), takes one
call at a time, and closes itself after 15 minutes without a call. Explicit and idle
close share a 6 s deadline for connecting, asking the browser to close, and waiting
for it to finish saving its profile. Bykit then stops any helpers it can verify
belong to the browser. A slow session can use the remaining `--timeout` to
answer the DevTools probe. If the probe fails, `--close` can end the session.
If forced cleanup cannot confirm that the
browser processes stopped, `--close` exits 1 and names the relevant pids and reason.
`--console` then shows
only the selected tab's messages from the current call. `shot --session` uses the default
tab. A URL is always loaded, even the current one with a `#fragment`, and it also recovers a
tab whose page crashed. Details: SPEC.md, `page --session`.

### port

*Replaces:* `Get-NetTCPConnection … | Stop-Process`, `netstat -ano | findstr`,
`lsof -i :N` + `kill`.

```sh
bykit port 5173
bykit port 5173 --kill
```

Lists the processes listening on a local TCP port (`port 5173: pid 4242 node.exe`, with
the command line where it is cheap to read), or `port 5173: free`. `--kill` kills each
listener with its child processes and waits until the port is free. It refuses bykit
itself and system processes. Windows reads the listener tables of the IP Helper API
(IPv4 and IPv6, `GetExtendedTcpTable`) instead of spawning `netstat`, which stays only as a
fallback when that call fails, and names processes and their children from one process
snapshot instead of spawning `tasklist`; `taskkill` runs only as a fallback when that
snapshot cannot be read or the process does not end, and never for the browsers of `shot`
and `page`; `--kill` exits 1 and names any child it could not stop.
Linux reads `/proc`; macOS uses
`lsof` and `ps`. Every helper program has a 15-second deadline.

### serve

*Replaces:* ad hoc Node or Python servers written to open a test fixture in a browser.

```sh
bykit serve temp/fixture              # free port; the URL is the first line
bykit serve dist --port 4173
bykit serve temp/fixture --for 60     # stop after 60 seconds
bykit serve dist --spa                # single-page app: unknown routes get index.html
```

A static file server for fixtures used by `shot` and `page`. It binds to
127.0.0.1, accepts loopback Host headers, and serves `GET` and `HEAD`. Directories
use `index.html` and redirect to a trailing slash. Responses use common MIME
types and `Cache-Control: no-store`. Paths outside the directory are refused.
The server handles up to 32 connections at once, makes more of them wait, and closes
slow ones. Socket writes have 10 s per chunk. While all 32 connections are in
use, a download also has a budget of 5 minutes plus 1 second per 16 KiB written. Blocking file system calls can
outlast these limits. The directory can be deleted or moved and created again
meanwhile. Files are streamed in chunks. The URL and a `serving DIR` line
appear immediately. `--for SECONDS` stops it and prints the request count.
Point it at built output or plain files.

With `--spa`, page navigations that find nothing get the root `index.html` with status 200.
That needs a path without a dot in its last part and an `Accept` header with `text/html`, so
missing assets, API calls and paths that leave the directory still get 404. A directory
without its own `index.html` counts as nothing found. Existing files always win. Without an
`index.html` in the root it exits 2.

### wait

*Replaces:* `sleep 5` after starting a dev server, or a retry loop around `curl`.

```sh
bykit wait 5173                                  # TCP port on 127.0.0.1 or [::1], tried at once
bykit wait http://127.0.0.1:5173/ --timeout 60   # an HTTP GET answers below 500
bykit wait :8080 dist/index.html                 # every target must be ready
```

Start the server in the background, then wait for it. Every target must be ready within
`--timeout` seconds (default 30). It prints `ready: … after 1.2s` for each target, or exits
1 listing those still not ready with their last error (`connection refused`, `status
503`, `missing`). A slow name lookup does not extend the deadline (`still resolving HOST`).
`https://` targets only check the TCP port. URL paths are sent
percent-encoded (spaces, non-ASCII); a URL with a control character such as CR/LF exits 2.

### ask

*Replaces:* a one-off script that sends a decision question to a local model or tool.

```sh
bykit ask --file request.json
bykit ask --timeout 30 < request.json
```

```json
{"state": {"title": "Login fails"},
 "questions": {"area": {"type": "choice", "instructions": "Which team?",
                        "criteria": {"web": "UI or browser", "api": "Server"}}}}
```

Checks the request (`choice` takes at least two options, `noul` descriptions for `"true"` and
`"false"`, `score` at least two ordered levels), passes it unchanged on stdin to your own
program and prints its answer, which must be one JSON object, in compact form. bykit does
not interpret the answer. bykit opens no network connection; what your program does is up
to you. Set the program in your user config, never in a project, where it is ignored with a
warning:

```json
{"ask": {"command": ["node", "C:/tools/ask.mjs"]}}
```

The program is an absolute path or a bare name on `PATH`. It runs without a shell in the
user config folder, so relative arguments resolve there and not in the checkout.
`--timeout` (default 120 seconds) kills it with its child processes. Plain stdout holds
only the answer, at any `--budget`; config warnings go to stderr.

### stats

*Shows:* how often each command ran, how much output it saved, and why commands failed,
from a local log with no file contents, paths or arguments.

```sh
bykit stats
bykit stats --since 7d --json
```

Per-command call count, output characters, truncated characters saved, and
failures, with why they failed, e.g. `(not_found 3 · multiple_matches 1 · schema 1)` or
`(path_syntax 4 · usage_unknown_flag 2)`; wrong flags are logged too, under `cli` when no
subcommand was named. A failed `run`/`check` command counts as `command_failed`, or
`timeout` when bykit killed it at its deadline; this reason never comes from its output. `run`
and `check` also record how many bytes the command printed and the kind of summary, such as
`pytest` or `generic`, from a fixed list. Each line records
the bykit version, so a window with several versions shows failures per version, and
calls that asked for later pages are counted. `BYKIT_STATS=off` (also `0`, `false` or `no`, any
case) turns logging off for one process (the benchmarks set it). `--since` accepts integer days (`d`), hours (`h`), or minutes (`m`).
Corrupt/incomplete log lines are skipped. The report excludes its own invocation,
which is appended afterward.

## Shared behavior

Displayed paths use forward slashes on every platform; filesystem access is unchanged.
Empty results are explicit: JSON `--missing-in` prints `0 missing`, `--keys`
prints `0 keys`, replacement prints `0 matches`, empty edit plans print `0 files`,
read prints `0 lines` (outline: `0 declarations`, with a note below it for some file
types), and empty file diffs print
`no changes`. These exit 0; find alone exits 1 for no matches (stderr).

`--budget N`, `--page N`, `--all` and `--json` work before or after any subcommand.
`--budget` is the page size: default 4000 Unicode characters, including output
framing, footer and final newline. Output is split into pages on line boundaries
(a line longer than a page is clipped with `…`). With more than one page the footer is

```text
page 1/7 · <summary> · next: --page 2
```

(`next` is omitted on the last page). `--page N` is 1-based; an out-of-range page
exits 2 with `page N out of range (M pages)`. Pages are deterministic but can shift if
files change between calls. `--all` prints everything with no budget or paging, after a
header line (`412 matches in 63 files, ~38,000 chars` for find, `~38,000 chars` for
others); it conflicts with `--page`. For `run`/`check` it prints the whole captured
output instead of the error selection (still ending with `log:` and `exit:`); those
commands, `ask` and plain `mv` never page. For budgets too small to fit the footer (plus JSON framing),
the footer takes precedence. JSON is always valid: one object with `output`
(string), `page`, `pages`, `total` (where known) and `truncatedChars` (integer; `page`
is `"all"` under `--all`; `partial: true` when a find scan stopped early, or when `find` or
`json --unused-in` skipped unreadable paths or broken ignore rules; `run`/`check`
keep `output` and `truncatedChars` only). In JSON mode `stats` puts its serialized
per-command object in `output`; parse that string for numeric fields. Truncation
hints live inside `output`. Errors use the same format on stderr; successful
results use stdout. Exit codes: 0 success, 1 operation failure (also an incomplete
`json --unused-in`), 2 invalid input (also TOML nested more than 100 levels deep).

Configuration is the nearest ancestor `bykit.json`, merged per key over the user
config (`%APPDATA%/bykit/bykit.json`, `$XDG_CONFIG_HOME/bykit/bykit.json`, or
`~/.config/bykit/bykit.json`). Unknown keys produce one warning line. Example:

```json
{
  "budget": 4000,
  "format": {"command": ["pnpm", "exec", "vp", "fmt"], "extensions": ["ts", "tsx", "md"]},
  "stats": {"enabled": true}
}
```

`checks` maps names to command arrays, e.g. `"checks": {"changed": ["cargo", "test"]}`.
`ask.command` is read only from the user config (see [ask](#ask)).
Text writes preserve LF/CRLF style and UTF-8 BOM, or BOM-marked UTF-16 LE/BE.
New files are UTF-8 with LF. In mixed-newline files, untouched lines keep their own
endings. YAML and TOML writes refuse such files. JSON writes, `init`, `create` with
`overwrite` and formatters set the whole text, so the lines are compared; where equal
lines repeat, one can get the ending of another. Equal lines also keep every `\r` before
their ending. On Unix, existing files keep their mode, and new files of `edit` and `init`
and new PNG files get the usual mode (0666 without the umask bits). Bykit's own state files are private.
Other encodings are rejected for edits/reads. Each replacement is atomic via a
same-directory temporary file. Multi-file validation/write failures roll back;
multi-file commits are not crash-atomic filesystem transactions. Concurrent
external writers and destructive formatters cannot be locked out by this CLI.

Every parsed subcommand logs `{ts, cmd, cwdHash, exit, outChars, truncatedChars, ms, page, v}`
(plus `reason` for a failure, and `rawBytes` and `summaryKind` for `run` and `check` once the
command has started) unless `stats.enabled` is false. `rawBytes` measures the log
in bytes at the end of the wait. Descendants can append after that measurement.
`outChars` counts printed Unicode characters including the footer, final newline
and JSON wrapper when present. These fields measure different content in different units.
A `check` with several names logs one record for the call: the exit code and reason of the
first failed check, and the log sizes of all checks that started added up.
`ts` is Unix seconds; `ms` is
elapsed milliseconds; `v` is the bykit version; `page` is the requested page number,
`"all"`, or null for `run`/`check`/`serve`/`wait`/`ask` and `mv` without `--refs`.
Argument parse errors are logged with their category; help and version output is not.
No file contents, paths, or arguments are logged. `cwdHash` is a stable FNV-1a
directory identifier, not a cryptographic anonymity guarantee. Log location:
`%LOCALAPPDATA%/bykit/stats.jsonl`, `$XDG_STATE_HOME/bykit/stats.jsonl`, or
`~/.local/state/bykit/stats.jsonl`. Logging failure never changes command success.

## Development

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Integration tests isolate configuration and statistics in temporary directories.
