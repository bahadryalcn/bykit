# bykit — contract (v0)

One fast command-line tool that coding agents (Claude Code, Codex, Grok, any shell-using
agent) can use for common file tasks. Goal: fewer tool calls,
far less output in the model's context, no CRLF or formatting churn.

Measured need (4 days, one machine): Codex 33,470 shell commands returned ~100M tokens;
46% search/read, 20% verification, 10% git read, 6.5% hand formatting, 6% data
inspection by script, 4% source edits by script. Claude: 47% search/read, 23% edits by
script/heredoc.

## Principles

- Display paths with forward slashes on every platform (display only).
- Empty find results print `no matches` on stderr and exit 1, including files/count
  modes. Other empty results exit 0: replace `0 matches`, JSON missing-in
  `0 missing`, JSON keys `0 keys`, edit `0 files`, read `0 lines`, outline
  `0 declarations`, file diff `no changes`.

- Single static Rust binary, fast start (called thousands of times a day). Windows,
  macOS, Linux.
- Stateless and permission-free: files and shell only. No screen, input, network
  credentials or device control (those stay in the host app, e.g. bycoda).
- Every command pages its output (page size = budget: default 4,000 chars,
  `--budget N`, config override). Pages split on line boundaries and each page fits
  the budget including its footer; a single line longer than a page is clipped with
  `…`, never split. `--page N` (1-based, default 1) selects a page; out of range exits 2
  with `page N out of range (M pages)`. With more than one page the footer is one line,
  `page 1/7 · <summary> · next: --page 2` (`next` omitted on the last page); `find`
  adds a second line (below). Order is deterministic so page 2 continues page 1, but
  pages can shift if files change between calls. `--all` disables the budget and paging:
  the first line is a header (`412 matches in 63 files, ~38,000 chars` for find,
  `~38,000 chars` for the others; omitted under `--json`) followed by the full output.
  `--all` conflicts with `--page` (exit 2). `run`/`check` do not page (see below).
- Plain, compact text output by default; `--json` for machines (adds `page`, `pages`
  and, where known, `total`; `page` is `"all"` under `--all`; `partial` when a scan stopped early).
- Exit codes: 0 ok, 1 command failed (e.g. check failed), 2 usage/input error
  (e.g. an edit anchor did not match). Never print a stack trace.
- Never changes line endings or encoding of a file it did not otherwise touch; keeps the
  existing line ending style (LF/CRLF) and BOM of each edited file.
- Writes are atomic (temp file + rename in the same directory).
- Every parsed subcommand appends one line to the stats log (see `stats`); help,
  version and argument parse errors are not logged. Failure to write
  stats never fails the command.

## Configuration: `bykit.json`

Looked up from the current directory upward (project), then the user config dir
(`%APPDATA%/bykit/bykit.json`, `~/.config/bykit/bykit.json`). Project wins per key.
All keys optional.

```json
{
  "budget": 4000,
  "format": { "command": ["pnpm", "exec", "vp", "fmt"], "extensions": ["ts", "tsx", "md"] },
  "checks": {
    "changed": ["pnpm", "check:changed"],
    "full": ["pnpm", "check:web"]
  },
  "decision": {
    "sources": [
      { "id": "clef", "endpoint": "http://127.0.0.1:8080", "model": "clef-flash", "threshold": 0.85 }
    ]
  },
  "stats": { "enabled": true }
}
```

A host app (bycoda) may write this file from its own settings; a user without the host
writes it by hand. Unknown keys are ignored with one warning line.

## Wave 1 commands

### `bykit edit`
Apply many exact replacements across many files in one call. Input as JSON on stdin or
`--file plan.json`:

```json
{ "edits": [
  { "path": "src/a.ts", "old": "exact text", "new": "replacement" },
  { "path": "src/a.ts", "old": "x", "new": "y", "all": true },
  { "path": "src/new.ts", "create": "whole file content" }
] }
```

- Grouped form: `{ "path": "src/a.ts", "changes": [{ "old": "…", "new": "…" }, …] }`
  is the same as one edit per change on that path (each change may set `all`).
- `old` must match exactly once unless `all: true`; zero or multiple matches is an error
  naming the path and the match count. All edits are validated first; nothing is written
  unless every edit applies (all-or-nothing).
- Block form: `{ "path", "from": "first line", "to": "last line", "new": "…" }` replaces
  the text from the start of `from` through the end of the first `to` after it. `from`
  must match exactly once; a missing `to` is an error (naming the line of `from`). An
  anchor that misses says why when it can: a line break where the file has a literal
  `\n` (JSON escaping through a shell), only indentation differs, or which anchor line
  first differs. The agent names a long block by
  its two ends instead of copying it into `old`.
- Line form: `{ "path", "lines": "A:B", "new": "…" }` replaces lines A through B
  (1-based, inclusive, also `A-B`, numbered as `bykit read --lines` shows them); a `new`
  without a final newline gets one when text follows. Later line edits in the same plan
  see the file as earlier edits left it. No anchor text, so no escaping to get wrong.
- Append form: `{ "path", "append": "text" }` adds text at the end of the file,
  inserting a newline first when the file does not end with one.
- `create` fails if the file exists unless `"overwrite": true`.
- After writing, run the configured formatter on the touched files that match its
  extensions (if configured), then print one line per file: `path  +A -R lines`.
- Matching normalises nothing; the agent's `old` is compared against the file with its
  own line endings converted to `\n` for comparison only, and the file's original style
  is written back.

### `bykit replace <pattern> <replacement> [paths/globs…]`
Repository-wide literal (default) or `--regex` replacement, respecting `.gitignore`.
Default is a dry run: print `N matches in M files` and the first matches per file within
budget. `--apply` writes. `--max N` refuses to apply above N matches (default 200).
Keeps line endings like `edit`.

### `bykit find <pattern> [paths…]`
Ripgrep-style search (respect `.gitignore`, `--glob`, `--type`, `-i`, `--regex`
default literal off/on as in rg: pattern is a regex). Output grouped by file:
`path` then `  line: text` (each text clipped to 200 chars). `--files` lists matching
files only, `--count` counts only. Pages like every command; see Bounded search execution.
`--chars N` (default 200) sets the width. A longer line whose first match lies beyond
the visible part (minified code) is shown as `(col N) …window…`, starting a third of the
width before the match; other clipped lines end with `…`. When any line was clipped, a
final line says so and names `--chars N`. `replace` previews use the same window at 200.

### `bykit read <path> [--lines A:B | --symbol NAME | --outline]`
- default: whole file if within budget, otherwise the outline plus first lines; the
  footer gives the total page count (`outline + first lines · 7 pages · full text: --page 1`).
- `--outline`: top-level declarations with line numbers (functions, classes, types,
  exports; TS/JS/Rust/Python/Markdown headings at minimum, regex-based is fine).
- `--symbol NAME`: the declaration block of that symbol.
- `--lines A:B`: that range with line numbers.
- `--page N` (without the modes above): page N of the whole file with line numbers.
  `--lines`, `--symbol`, `--outline` page the same way when they overflow. `--all`
  prints the whole file, unnumbered.
- `--around TEXT [--chars N]`: for minified or very long lines, each occurrence (first
  five) as `match i/n at line L, column C:` with N characters (default 300) on each
  side; `…` marks cut text.

### `bykit init`
In the current repository: write a starter `bykit.json` (detect package manager/check
scripts where obvious), append the agent instruction block (below) to `AGENTS.md`
and/or `CLAUDE.md` if present and not already there. Prints what it changed. Idempotent.

### `bykit stats [--since 7d] [--json]`
Reads the stats log (`%LOCALAPPDATA%/bykit/stats.jsonl` / `~/.local/state/bykit/`):
per command count, total output chars, truncated chars saved, failures.
Each log line: `{ts, cmd, cwdHash, exit, outChars, truncatedChars, ms, page}` — `page` is the
requested page number, `"all"`, or null for commands that never page (`run`, `check`) — no file
contents, no paths, no arguments.

### Bounded search execution

`find` enumerates ignored-aware paths with `ignore::WalkBuilder::build_parallel`,
sorts/deduplicates paths, then searches sorted batches of 64 files with up to eight
workers and `grep-searcher` per file. Enumeration completes before content scanning
so ordering is deterministic. Content scanning runs to the end so the total is known:
every matching line of every file is collected, then paged. `--files` stops at a
file's first match; `--count` counts all matching lines. Binary files stop at NUL;
BOM-marked UTF-16 is decoded by grep-searcher.

The early stop on budget is gone; it is replaced by a 2-second scan deadline, checked
between batches (the first batch always completes). `--all` has no deadline. If the
deadline is hit, results and page count cover only what was scanned and the footer
says `page 1/≥7 · <summary> · scan stopped after 2s, narrow the query` (JSON adds
`"partial": true`). Tests shorten the deadline with `BYKIT_SCAN_DEADLINE_MS`; it is not
a user setting.

Footer summary is `412 matches in 63 files` (`--files`: `63 files`). When there is more
than one page a second footer line groups matches by directory at the first level below
the longest common directory prefix of all matching files, top 4 by count descending
(ties by name), the rest as `other`:
`most: src/features/chat 180 · src/shared/ui 95 · host 60 · other 77`. Files directly
in the common directory are grouped under that directory. Stats' saved-character count
covers output not shown on the requested page.

## Wave 2 commands

### `bykit diff [paths…] [--staged] [--file PATH]`

Uses Git CLI (30-second deadline for each invocation; no external diff/textconv).
Default prints sorted tracked-change rows `path  XY  +A -R`, where `XY` is Git's
two-column porcelain status. Counts sum index and working-tree line changes; binary
changes have zero textual line counts. Renames print `old -> new`. Final line:
`untracked: N` (individual files, including with `--staged`). Optional path arguments
filter status, counts and untracked count using Git pathspec semantics, after `--`.
`--staged` includes only index changes, one-column index status and index counts.
Works before the first commit. Conflicted files retain Git's status code.

`--file PATH` instead prints that tracked file's unified working-tree diff, or index
diff with `--staged`, within the shared budget. This mode selects PATH exclusively;
positional path filters are ignored. Untracked files have no Git unified diff.
No changes is success; outside Git or Git/deadline failure exits 1. Paths are decoded
lossily as UTF-8; Git's NUL-delimited records preserve spaces, tabs and rename fields.

### `bykit json FILE [query]`

Reads JSON, JSONC (`.jsonc`, JSON5-compatible parser including comments and trailing
commas), YAML (`.yaml`/`.yml`) and TOML (`.toml`); other extensions use strict JSON.
Outputs selected value as pretty JSON, including quotes around strings. Absent query
selects the root. Paths use nonempty dotted object keys and zero-based bracket array
indices: `a.b[0].c`, `[0].name`. Literal dots/brackets inside keys cannot be addressed.
Missing paths, malformed paths, invalid data and wrong container types exit 2.

- `--keys`: immediate object keys in document order (JSON/JSONC), or array indices,
  at the optional query. Scalars fail. YAML/TOML parser ordering is not guaranteed.
- `--missing-in OTHER`: sorted dotted/bracket paths present in FILE but absent in
  OTHER, recursively including containers, empty objects and array indices. Values
  are not compared. OTHER may use any supported format. Root itself is not listed.
- `--set path=value` (repeatable): split at first `=`; parse value as strict JSON,
  otherwise store it as a string. `--set '{"k": v, …}'` (an argument that parses as a
  JSON object) sets each entry as a literal root key, so keys may contain dots or
  spaces. All `--set`s apply in one validated write, reported as `updated FILE: N added, M replaced`. Parent containers must exist; final object keys can be added or
  replaced. Array indices must already exist (no sparse growth or append).
- `--has KEY` (repeatable): FILE may be a directory, read as its data files. One line per
  key, `"KEY": all N` or `"KEY": missing in a.json, b.json`, after a summary line. A
  literal root key is tried first (locale keys contain dots), then a path. A file that
  cannot be parsed (for example one left with merge markers) is listed as unreadable and
  counts as missing every key.
- `--delete path`: remove existing object key or array element (later indices shift).
  Root mutation/deletion is rejected. Mutations and `--missing-in` cannot combine
  with queries/`--keys`, or with each other.

JSON/JSONC mutations validate fully before writing, then use existing same-directory
atomic write and concurrent-change detection. `serde_json` preserve_order retains
object order; deletes preserve remaining order, new keys append. Preserve indentation
from first indented line (including tabs); unindented input stays compact. Preserve
trailing-newline presence, LF/CRLF, BOM and supported encoding. JSONC writes produce
strict JSON: comments/trailing commas are not retained. YAML/TOML are read-only;
mutation attempts exit 2 without writing.

### `bykit check [name] [--timeout SECONDS]`
### `bykit run [--timeout SECONDS] -- command [args…]`

`check` runs the named `checks` command array from merged `bykit.json`, default
`changed`. Arbitrary check names are accepted; unknown names or empty commands exit
2. Runs from invocation directory, with inherited environment and closed stdin.
`run` executes its argument vector directly (no implicit shell); shell syntax requires
an explicit shell command. Windows PATH resolution supports `.exe/.com/.cmd/.bat`.

Deadline defaults to 300 positive integer seconds; `--timeout` overrides it. Timeout
kills the command tree (Windows taskkill; Unix process group) and exits 124. Normal
exit codes pass through; signal-only termination maps to 1. Spawn failures exit 1.

Full stdout/stderr share a unique `run-*.log` in `%LOCALAPPDATA%/bykit/logs` on
Windows, `$XDG_STATE_HOME/bykit/logs` when set elsewhere, otherwise OS temp/bykit/logs.
Logs remain after completion and failures; no automatic rotation. Streams may
interleave, as with a shared shell redirect. Git's internal captures use separate
temporary stdout/stderr files so warnings never become status records.

Terminal output selects diagnostic lines in two tiers, each with two preceding lines.
Lines that state a failure (strong, six following lines): `above baseline`,
`(baseline N`, `"exitCode": 1`-style and `"success": false` JSON fields, `error TS…`,
`error[E…]`, `error:`/`fatal:` at line start, `panicked at`, `FAIL`/`FAILED`,
`FAIL: `/`ERROR: ` (unittest), `Traceback`, an exception line (`Error: …`,
`TypeError: …`, `AssertionError [CODE]: …`), `not ok`, `ℹ fail N`, `✖`, cargo's
`failures:`/`error: test failed`, a nonzero count of failed/errors/regressions/increases
(optionally qualified by type/test/new/lint/build/compile/suite; "baselined errors" and
"case 1 handles error" are not counts), exit-code and deadline messages. Lines that only
mention `error`/`fail` as words (weak, two following lines) get at most a quarter of the
budget when strong hits exist; zero counts ("0 failed", "no new findings") and phrases
like "error handling" are not hits. A passing test line (`ok …`, `✔`, `✓`, `PASS`,
`… ok`) is never a hit. Hits that differ only in digits print once with `(×N similar)`.
A strong hit whose context does not fit still shows its own line. Chosen lines print in
log order with `…` between gaps, so a failure in the middle of a long log is not
crowded out. Unrelated output stays in
the full log. The last eight lines of output (each clipped to
200 chars, trailing blank lines dropped) are always shown, after `… last lines:` when
diagnostics precede them, so a runner's final summary survives a full budget; diagnostics
use the budget left after them. Output ends with `log: PATH` and `exit: N`
(plus deadline notice for 124). Failure summaries use stderr; success uses stdout.
The shared budget/JSON wrapper applies; log path and exit status take precedence
when even mandatory metadata cannot fit, like the shared truncation footer.
Clipped diagnostics say `… more (see full log)`; log contents never enter stats.
`run`/`check` never page and reject `--page` (exit 2). With `--all` the whole captured
output replaces the selection above (header line `~N chars` first, still ending with
`log:` and `exit:`).

## Wave 3 commands

### `bykit sql DATABASE [query] [--schema]`
Read-only SQLite (bundled; no `sqlite3` install needed). The database opens read-only,
a statement SQLite reports as able to write is refused before it runs (exit 2), one
statement per call, and each query stops after 5 s with a "narrow it" error (exit 1).
- no query: `N tables and views`, then `name  R rows` (`1 row`) per table/view; a table
  too slow to count shows `rows not counted (too slow)` instead of failing the listing.
- `--schema [table]`: CREATE statements, one per line.
- query: `col | col` header, rows (cells clipped to 200 chars, newlines flattened,
  `NULL`, `<blob N bytes>`), then `R rows`. Pages like every command.

### `bykit shot IMAGE.png [--compare OTHER.png [--out diff.png] [--tolerance 8] | --crop x,y,w,h --out OUT.png]`
PNG only (screenshots). Plain: `W×H px`, the four main colors with shares (antialiasing
merged), transparent share, and, for images of at least 200×200 px, a note when 98 % or
more is one color (blank capture; a small solid crop is expected). `--compare`:
`identical`, `sizes differ`, or `N pixels differ (P%)`, the changed region's box and the
main colors of the changed pixels before → after; `--out` writes a diff image (changes
red, the rest dimmed). `--crop x,y,width,height` (not x1,y1,x2,y2) writes the region to
`--out` and echoes the box. Writes are atomic.

## Later: `ask`, `wait`, `mv`

## Agent instruction block (written by `bykit init`, used by hosts)

```
Use bykit when available and suitable for the operation.
Otherwise use a suitable tool, including read-only Python, Node or shell commands.
For authorized edits, patches and scoped scripts (including heredocs) are fine.
Preserve encoding, line endings and unrelated edits, and review the diff after writing.
`bykit read` for big files,
`bykit diff` for long diffs, `bykit run -- <cmd>` for long command output,
`bykit find` for searches that may return many results (usage counts,
repo-wide scans, before a bulk change), `bykit edit`/`replace` for multi-place
edits, `bykit json` for JSON (`--has` checks keys across locale files), `bykit sql` for SQLite, `bykit shot` for screenshots.
Output is paged: narrow by path first, then
`--page N`; `--all` only when the task needs every result.
```
