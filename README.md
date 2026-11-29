# bykit

**The scripts coding agents keep rewriting, as one small CLI.** Coding agents (Claude
Code, Codex and others) spend a surprising share of their output writing throwaway
Python, Node and shell scripts: to edit a file, read a JSON key, query SQLite, take a
screenshot, probe a page or free a port. bykit replaces those scripts with short,
safe commands whose output is sized for a model's context.

One Rust binary for macOS, Linux and Windows. No service, no network, no runtime, no
browser download. [SPEC.md](SPEC.md) is the contract. MIT licensed.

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
| a script that loads JSON/YAML/TOML to print one value | `bykit json FILE a.b[0]` |
| a script that compares or edits locale files | `bykit json --missing-in`, `--has`, `--set-each`, `--unused-in` |
| `python -c "import sqlite3 …"` | `bykit sql DB 'select …'` |
| a Playwright screenshot script | `bykit shot URL --out a.png --theme --size --selector` |
| a Playwright/CDP script that prints text, DOM or console errors | `bykit page URL --text --html --eval --console --click` |
| a Node or Python static server for a fixture | `bykit serve DIR` |
| `Get-NetTCPConnection` + `Stop-Process`, or `lsof` + `kill` | `bykit port N --kill` |
| PIL/numpy crop and diff code | `bykit shot a.png --compare b.png`, `--crop` |
| piping test output through `grep`/`tail` and losing the rest | `bykit run -- CMD` (errors on screen, full log on disk) |
| `git diff` of everything to see what changed | `bykit diff` (one row per file), `--file F` for one |

## Benchmarks

### In short

- **Less to read.** An AI model pays for every token it reads, and what it reads fills its
  context. bykit prints what the task needs: the `scripts` block of a `package.json` is 65
  tokens instead of 1,336 for `cat`, and a failing 5,000-line test log is 758 tokens
  instead of 108,044, with every failure still shown.
- **Less to write.** One command replaces a script the agent would otherwise write from
  scratch: freeing a port is 8 tokens instead of a 41-token PowerShell pipeline, and a
  screenshot in two themes and two widths is 42 tokens instead of a 143-token Playwright
  script.
- **Right more often.** Eight benchmark edits came out byte-identical 8 of 8 times with
  `bykit edit`; the Python version damaged line endings once (7 of 8).
- **Usually faster.** bykit starts in about 25 ms; Python and Node need about 60 ms and
  PowerShell about 290 ms before they do anything. Most single commands finish in
  25–50 ms.
- **Against other agent tools.** bykit prints fewer tokens than RTK for `pytest` (128
  against 194) and `cargo test` (141 against 222) with the same failures, and keeps every
  failure of ESLint and Vitest where RTK showed none in our runs. A page check with
  `page --session` took 0.8 s against 2.0 s for agent-browser's six calls. RTK is a little
  shorter for `tsc`, agent-browser is still faster once its browser is warm, and RTK covers
  many more tools: see [Where bykit does not win](#where-bykit-does-not-win).

### How to read the tables

- **Tokens** are counted with tiktoken `o200k_base`, a close stand-in for the tokenizers
  of current models. *Written* is what the agent types (the command or script), *read* is
  what it gets back, *total* is both. In the tables "tok" is total tokens unless it says
  "written".
- **Time** is the median of 15–20 runs on one Windows 11 machine (32 logical CPUs), the
  tools taking turns so that background load hits all of them alike. Browser rows use 5
  runs. Absolute times vary between machines; compare the rows with each other.
- **Correct** means the answer was checked: the share of required facts in the output, or
  byte-identical files after an edit. A tool that is short but leaves out the answer is
  marked so.
- The comparison with scripts and standard tools was measured with bykit 0.2.3, the
  comparison with RTK and agent-browser with 0.2.4, the test-runner and linter rows with
  0.2.5 (tokens only; the machine was under load, so those times are not quoted). Raw results:
  [bench/results/](bench/results/README.md).

### Against the usual way: scripts and standard tools

Workspace: 4,000 source files, a 5,498-line class file, 8 locale files of 3,000 keys,
an SQLite database of 200,000 rows.

**Reading code and data**

| Task | Usual way | bykit | In plain words |
|---|---|---|---|
| Find every use of a function (1,600 hits in 800 files) | `rg -n`: 41,737 tok, 114 ms | `find --all`: 31,557 tok, 150 ms · page 1: 1,260 tok | Same hits, 24 % fewer tokens; page 1 is a summary to narrow the search |
| Understand a 5,498-line file | `cat`: 72,299 tok | `read --outline --all`: 4,446 tok (0.2.4 run) | Every declaration with its line, 94 % fewer tokens |
| Read one method of that file | `grep` + `sed` (2 calls): 607 tok, 77 ms | `read --symbol`: 526 tok, 35 ms | One call, no guessing of line ranges |
| Read `scripts` from `package.json` | `cat`: 1,336 tok · `python -c`: 85 tok, 85 ms | `json`: 65 tok, 27 ms | Only the asked key |
| Keys missing in one locale (31 of 3,000) | Python script: 235 tok, 82 ms | `json --missing-in`: 186 tok, 30 ms | No script to write |
| Latest 8 rows of an SQLite table | Python script: 196 tok, 74 ms · `sqlite3`: 140 tok, 26 ms | `sql`: 143 tok, 26 ms | As fast as `sqlite3`, and read-only by design |
| SQLite tables with row counts | Python script: 81 tok · `sqlite3` (2 calls): 46 tok | `sql`: 23 tok | One call |

**Changing files**

| Task | Usual way | bykit | In plain words |
|---|---|---|---|
| 8 edit tasks, one after another | Python heredocs: 1,008 tok, 565 ms, 7/8 correct | `edit` (raw patch): 672 tok, 299 ms, 8/8 correct | A third fewer tokens, twice as fast, no line-ending damage |
| Add one key to 8 locale files | Python script: 158 tok, 142 ms | `json --set-each`: 129 tok, 100 ms | Formatting and key order of every file kept |
| Rename a name across 800 of 4,000 files | Python script: 0.8–3.0 s · `grep -rl \| xargs sed -i`: 7.3 s | `replace --apply`: 0.9 s | As fast as the best Python run, 8× faster than `sed`; it also lists what changed (1,458 tokens), which the scripts do not |

**Tests and changes**

| Task | Usual way | bykit | In plain words |
|---|---|---|---|
| A failing test run, 5,000 lines of output | raw: 108,044 tok · `tail -40`: 885 tok, 14 % of the failures · `grep FAIL\|Error`: 108 tok, 86 % | `run --`: 758 tok, 100 % | Every failure, with the full log kept on disk |
| What changed? (60 modified files) | `git diff`: 22,013 tok, 92 ms · `git diff --stat`: 972 tok, 84 ms | `diff`: 1,068 tok, 165 ms | Like `--stat` with full paths; slower, see below |

**Processes and the browser**

| Task | Usual way | bykit | In plain words |
|---|---|---|---|
| Who listens on a port? | PowerShell: 90 tok, 1,180 ms | `port N`: 17 tok, 135 ms | One short command on every OS; about 2× faster again in 0.2.4 (below) |
| Free a port | PowerShell: 41 tok, 1,283 ms | `port N --kill`: 37 tok, 361 ms | Kills the process tree and waits until the port is free |
| Serve a fixture folder | `python -m http.server`: 200 ms · inline Node server: 240 tok | `serve DIR`: 49 tok, 52 ms | Nothing to write |
| Screenshot an element, 2 themes × 2 widths | Playwright script: 143 tok written, 1.9 s | `shot URL`: 42 tok written, 1.7 s | Three times less to write, one call |
| Click, read the text, collect console errors | Playwright script: 191 tok, 1.3 s | `page`: 90 tok, 1.5 s | Half the tokens; about as fast |

bykit 0.2.4 reads the Windows port tables directly instead of starting `netstat`: in a
separate run on the same listener, `port N` took 84 ms against 187 ms for 0.2.3.

### Against other agent tools: RTK and agent-browser

[RTK](https://github.com/rtk-ai/rtk) shrinks the output of common commands;
[agent-browser](https://github.com/vercel-labs/agent-browser) drives a browser for agents.
Measured with bykit 0.2.4, RTK 1.2.1 and agent-browser 0.45.0, all driving the same Chrome
([full results](bench/results/compare-rivals-0.2.4.md)); the test-runner rows with bykit
0.2.5 ([runner results](bench/results/runners-0.2.5.md)).

| Task | RTK or agent-browser | bykit | In plain words |
|---|---|---|---|
| Find every use of a function (80 hits) | `rtk rg -n`: 2,034 tok, 96 ms | `find --all`: 1,570 tok, 47 ms | Fewer tokens, half the time |
| Find every use (1,600 hits) | `rtk rg -n`: 5,062 tok, but only 12 % of the hits | `find --all`: 31,557 tok, all hits · page 1: 1,260 tok | RTK cuts the list; bykit says when there is more and pages it |
| Understand a 5,498-line file | `rtk read`: 72,301 tok · `rtk read -m 100`: 322 tok, no declarations | `read --outline --all`: 4,446 tok, every declaration | |
| Read `scripts` from `package.json` | `rtk json`: 703 tok (RTK has no key query) | `json`: 65 tok | |
| What changed? (60 files) | `rtk git diff`: 7,933 tok · `rtk git status`: 706 tok, no line counts | `diff`: 1,068 tok | |
| Test output of an unknown runner (5,000 lines, 3 failures) | `rtk test`: 134 tok, 14 % of the failures · `rtk err`: 82,511 tok | `run --`: 759 tok, 100 % | bykit keeps every failure |
| `pytest`, 300 tests, 3 failing | `rtk pytest`: 194 tok | `run -- pytest`: 128 tok | Both show all failures |
| `cargo test`, 300 tests, 3 failing | `rtk cargo test`: 222 tok | `run -- cargo test`: 141 tok | Both show all failures |
| `tsc` on 40 files, 3 errors | `rtk tsc`: 119 tok · plain `tsc`: 85 tok, no total | `run -- tsc`: 136 tok | All three show every error; RTK is shortest with the total |
| ESLint on 40 files, 2 errors and 1 warning | `rtk lint`: 53 tok, counts only, no files or rules | `run -- eslint`: 206 tok, every problem | Plain `eslint` (168 tok) is shorter than bykit here |
| Vitest, 30 files, 3 failing | `rtk vitest`: 56 tok, no failures (it could not read Vitest 5.1's report) | `run -- vitest`: 158 tok, every failure | Plain `vitest` prints 727 tok |
| Screenshot an element, 2 themes × 2 widths | agent-browser, 12 calls: 365 tok, 2.4 s | `shot URL`, 1 call: 263 tok, 2.8 s | One call, fewer tokens; a little slower |
| Open a page, click, read text and console | agent-browser, 6 calls: 148 tok, 2.0 s | `page`, 1 call: 90 tok, 2.2 s · `page --session` (start + close): 110 tok, 0.8 s | |
| A follow-up call on a page that is already open | agent-browser: 41 ms (text), 44 ms (console) | `page --session`: 69 ms, 60 ms | agent-browser is faster here |

Only bykit has exact multi-file edits, renames, one declaration by name, JSON and locale
edits, read-only SQLite, freeing a port, a fixture server and PNG compare/crop. Only RTK
has filters for 100+ tools (npm, docker, kubectl, …), a hook that rewrites the agent's
commands automatically and a token-savings history. Only agent-browser has drag and drop,
several tabs, accessibility snapshots, network traces and recordings; both fill forms and
press keys (bykit since 0.2.5: `page --fill`, `--press`).

### On a real repository

Measured on the transcripts described [above](#why-what-agents-were-actually-doing)
(real files and real edits, bykit 0.2.3).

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

**Token benchmark on small fixtures** (`bench/run.py`, bykit 0.2.3)

| Task | Usual way | bykit | Change |
|---|---:|---:|---:|
| 8 edit tasks, written + result tokens | Python heredoc 1,007 | raw patch 673 | **−33 %** |
| | agent's native Edit tool (simulated) 971 | | −31 % |
| Same 8 edits, byte-identical result | Python 7/8 (1 line-ending damage) | 8/8 | |
| Read `package.json` scripts | `cat` 848 | `json` 65 | **−92 %** |
| Keys missing in a locale | Python script 82 | `json --missing-in` 34 | −59 % |
| Which locales hold two keys | Python script 104 | `json --has` 47 | −55 % |
| Latest 8 rows of an SQLite table | Python script 176 | `sql` 128 | −27 % |
| SQLite tables with row counts | Python script 80 | `sql` 23 | −71 % |

### Where bykit does not win

- **RTK covers many more tools.** bykit summarizes `pytest`, `cargo test`, `tsc`, ESLint
  and Vitest; for other runners and CLIs (jest, `go test`, npm, docker, …) RTK's own
  filters can print less than bykit's general error selection. For `tsc` RTK printed 119
  tokens against bykit's 136, and for ESLint plain `eslint` (168) was shorter than bykit
  (206). RTK also rewrites the agent's commands automatically through a hook; bykit relies
  on the guidance `bykit init` writes.
- **A warm browser is faster in agent-browser.** Once a page is open, agent-browser answered
  in about 40–45 ms and `page --session` 0.2.4 in about 60–70 ms. 0.2.5 reads the title and
  text in one browser round trip instead of two; its warm latency has not been re-measured
  on an idle machine yet. agent-browser can also drag and use several tabs.
- **Every browser start costs time.** Each `shot` call, and each `page` call without
  `--session`, starts a browser: about 1.5–2.8 s per call in these runs. For the
  four-screenshot task agent-browser was a little faster (2.4 s against 2.8 s).
- **`shot` prints more than a script.** It reports every file and element box: 221 tokens
  read back in the benchmark, where a Playwright script printed 5.
- **`diff` is slower than `git diff --stat`** (165 ms against 84 ms for 60 files in 0.2.3),
  because it needs `git status` and the line counts. 0.2.5 runs two git commands instead of
  three, which an old/new comparison showed as only a small gain.
- **`rg` was a little faster than `find`** (114 ms against 150 ms for 1,600 hits in 0.2.3).
  0.2.5 searches with a fixed thread pool and was about 1.5× faster than 0.2.4 on the same
  workspace (old and new taking turns, identical output); it has not been timed against
  `rg` again yet.
- **Paging costs a call.** `find` page 1 and `read --outline` page 1 are summaries: for
  1,600 hits page 1 holds 4 % of them, for 205 declarations 18 %. `--page 2` or `--all`
  gets the rest. This keeps a 40,000-character dump out of the context, but it is one more
  call when the agent needs everything.
- **Little gain over a good built-in edit tool.** For an agent whose own edit tool is
  already efficient (Claude Code), `bykit edit` saves little per edit; the win is ending
  script-based edits and their failures.
- **Estimates.** The page-probe figure on the real repository keeps each script's
  `evaluate` body and drops only the boilerplate, so it is an upper bound; scripts with
  loops or several evaluates save less.
- **Measured on Windows only.** Both comparison scripts have only been run on Windows 11.
  Linux and macOS start processes faster, so the gaps to Python and Node may be smaller
  there.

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

`page` and `shot URL` use an installed Edge, Chrome or Chromium (set `BYKIT_BROWSER`
for another one); nothing is downloaded.

## Commands at a glance

| Group | Command | What it is for |
|---|---|---|
| Change files | `edit` | Exact edits from a raw patch or JSON plan; all or nothing, every failure listed at once with the closest line |
| | `replace` | Literal or regex rename across files; dry run unless `--apply` |
| Read and search | `read` | Whole file if small; else outline, a line range, or one declaration by `Class.method` |
| | `find` | Ignore-aware search, paged, with a per-directory summary |
| | `diff` | One row per changed file, or one file's unified diff |
| Data | `json` | Query and edit JSON/JSONC (YAML/TOML read-only) keeping formatting; locale comparisons |
| | `sql` | Read-only SQLite queries; tables with row counts |
| Browser and images | `shot` | Inspect, compare and crop PNGs, or capture a URL in several themes and sizes |
| | `page` | A live page's text, HTML, script result and console, after clicks, fills and key presses; `--session` keeps the page open between calls |
| | `serve` | Static server for fixtures on 127.0.0.1 |
| Processes | `run` / `check` | Run a command with a deadline; show errors, keep the full log |
| | `port` | Who listens on a port; `--kill` frees it |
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

Anchors must match exactly once, or at least once with `all`. Edits to the same
file run in plan order. CRLF file contents are compared as LF; write anchors
with `\n`. Empty anchors and ambiguous/missing matches fail with exit 2.
`create` requires a nonexistent file unless `overwrite: true`; parent directories
must exist. All edits validate before any write, then outputs and rollback copies
are staged in each destination directory. Write failures restore earlier files.
Each file prints `path  +A -R lines` using a line diff.

Configured formatters receive matching touched files as separate arguments after
the configured command. Formatter output is captured; failure exits 1 and reports
that edits were written. Original encoding and newline style are restored after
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
globs respect ignore rules. Binary and unsupported-encoding files are skipped.

### find

*Replaces:* `grep -rn`/`rg` runs whose output fills the context.

```sh
bykit find 'TODO|FIXME' src --glob '*.rs'
bykit find needle . -i --type rust --count
bykit find 'literal[' . -F --files
bykit find needle . --glob '!*.lock'
```

Regex by default (`--regex` explicitly selects it); `-F`/`--literal` selects
literal matching. Gitignore-aware, including outside Git repositories. Hidden
files and directories are omitted during walks; explicit files can be searched.
Results are sorted/grouped by path with 1-based line numbers; text clips at 200
Unicode characters. `--files` lists files, `--count` prints matching-line counts
per file. `--glob` and `--type` can repeat. No matches prints `no matches` and exits 1.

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
bykit diff --file src/main.rs --budget 8000
```

Sorted Git status rows: `path  XY  +A -R`, rename rows `old -> new`, then
`untracked: N`. Default counts sum staged and unstaged changes; binary textual counts
are zero. `--staged` shows index status/counts only (untracked count still reported).
Positional Git pathspecs filter summary. `--file` exclusively selects one tracked
file's unified unstaged diff, or staged diff with `--staged`; untracked diff is empty.
Works in unborn repositories. Git commands have 30-second deadlines and disable
external diffs/textconv. Git errors/deadlines exit 1. NUL-delimited parsing supports
spaces/tabs/renames; paths decode lossily as UTF-8.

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
bykit json src/locales --set-each '{"de.json": {"Save": "Speichern"}, "fr.json": {"Save": "Enregistrer"}}'
bykit json src/locales/en.json --unused-in src host
```

JSON, JSONC comments/trailing commas (JSON5-compatible), YAML and TOML input;
extension selects parser. Other extensions use JSON. Query defaults to root; values
print as JSON, strings included. Dotted keys/bracket indices are zero-based. A root key
that holds dots (`settings.title`, `Copy link.`) is matched literally first by queries,
`--set path=value` and `--delete`; otherwise the dots walk into objects. Missing/malformed
paths exit 2.

`--keys` lists immediate keys in JSON document order, or array indices. Scalars fail.
`--missing-in` lists sorted recursive dotted/bracket paths, containers included,
missing from another supported file; values are ignored. YAML/TOML key order is
parser-dependent. `--set` parses right side as JSON, else string; parent must exist,
final object keys may be new, array index must exist. `--delete` removes existing
key/element; array indices shift. Root mutation is rejected. Mutation/missing modes
are mutually exclusive and cannot combine with query/keys. `--set-each` takes a
directory and `{file: {rootKey: value}}` (or `-` for stdin): one call sets root keys in
many files, all or nothing, each file keeping its own formatting. `--unused-in PATHS`
lists the leaf keys that no file under PATHS (ignore files respected, the locale's own
directory skipped) holds as a quoted literal (`"key"`, `'key'` or `` `key` ``), after a
`N of M keys unused in F files` line; keys built at runtime cannot be seen and show as
unused.

JSON/JSONC writes are atomic, preserve key order, detected indentation, compact style,
final newline, encoding/BOM and LF/CRLF. New keys append; deletion keeps remaining
order. JSONC writes discard comments and output strict JSON. YAML/TOML are read-only.

### check and run

*Replaces:* `CMD 2>&1 | grep error | tail -50`, which hides the context of a failure
and loses the rest.

```sh
bykit check
bykit check full --timeout 600
bykit run --timeout 60 -- cargo test
```

`check` selects arbitrary named command arrays from merged `checks` configuration;
default `changed`. Unknown/empty checks exit 2. `run` accepts an argument vector after
`--`; no implicit shell. Both inherit environment/current directory, close stdin,
support Windows package-manager shims, and default to a 300-second deadline.
`--timeout` requires positive integer seconds. Timeout kills descendants and exits
124; other exit codes pass through (signals map to 1), spawn failure exits 1.

Full stdout/stderr goes to unique persistent logs under `%LOCALAPPDATA%/bykit/logs`,
`$XDG_STATE_HOME/bykit/logs`, or OS temp/bykit/logs as fallback. No automatic cleanup.
Only lines containing `error`/`fail`/`✖`/`panicked`/`assert` (case-insensitive), plus
two context lines each side, print within budget. Output ends with log path and exit
code. Failure summaries use stderr. Mandatory log/exit metadata takes precedence
over very small budgets; JSON remains valid. Clipped diagnostics point to full log.
Logs of `pytest`, `cargo test`, `tsc`, ESLint (default `stylish` format) and Vitest
(default reporter) are recognised from their output, so `uv run pytest`, `npx tsc` or
`pnpm vitest run` count too. They print one line per failing test or error with its
reason and location, then the tool's totals; a clean run prints only the totals.
Whenever that summary might hide something (counts that do not add up, several pytest
sessions, a crashed test binary, a compile or collection error, output the tool itself
did not print) the general selection above is used instead. Other runners (jest, `go
test`, ruff, mypy, …) use the general selection.

### read

*Replaces:* `cat` of a large file, or `grep -n` + `sed -n` to cut one function out.

```sh
bykit read src/main.rs
bykit read src/main.rs --lines 10:40
bykit read src/main.rs --outline
bykit read src/main.rs --symbol main
```

Whole-file output when it fits; otherwise an outline and initial lines, with the total
page count in the footer. `bykit read FILE --page 3` returns page 3 of the whole file
with line numbers; `--lines`, `--symbol` and `--outline` page the same way when they
overflow. `--all` prints the whole file. Ranges are inclusive and 1-based. Regex-based outlines cover top-level
TS/JS declarations/exports, Rust declarations, Python functions/classes, and
Markdown headings, with the members of classes, interfaces, TS namespaces, Rust
`impl`/`trait`/`mod` and Python classes indented under them, at any depth.
`--symbol Class.method` selects a member (`Outer.Inner.method` or `a::X::f` when nested;
the last parts of the owner path are enough when unambiguous). TypeScript overload
signatures fold into their implementation (`(+2 overloads)` in the outline; the symbol
block starts at the first signature). A name with several declarations exits 2 listing
the exact selector of each, such as `Engine.open` or `parse#2` (the second `parse`).
Symbols return numbered declaration blocks; Markdown includes subheadings. Symbol
extraction uses simple brace/indentation boundaries, not a language parser: braces
inside strings/comments and complex syntax can confuse it. Missing or ambiguous symbols
exit 2.

### init

```sh
bykit init
```

Finds the current Git repository root. Writes a starter `bykit.json` only when
absent, detects npm/pnpm/yarn/bun and obvious check scripts, and appends SPEC's
agent guidance to existing `AGENTS.md` and `CLAUDE.md`. It refreshes an unchanged
copy of the previous generated block. Existing configuration and customized
guidance are preserved. Repeated runs make no changes.

### shot

*Replaces:* Playwright screenshot scripts, and PIL/numpy code to crop or diff images.

Inspect, compare or crop PNG screenshots (`bykit shot a.png`, `--compare b.png --out
diff.png`, `--crop x,y,w,h --out c.png`), or capture a page: when the first argument is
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
print `N files in DIR` once and then file names only. Errors: no browser found, cannot
load URL, selector not found, timed out.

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
```

Reads a live page in the same headless browser `shot` uses. Order: load, the actions
in the order they are given, `--wait-for`, `--wait`, then output. Actions (all
repeatable): `--click CSS` waits for its element, scrolls it into view, focuses and
clicks it; `--fill CSS=TEXT` sets a text field, text area or editable element the way
typing would (frameworks see the change); `--press KEY` sends a key (`Enter`, `Tab`,
`Escape`, arrows, a single character) to the focused element. The first line is `title · final URL · W×H`, followed by one
section per request: `--console` (console calls, uncaught exceptions and browser log
entries such as failed requests, one line each with `(file:line)`; the automatic
favicon request is left out), `--eval JS` (promises are awaited; strings print raw,
other values as compact JSON), `--html CSS` (outerHTML) and `--text [CSS]` (innerText,
the whole body without a selector). With none of these, `--text` is the default.
Errors: no browser, cannot load URL, a selector that matches nothing, a script that
throws, timed out.

`--session NAME` keeps one headless browser and one tab running between calls, so
follow-up calls skip the browser start and act on the page as it is, without a reload:

```sh
bykit page --session app http://127.0.0.1:5173/ --click '#save'   # starts the session
bykit page --session app --text .toast --console                  # same tab, no URL, no reload
bykit page --session app --close
```

The session lives under bykit's state directory (its own profile, never yours), takes one
call at a time, and closes itself after 15 minutes without a call. `--console` then shows
only messages from the current call. Details: SPEC.md, `page --session`.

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
snapshot cannot be read; `--kill` exits 1 and names any child it could not stop.
Linux reads `/proc`; macOS uses
`lsof` and `ps`. Every helper program has a 15-second deadline.

### serve

*Replaces:* ad hoc Node or Python servers written to open a test fixture in a browser.

```sh
bykit serve temp/fixture              # free port; the URL is the first line
bykit serve dist --port 4173
bykit serve temp/fixture --for 60     # stop after 60 seconds
```

A static file server for fixtures, for `shot` and `page`: 127.0.0.1 only, `GET` and
`HEAD`, `index.html` for directories (a directory without a trailing slash redirects),
common MIME types, `Cache-Control: no-store`. Paths that leave the directory (`..`,
encoded or not, backslashes, drive letters, symlinks pointing outside) answer 404 or
400. The URL and a `serving DIR` line are printed at once; it runs until stopped, or
for `--for SECONDS` and then prints the request count. It does not compile anything:
point it at built output or plain files.

### stats

*Shows:* how often each command ran, how much output it saved, and why edits failed,
from a local log with no file contents, paths or arguments.

```sh
bykit stats
bykit stats --since 7d --json
```

Per-command call count, output characters, truncated characters saved, and
failures; failed `edit` calls also show why, e.g. `(not_found 3 · multiple_matches 1 ·
schema 1)`. `--since` accepts integer days (`d`), hours (`h`), or minutes (`m`).
Corrupt/incomplete log lines are skipped. The report excludes its own invocation,
which is appended afterward.

## Shared behavior

Displayed paths use forward slashes on every platform; filesystem access is unchanged.
Empty results are explicit: JSON `--missing-in` prints `0 missing`, `--keys`
prints `0 keys`, replacement prints `0 matches`, empty edit plans print `0 files`,
read prints `0 lines` (outline: `0 declarations`), and empty file diffs print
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
commands never page. For budgets too small to fit the footer (plus JSON framing),
the footer takes precedence. JSON is always valid: one object with `output`
(string), `page`, `pages`, `total` (where known) and `truncatedChars` (integer; `page`
is `"all"` under `--all`; `partial: true` when a find scan stopped early; `run`/`check`
keep `output` and `truncatedChars` only). In JSON mode `stats` puts its serialized
per-command object in `output`; parse that string for numeric fields. Truncation
hints live inside `output`. Errors use the same format on stderr; successful
results use stdout. Exit codes: 0 success, 1 operation failure, 2 invalid input.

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
`decision` configuration is recognized but reserved for a later wave.
Text writes preserve LF/CRLF style and UTF-8 BOM, or BOM-marked UTF-16 LE/BE.
New files are UTF-8 with LF. Mixed-newline files use CRLF when any CRLF exists.
Other encodings are rejected for edits/reads. Each replacement is atomic via a
same-directory temporary file. Multi-file validation/write failures roll back;
multi-file commits are not crash-atomic filesystem transactions. Concurrent
external writers and destructive formatters cannot be locked out by this CLI.

Every parsed subcommand logs `{ts, cmd, cwdHash, exit, outChars, truncatedChars, ms, page}`
(plus `reason` for a failed `edit`) unless `stats.enabled` is false. `ts` is Unix
seconds; `ms` is elapsed milliseconds; `page` is the requested page number, `"all"`, or
null for `run`/`check`/`serve`.
Help, version and argument parse errors are not logged.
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
