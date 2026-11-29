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

#### Raw patch input

Input that does not start with `{` is a raw patch: plain text with no JSON escaping, in
which the context is written once. Each `*** ` line opens a section; every section line
until the next `*** ` line belongs to it. Blank lines before the first header are ignored;
any other text there is an error.

```text
*** src/a.ts
@@                          (optional header, also `@@ -8,3 +8,3 @@`; starts the next hunk)
 context line               (leading space: kept)
-removed line               (leading `-`: must exist, deleted)
+added line                 (leading `+`: inserted; a bare `+` is a blank added line)
@@
 next hunk of the same file
-old
+new
@@ old
exact text, may start or end mid-line, may span lines
@@ new
replacement
@@ end
@@ old all
every occurrence of this text
@@ new
is replaced
@@ end
*** append src/a.ts
text added at the end of the file
*** create src/new.ts
whole file content
```

- `*** PATH` starts line hunks for an existing file. A hunk's old text is its context
  and `-` lines, in order; its new text is its context and `+` lines. The old text must
  match whole lines exactly once in the file (add context lines to make it unique), and
  is replaced by the new text. An empty line in a hunk is a blank context line; any other
  first character than ` `, `-`, `+` is an error. A line starting `@@` between hunk lines
  ends the current hunk and starts the next one; a `@@` header before any hunk line (for
  example `@@ -8,3 +8,3 @@` copied from a unified diff, whose numbers are ignored) or a
  repeated `@@` changes nothing.
- Fragments: inside a `*** PATH` section, `@@ old` (or `@@ old all`) starts exact-text
  replacement. Lines up to `@@ new` are the text to find; lines from `@@ new` to `@@ end`
  are its replacement. This is the JSON `{old, new, all}` form: the text may begin or end
  mid-line, and without `all` it must match exactly once. Joined lines carry no trailing
  newline, so add an empty line before the marker to include one. Inside a fragment only
  the exact lines `@@ new` and `@@ end` are markers, and after `@@ new` an exact `@@ old`
  or `@@ old all` line closes the fragment and starts the next one; everything else,
  including lines starting `+`, `-`, `@@` or `*** `, is text. An empty `@@ old` text or
  a last fragment with no `@@ end` is an error. Hunks and fragments may alternate within
  one section.
- `*** create PATH` creates a file whose content is the following lines verbatim (each
  ends with a newline; no prefix characters; `@@` lines are content) until the next
  `*** ` line. `*** append PATH` is the append form with the same content rules. Both
  need a path. Create fails if the file exists, as with the JSON `create`.
- Items apply in patch order and see earlier results; validation, all-or-nothing writing,
  line-ending and BOM preservation, formatting and the per-file summary are those of the
  JSON plan. A trailing `` on any patch line is ignored. An empty patch (no hunk,
  fragment, create or append) is an error.

### `bykit replace <pattern> <replacement> [paths/globs…]`
Repository-wide literal (default) or `--regex` replacement, respecting `.gitignore`.
Default is a dry run: print `N matches in M files` and the first matches per file within
budget. `--apply` writes and prints the header `N matches in M files (applied)` plus one
line per file, `path: COUNT`, without the replaced text. `--max N` refuses to apply above
N matches (default 2000).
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
- `--outline`: declarations with line numbers (functions, classes, types, exports;
  TS/JS/Rust/Python/Markdown headings at minimum, regex-based is fine). Members of a
  class, interface, TS `namespace`, Rust `impl`/`trait`/`mod` or Python class are listed
  indented under their container, two spaces per level at any depth, as `LINE: signature`
  trimmed and clipped to 110 characters: TS/JS methods, properties, getters/setters,
  constructors and `#private` names with any of `public/private/protected/static/readonly/
  async/override/abstract/declare/accessor`, and `export`ed `function/const/let/var/type/
  enum` in a namespace; Rust `fn` (including `fn new`), `const`, `type`, `struct`, `enum`,
  `static`; Python `def`/`async def` and class-body assignments. A container inside a
  container (a nested class, namespace, `mod`, `trait` or `impl`) opens a new level. A Rust
  `impl<T> Trait for Type` is named `Type`. In TS files, overload signatures (a line with
  `(`, ending in `;`, without `{`) directly followed by a declaration of the same name and
  owner fold into it, shown as `  (+N overloads)`.
- `--symbol NAME`: the declaration block of that symbol. A name matches a top-level
  declaration first and a member only when no top-level one has it; `Owner.name` (or
  `Owner::name`) selects a member, where Owner is the container path joined with `.`
  (`Outer.Inner.run`, `store::Disk::open`); when no owner path matches exactly, one that
  ends with it does. `NAME#N` selects the Nth (1-based) of several matches. A name that
  still matches several declarations exits 2 listing up to eight as `LINE: selector`, where
  the selector is `Owner.name` when that is unique among them, else `Owner.name#N` or
  `name#N`. A container's block includes its members; an implementation's block starts at
  its first overload signature.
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
Each log line: `{ts, cmd, cwdHash, exit, outChars, truncatedChars, ms, page, reason?}` — `page`
is the requested page number, `"all"`, or null for commands that never page (`run`, `check`,
`serve`); `reason` is present only on a failed `edit`: `not_found`, `multiple_matches`,
`schema`, `exists`, `io` or `other`, from the first error line — no file contents, no paths, no
arguments. The text report appends the reasons per command, most frequent first:
`(not_found 3 · schema 1)`; `--json` adds a `reasons` map.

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
indices: `a.b[0].c`, `[0].name`. When the root is an object holding a key equal to the
whole text (locale keys such as `settings.title` or `Copy link.`), that literal root key is
used instead; this applies to the query, `--set path=value`, `--delete` and `--has`. Keys
deeper than the root that contain dots or brackets cannot be addressed.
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
- `--set-each JSON`: FILE is a directory; JSON (or `-` for stdin) is
  `{"de.json": {"Key": "text"}, "fr.json": {…}}`. Each entry sets literal root keys in
  that file (relative to FILE, no `..` or absolute paths; the file must exist and be
  JSON/JSONC) exactly as a JSON-object `--set` does, keeping its indentation, key order,
  newline style, BOM and encoding. Every file is parsed and rendered before any is
  written and the writes roll back together on failure. Output: `updated N files: A added,
  R replaced`. It cannot combine with the other json modes.
- `--has KEY` (repeatable): FILE may be a directory, read as its data files. One line per
  key, `"KEY": all N` or `"KEY": missing in a.json, b.json`, after a summary line. A
  literal root key is tried first (locale keys contain dots), then a path. A file that
  cannot be parsed (for example one left with merge markers) is listed as unreadable and
  counts as missing every key.
- `--unused-in PATH…` (one or more): the leaf keys of FILE (strings, numbers, arrays;
  objects are walked, keys joined with `.`) that no file under the paths holds as a quoted
  literal: `"key"`, `'key'` or `` `key` `` with the quote right before and after. The walk
  respects ignore files like `find`, skips binary files and every file in FILE's own
  directory (other locales hold the same keys). Output: `N of M keys unused in F files (only
  quoted literals count; keys built at runtime show as unused)`, then one key per line in
  document order. It cannot combine with the other json modes.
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

Runner summaries. Before the generic selection below, the log (not argv, so `uv run pytest`,
`python -m pytest` and `cargo test -p x` all qualify; logs over 64 MiB are skipped) is
tested for a pytest, `cargo test`, `tsc`, ESLint or Vitest shape (the last three are described
after this paragraph). pytest: a final `N failed, M passed … in Xs`
line (with or without the `=` banner) plus the `short test summary info` section. cargo: one
or more `test result:` lines. The summary prints one line per failure, then the totals, then
the usual `log:`/`exit:` footer (exit code, `--all` and budget handling are unchanged):
`FAILED id - reason` (pytest keeps `FAILED`/`ERROR`; a reason pytest clipped with `...` is
restored from the `E` line of the ONE failure section whose title is exactly that test
(`name`, `Class.name`, or `ERROR at setup of`/`teardown of` + that for errors); with no
match or several sections of the same title (the same test name in two modules) the reason
stays as pytest printed it, never borrowed from another section) and
`FAILED name: panic message | left: … | right: …` (cargo: the message lines of the test's
`---- name stdout ----` block joined with ` | `, at most five, or the first two output lines
for doctests; no block means the bare name). Each line clips at 240 chars. Totals: pytest's
own line; cargo one line summed over EVERY `test result:` line, `test result: FAILED. P
passed; F failed; I ignored` plus ` (N test binaries)` when there is more than one, followed
by `error: test failed, to rerun pass …` when present. A clean run (exit 0) is the totals
line and footer only, and only when every other line is the runner's own chatter (cargo:
`Compiling`, `Running`, `running N tests`, `test x ... ok`, dots; pytest: the `test session
starts` banner, `platform`/`rootdir`/`plugins`/`collected N items` header lines, progress
lines and `PASSED` lines). A warning, a captured print, a warnings summary or any line from
another command, before or after the totals, takes the generic path instead. Further generic
fallbacks: pytest with more than one totals line or `test session starts` header (several
sessions, e.g. `pytest a; pytest b`); cargo with more than one `error: test failed` line,
any `error: N targets failed` line, any `process didn't exit successfully` line (a crashed
test binary prints no `test result:`), or a nonzero exit while the summed failed count is 0.
The runner summary is used ONLY when
the failures extracted equal the runner's own count (pytest: failed + errors; cargo: the
summed failed count, taken from the `failures:` name lists). Otherwise — compile errors, no
`test result:`, pytest collection errors (`ERROR collecting`, `during collection`), a
missing summary section, a panic outside a test, a nonzero exit with nothing failed, any
count mismatch or unknown format — the generic path below runs unchanged. Failures that
exceed the budget are cut after the first fitting ones (at least one is always listed) with
`… N more failures in the log` (cargo: `failed tests`); the totals always print.

`tsc`, ESLint and Vitest follow the same rules (shape of the log, never argv; summary only when
the extracted counts equal the tool's own; otherwise the generic path below runs unchanged;
the same budget cut, with `… N more errors|problems|failed tests in the log`; ANSI colour
escapes are ignored when matching). A log is tried as pytest, then cargo, then tsc, ESLint,
Vitest.
- `tsc` (plain output, the format used when piped, no `--pretty`): every non-blank line must be
  `file(line,col): error TSnnnn: message` or a message-chain continuation (text indented by at
  least two spaces, no tab, under a diagnostic; at most 8 per diagnostic; not a stack-trace
  `at …` frame, not a line that reads as another tool's error such as `Error: …`, `error …:`,
  `panic`, `Traceback`, and not a `path:line:col` location), the exit code must
  be nonzero, and there must be at least one diagnostic. tsc prints no total in this format,
  so the diagnostics themselves are the count; a `Found N errors` line, if present, must
  equal it. Output groups diagnostics under their file (a new group starts whenever the file
  changes): `file` then `  (line,col) TSnnnn message`, continuation lines joined with ` | `,
  each row clipped at 240 chars (a lone long message gets a visible `…`; a diagnostic with
  continuations that would not fit falls back instead of being cut), then
  `tsc: N errors in M files` (M = distinct files).
  Fallbacks: a continuation that breaks the rules above, any other line (a diagnostic without a file such as `error TS5058:`, a trailer from
  another command, `--pretty` output, `Found` that disagrees), exit code 0, or no diagnostic.
  A clean `tsc` run prints nothing, so there is nothing to summarize.
- ESLint, default `stylish` formatter: a non-indented file line, indented `line:col  severity
  message  rule` rows, then `✖ N problems (E errors, W warnings)` and optionally the
  `N errors and M warnings potentially fixable with the `--fix` option.` line. Output keeps
  the file line, then one row per problem, `  line:col severity message (rule)`, then the
  `✖` line and the fixable line as printed. Used only when every file line has at least one
  row, the rows equal N and match E and W, there is exactly one `✖` line, nothing but the
  fixable line follows it, and the exit code agrees (errors > 0 ⇔ nonzero). Warnings-only runs
  (exit 0) qualify and list every warning. Fallbacks: no `✖` line (a crash, a config error,
  other formatters), a file line without rows (stray output), any count mismatch, extra
  lines such as `ESLint found too many warnings`, an exit code that disagrees. A clean run
  prints nothing.
- Vitest, default reporter: one `Test Files …` and one `Tests …` line, `Failed Tests N`
  banner and ` FAIL  file > suite > test` blocks. Output: `FAIL id (line:col): message`
  (the location is the first `❯ file:line:col` under the block when it names the same file;
  the message is the block's lines up to the first blank line or `❯` line, at most three,
  joined with ` | `; the `Expected`/`Received` and diff bodies are left in the log), then the
  `Test Files` and `Tests` lines trimmed. Used only when the FAIL blocks equal the `Tests`
  failed count and the banner's N, their distinct files equal the `Test Files` failed count,
  and the exit code is nonzero. Every line is validated: before the banner only blank lines,
  `RUN v…` and `✓`/`❯`/`×`/`↓` file, suite and test rows; in the section only blanks between
  blocks, each block ending in its in-order `⎯…[k/N]⎯` separator (block bodies are free text);
  between `Test Files` and `Tests` only blanks; after `Tests` only blanks, `Start at` and
  `Duration`. Anything else (an indented crash, stderr, another command's failure) falls back.
  Fallbacks: any other banner (`Failed Suites`, `Unhandled
  Errors`, `Startup Error`), `Tests  no tests`, several `Test Files`/`Tests` lines, a mismatch.
  A clean run (exit 0, zero failed, no other banner) is the two totals lines and footer only,
  and only when every other line is `RUN v…`, blank, a `✓ file (N tests)` line, `Start at` or
  `Duration`; console output (`stdout | …`) or any other line takes the generic path.
Not summarized, so they take the generic path: jest, `go test`, ruff, mypy, `tsc --pretty`,
Vitest reporters other than the default, ESLint formatters other than `stylish`.

Terminal output selects diagnostic lines in two tiers, each with two preceding lines.
Lines that state a failure (strong, six following lines): `above baseline`,
`(baseline N`, `"exitCode": 1`-style and `"success": false` JSON fields, `error TS…`,
`error[E…]`, `error:`/`fatal:` at line start, `panicked at`, `FAIL`/`FAILED`,
`FAIL: `/`ERROR: ` (unittest), `Traceback`, an exception line (`Error: …`,
`TypeError: …`, `AssertionError [CODE]: …`, `Uncaught Error: …`; the exception name starts
the line, also after indentation or pytest's `E` prefix as in `E       TypeError: …`; an
exception name in the middle of a line is not a hit), `not ok`, `ℹ fail N`, `✖`, cargo's
`failures:`/`error: test failed`, a nonzero count of failed/errors/regressions/increases
(optionally qualified by type/test/new/lint/build/compile/suite; "baselined errors" and
"case 1 handles error" are not counts), exit-code and deadline messages. Lines that only
mention `error`/`fail` as words (weak, two following lines) get at most a quarter of the
budget when strong hits exist; zero counts ("0 failed", "no new findings") and phrases
like "error handling" are not hits. A passing test line (`ok …`, `✔`, `✓`, `PASS`,
`… ok`) is never a hit. Hits that differ only in digits print once with `(×N similar)`;
the first five distinct folded hits of each group still print as bare lines (no context)
so a handful of failing test names stay visible, and when more are folded the count reads
`(×N similar, M more in log)`. Identical repeats are only counted. A folded hit is still
the preceding context of the next distinct hit, so a new error message keeps its `FAIL …`
header.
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

#### `bykit shot URL --out a.png [--size 1280x900[,800x900]] [--theme light|dark[,…]] [--selector CSS] [--wait MS] [--wait-for CSS] [--full-page] [--reduced-motion] [--timeout 30]`
URL is `http://`, `https://` or `file://`; `--compare` and `--crop` are refused. Runs the
first Chromium-family browser found (`BYKIT_BROWSER`; Windows: Edge, Chrome under
Program Files / LocalAppData; macOS: Chrome, Edge, Chromium app bundles; else
`google-chrome`, `chromium`, `microsoft-edge`… on `PATH`) headless with a temp profile, one
session for all files, force-killed with its process tree on exit, error or `--timeout`
(exit 1, `timed out after Ns`). Transport: DevTools protocol over a websocket on
`--remote-debugging-port=0`, located through the profile's `DevToolsActivePort` file
(`--remote-debugging-pipe` needs inherited fds 3/4, unavailable to Rust's `Command` on
Windows); 127.0.0.1 only, lifetime of the profile. Per file: `Emulation.setDeviceMetricsOverride`
(scale 1, not mobile), `setEmulatedMedia` (`prefers-color-scheme`, `prefers-reduced-motion`),
navigate, wait for `load`, then `--wait-for` (polled until it matches), then `--wait`.
`--selector` scrolls the first match into view and clips to its box; `--full-page` clips to
the content size; neither: the viewport. Files: one per theme × size, in that order;
`--out a.png` gives `a.png` for one combination, else `a[-theme][-width].png` (theme part
only with 2+ themes, size part only with 2+ sizes; `-WxH` if two sizes share a width),
e.g. `a-dark-1280.png`. Output: one line per file, `path: W×H px`, plus
`· CSS at x X, y Y, W×H` (page CSS pixels) with `--selector`. Errors: no browser (exit 2),
`cannot load URL: <net error>`, `selector not found: CSS`, element with no size,
invalid `--size`/`--theme`/selector (exit 2).

## Wave 4 commands

### `bykit page URL [--text [CSS]] [--html CSS] [--eval JS] [--console] [--click CSS]… [--size WxH] [--theme light|dark] [--wait MS] [--wait-for CSS] [--timeout 30]`
Same browser, discovery, transport and cleanup as `shot URL`; one `--size` and at most one
`--theme`. With `--console`, `Runtime.enable` and `Log.enable` run before navigation.
Order: emulate, navigate and wait for `load` (earlier events dropped), each `--click` in
order (polled until the first match exists, then `scrollIntoView`, focus and `click()`, then 50 ms
for handlers), `--wait-for`, `--wait`. Output, one section after another:
- `TITLE · FINAL_URL · W×H` (`(no title)` when empty);
- `--- console: N ---` and one line per `Runtime.consoleAPICalled` (`type: args`),
  `Runtime.exceptionThrown` (`exception: first line of the description`) and
  `Log.entryAdded` (`level: text`), each with ` (file:line)` when known, newlines
  flattened, clipped to 400 characters; the browser's own `favicon.ico` request is skipped;
- `--- eval ---` and the `Runtime.evaluate` result (`returnByValue`, `awaitPromise`):
  strings raw, `undefined`, other values compact JSON, unserializable ones by description;
- `--- html CSS ---` and the first match's `outerHTML`;
- `--- text CSS ---` (or `body`) and its `innerText`, trailing whitespace trimmed.
Without `--text`, `--html`, `--eval` and `--console`, `--text` is implied. Errors: not a URL,
an invalid selector, `--text`/`--html` matching nothing (exit 2); `--click CSS: no element
matched within Ns`, `page script failed: …`, cannot load URL, timed out (exit 1).

#### Page actions: `--click CSS`, `--fill CSS=TEXT`, `--press KEY` (all repeatable)
Actions run in the order they appear on the command line, mixed freely (`--fill '#q=bykit'
--press Enter --click '#go'`), after navigation (or, in a session without URL, on the
current page) and before `--wait-for` and `--wait`. Each action first waits, like
`--click`, until its selector matches (`--press` needs none) within `--timeout`.
- Clicking also focuses the element.
- `--fill CSS=TEXT`: split at the first `=` outside `[...]` and quotes, so
  `--fill '[name="q"]=a=b'` fills `[name="q"]` with `a=b`; no such `=` exits 2. The first
  match is scrolled into view and focused; for `input`
  and `textarea` its value is set through the native value setter (so frameworks that
  track the property see it), for `contenteditable` its text; then `input` and `change`
  events are dispatched (bubbling). A match that is none of these: `--fill CSS: not a
  text field` (exit 1). Non-text inputs including checkbox, file, range and color are rejected.
  An empty TEXT clears the field.
- `--press KEY`: `Input.dispatchKeyEvent` keyDown/keyUp to the focused element. KEY is a
  single character or one of `Enter`, `Tab`, `Escape`, `Backspace`, `Delete`, `Space`,
  `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `Home`, `End`, `PageUp`, `PageDown`;
  anything else exits 2 listing the names. A single character is also sent as text
  (`char` event) so it types. 50 ms for handlers after each press, as after a click.
- Errors name the step: `--fill #q: no element matched within Ns`.

#### `bykit shot URL --session NAME` and `bykit shot --session NAME --out a.png`
`shot` accepts `--session NAME` with the same session as `page` (same state dir, lock,
idle clock, ownership checks; it starts the session when none is live). With URL the
session's tab navigates there first, as `page --session NAME URL` does; without URL the
current page is captured with no reload (a session with no page yet: exit 2, as for
`page`). Each file sets its size and theme on the tab; the last one stays in effect until
the next call sets its own (`page` re-applies `--size`/`--theme` on every call). Without
`--session`, `shot` is unchanged.

#### Output of `shot URL` (all modes)
With one file: `path: W×H px` (plus the `· CSS at …` box with `--selector`). With two or
more files written to the same directory: first `N files in DIR`, then one line per file
with the file name only (`card-dark-1280.png: 1280×900 px · CSS at x 24, y 96, 480×320`).
Files in different directories keep full paths. With `--session` a last line says
`session NAME` (`session NAME (new)` when this call launched it).

#### `bykit page --session NAME [URL] [same flags]` and `bykit page --session NAME --close`
Opt-in: without `--session`, `page` is unchanged (one browser per call). NAME is 1-32 of
`A-Za-z0-9_-` (else exit 2). A session is one headless browser with one tab, kept running
between calls so follow-up calls skip the launch and the reload:
- State: `<state>/bykit/sessions/NAME/` (`<state>` = `LOCALAPPDATA` on Windows,
  `XDG_STATE_HOME` elsewhere, else the temp dir, as for `run` logs) holds `profile/`
  (the browser's `--user-data-dir`, never the user's own profile) and `session.json`
  (`{pid, started, target}`: browser pid, its creation time, the tab's target id), and
  `lock`, which bykit never deletes.
- First call (no live session): launch the browser like `page`, but detached (own process
  group, stdin/stdout/stderr null, no console window), so a caller that captures bykit's
  output is not held open by the browser. Then create the tab and write `session.json`.
  If that or starting the watcher fails, the new browser is killed (pid and creation time
  checked) and the call fails.
- Later calls: the session is live when `session.json`'s pid is running with the same
  creation time, that pid owns the listening TCP port named in `profile/DevToolsActivePort`,
  and the websocket there answers `Browser.getVersion`. Then bykit attaches to the
  recorded tab (a new tab if it is gone).
  Anything else (no file, dead or reused pid, a port file naming a port the pid does not
  own) relaunches:
  a matching pid is killed first, the profile is kept, `session.json` is rewritten.
- URL is optional with `--session`: given, the tab navigates there and waits for `load`
  as in `page`; omitted, the tab stays on its current page (no reload) and clicks, waits,
  `--eval`, `--text`, `--html` act on it. Omitted when no session is live (nothing is
  launched) or the tab is still at `about:blank`: `session NAME has no page yet: give a URL`
  (exit 2). `--size`/`--theme` are applied on
  every call (no reload).
- `--console` reports only messages whose timestamp is at or after the start of this call.
- The header line ends with ` · session NAME` (` · session NAME (new)` when this call launched
  the browser).
- One call at a time per session: an exclusive lock on `NAME/lock`; a second call waits
  for it until its own `--timeout`, then `session NAME is busy` (exit 1). A call that gets
  the lock checks that its handle is still the file at `NAME/lock` (Unix: device and inode;
  Windows: volume serial and file index) and otherwise waits on the current file. The lock
  file's modification time is the idle clock; each call refreshes it when it starts and when
  it ends, whether it succeeded or failed.
- Lifetime: until `--close` or 15 minutes without a call. A detached watcher (bykit itself,
  started with the browser) closes an idle browser as `--close` does.
  `BYKIT_SESSION_IDLE` (seconds) overrides 15 minutes, mainly for tests. On Windows the
  browser and watcher break away from the caller's job object; when that job forbids
  breakaway they are started inside it, so the session may not outlive the caller (a job
  closed with kill-on-close ends it) and the next call relaunches.
- `--close`: `Browser.close` over the websocket (only when the recorded pid owns its port),
  then a kill of the recorded pid (only if its creation time still matches) if it is still
  running after 2 s, or at once when the port is not its own; `session.json` and `profile/`
  are removed while the lock is held, the lock file stays.
  Output `session NAME closed`, or `session NAME: not running` (exit 0) when nothing was
  live. `--close` takes no URL and no other `page` flag (exit 2); it waits up to 30 s for
  the lock.
- Errors from the page itself (load failure, script error, selector not found) leave the
  session running; `--timeout` on a session call stops the call, not the browser.

### `bykit port PORT [--kill]`
Listening TCP sockets on PORT, any local address: one line per process, `port P: pid N
NAME` plus ` · COMMAND` (clipped to 200 characters) when it is known and differs from the
name; `port P: free` when none. Windows: IP Helper listener tables for IPv4 and IPv6,
falling back to `netstat -ano` TCP rows whose foreign address ends in `:0` if a table query
fails; image names from one ToolHelp process snapshot
(the names `tasklist` prints), no command line. Linux: `/proc/net/tcp{,6}` rows in state `0A`, the socket inode found under
`/proc/*/fd`, `comm` and `cmdline`; a socket whose process cannot be seen is an error. Other
Unix: `lsof -nP -iTCP:P -sTCP:LISTEN -Fpc` (exit 1 means free) and `ps -o command=`. Each
helper runs with a 15 s deadline. `--kill` refuses bykit's own pid and pids up to 4, then
kills each listener's tree (Windows: descendants from the ToolHelp snapshot, each opened once
and terminated through that handle, children first; since pids are reused, a process counts
as a child only if it was created at or after its parent and before the snapshot; `taskkill
/T /F` when the process list cannot be read or the root cannot be terminated; if a child
cannot be opened (access denied) or terminated, exit 1 with `killed pid N, but could not kill its children: pid A, B
still running`. Unix: SIGKILL to the descendants from `ps -A -o pid=,ppid=`, children first), prints `killed pid N and its children`, and polls
for up to 5 s until the port is free (`port P: free`), else exit 1. Port 0 exits 2.

### `bykit serve DIR [--port 0] [--for SECONDS]`
Binds 127.0.0.1:PORT (0: a free port) and prints `http://127.0.0.1:PORT/` and
`serving DIR until stopped` (or `for Ns`), flushed at once, before serving. Thread per
connection, one request each (`Connection: close`), 10 s read timeout, request head up to
16 KiB. `GET`/`HEAD` only (else 405). The path, without query and fragment, is
percent-decoded (invalid encoding or UTF-8: 400); a `..` segment or one with `\`, `:` or NUL
gives 404, and the canonical file must stay inside the canonical DIR (symlinks out: 404). A
directory without a trailing slash redirects (301, query kept); with one it serves its
`index.html`, else 404. Responses carry `Content-Type` by extension (text types with
`charset=utf-8`, unknown: `application/octet-stream`), `Content-Length` and
`Cache-Control: no-store`. Runs until killed; with `--for`, stops after SECONDS and prints
`stopped after Ns: R requests`. Not paged; DIR missing or not a directory exits 2.

## Later: `ask`, `wait`, `mv`

## Agent instruction block (written by `bykit init`, used by hosts)

```
Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`) and PNGs (`shot`).
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed.
```
