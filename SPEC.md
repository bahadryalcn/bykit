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
  `0 declarations` (a note can follow, see `read`), file diff `no changes` (or
  `untracked file, no diff: PATH`).

- Single static Rust binary, fast start (called thousands of times a day). Windows,
  macOS, Linux.
- Stateless and permission-free: files and shell only. No screen, input, network
  credentials or device control (those stay in the host app, e.g. bycoda).
- Every command pages its output (page size = budget: default 4,000 chars,
  `--budget N`, config override). Pages split on line boundaries and each page fits
  the budget including its footer; a single line longer than a page is clipped with
  `…`, never split. `--page N` (1-based, default 1) selects a page; out of range exits 2
  with `page N out of range (M pages)`. With more than one page the footer is one line,
  `page 1/7 · <summary> · next: --page 2` (`next` omitted on the last page); page 1 of
  `find` and of a directory outline starts with an index (below). A page that starts inside
  a group of lines, a file of `find` or of a directory outline or the members of a top-level
  declaration in an outline, repeats the group's first line above it. Order is
  deterministic so page 2 continues page 1, but pages can shift if files change between
  calls. Without `--budget`, `find` and `read --outline` print a result whole when it fits
  in half a page more than the page size (6,000 characters for `find`, 24,000 for an
  outline): cutting it so close to its end would save less than the call for the rest
  costs. With no size asked for (no `--budget`, `--page`, `--json` or config `budget`),
  the matching lines of `find` (not `--files` or `--count`) and a file read without a
  chosen view print whole up to 12,000 characters; a larger result pages at the usual
  size. MCP tools and `batch` keep their own limits. `--all` disables the budget and paging:
  the first line is a header (`412 matches in 63 files, ~38,000 chars` for find,
  `~38,000 chars` for the others; omitted under `--json`) followed by the full output.
  `--all` conflicts with `--page` (exit 2). `run`, `check`, `ask` and plain `mv` do not page
  and reject `--page` (see below).
- Plain, compact text output by default; `--json` for machines (adds `page`, `pages`
  and, where known, `total`; `page` is `"all"` under `--all`; `partial` when a scan stopped early
  or `find` or `json --unused-in` skipped paths it could not read or broken ignore rules, or
  the search of `mv --refs` skipped broken ignore rules).
- A count of 1 takes the singular: `1 match in 1 file`, `1 changed file`, `1 declaration,
  1 reference`, `… 1 more line (see log)`, `--- network: 1 request, 0 failed ---`, `~1 char`.
  The line formats in this document show the plural. In `X of N lines` and `X of N keys` the
  noun follows N. `--json` fields and their names do not change with the count.
- Exit codes: 0 ok, 1 command failed (e.g. check failed), 2 usage/input error
  (e.g. an edit anchor did not match). Never print a stack trace.
- Never changes line endings or encoding of a file it did not otherwise touch; keeps the
  existing line ending style (LF/CRLF) and BOM of each edited file. In a file with both
  endings, every line keeps its own (see `edit`).
- Writes are atomic (temp file + rename in the same directory). On Unix, an existing file
  keeps its mode. New files of `edit` and `init`, and new PNG files, get the usual mode of
  a new file (0666 without the umask bits, or what a default ACL of the directory gives), also while they
  are temporary files. Temporary copies of an existing file are private (0600) until they
  have its mode, and bykit's own new state files stay private.
- Protected paths: no command changes, creates, moves or deletes `.env`, `.env.*` or anything
  in a `.git` directory, nor a path listed under `[policy] protected_paths` in a `.bykit.toml`
  between the working directory and the repository root (relative to that file; a listed
  directory covers everything below it). The call exits 2 with `protected path: PATH` before
  any file changes, also for a path that leads there through a link. `BYKIT_ALLOW_PROTECTED=1`
  lifts the built-in names, not the listed paths. Names are compared the way the usual file
  systems of the platform compare them, so a name is also protected before a file of that
  name exists:
  - Windows: without letter case, trailing dots and spaces, and a `:stream` suffix.
  - macOS: without letter case (`.ENV`, `.Env.local` and `.GIT/hooks` are protected; case is
    folded as APFS does it, so `ſ` is `s` and `ß` is `ss`), without Unicode form (a name
    composed, NFC, or decomposed, NFD, is the same name), and without the zero-width and
    text direction characters that HFS+ leaves out of a name (U+200C to U+200F, U+202A to
    U+202E, U+206A to U+206F, U+FEFF). This also holds on a case-sensitive volume, where
    `.ENV` is another file than `.env` and is protected all the same.
  - Linux: exactly as written; `.ENV` is not protected.
- Every parsed subcommand appends one line to the stats log (see `stats`). Argument parse
  errors are logged too (exit 2), with reason `usage_unknown_flag`, `usage_missing_arg`,
  `usage_conflict`, `usage_bad_value` or `usage`, under the first token that is neither an
  option nor the value of a top-level option (`--budget 400`, `--page=2`) when it names a
  subcommand, else under `cli`; an unknown or missing subcommand is always `cli` (so
  `bykit grep run --zzz` is `cli`, not `run`). `stats` shows these `cli` lines. Help and
  version output is not logged. Failure to write stats never fails the command.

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
  "stats": { "enabled": true }
}
```

A host app (bycoda) may write this file from its own settings; a user without the host
writes it by hand. Unknown keys are ignored with one warning line. A `decision` key from older
files is accepted and unused. When a command fails, each config warning is a line of its own
above `error: …`, or above the result of `run`, `check` or a `wait` timeout, which have no
`error:`. With `--json`, the same lines are in the one JSON object. The stats reason does not
depend on them.

`ask.command` (`{"ask": {"command": ["node", "C:/tools/ask.mjs"]}}`) is the program and
arguments `bykit ask` runs: a non-empty array of non-empty strings. Because it runs a
program, it is read only from the user config file, and only when that file's path is
absolute (an empty or relative `APPDATA`, `XDG_CONFIG_HOME` or `HOME` does not count). It is
never merged: a project `bykit.json` can neither set nor override it, and an `ask` key there,
or in a user file whose path is not absolute, prints `warning: ask.command in a project
bykit.json is ignored (user config only)`. When the project lookup finds the user file
itself, it counts as the user file and there is no warning. A missing or malformed value is
reported only by `ask` (exit 2, stats reason `config`); other commands are unaffected.

## MCP stdio

Configure an MCP client to launch `bykit` with arguments `["mcp"]` and the
project as its working directory. Each stdin or stdout line carries one
UTF-8 JSON-RPC 2.0 message. The server supports `initialize`,
`notifications/initialized`, `notifications/roots/list_changed`, `ping`,
`tools/list`, and `tools/call`, and requests `roots/list` when the client
advertises `capabilities.roots` and no explicit working directory was locked.

Working directory resolution follows strict precedence:
1. `--cwd PATH` (highest priority; locked for the server lifetime and canonicalized across handoffs).
2. `BYKIT_CWD` environment variable when `--cwd` is omitted (validated at startup; locked and canonicalized across handoffs).
3. MCP session roots (`roots/list`, `notifications/roots/list_changed`, or `initialize`
   `workspaceFolders`/`rootUri`/`rootPath`) **only** when every reported entry is valid
   and resolves to the same existing local directory.
4. Process launch directory (preserved for clients that do not advertise `capabilities.roots`).

When a roots-capable client transitions away from a single valid root—to multiple roots,
a partially invalid root list, an empty list (`[]`), all-invalid roots, a pending or
failed `roots/list`, or a deleted root directory—the server never leaves its working
directory stuck on the prior root and clears its file read cache and `changes_only`
fingerprints. Relative queries stop immediately with an explicit diagnostic naming the
root state, while explicit absolute paths continue to work. For unbound launch-directory
sessions (clients without MCP roots), missing relative paths report `; looked in <dir>`
plus `--cwd` guidance.

`tools/list` publishes input schemas for `bykit_find`, `bykit_read`,
`bykit_symbol`, `bykit_json`, `bykit_sql`, `bykit_diff`, `bykit_log`, and
`bykit_batch`. These tools provide read-only operations (`readOnlyHint`). Tool
results carry one text content item and an `isError` flag. MCP has no default
general character budget. Tool-specific scan, line and file limits still apply.
Antigravity is the exception: it hides an answer of about 10,000 characters or
more from the model, so its client gets pages of up to 8,000 characters unless a
budget is set.
Set `--budget` or configure `budget` explicitly to page long multiline results
using the CLI's page boundaries and footer. Pass the next
page as `"page": N` in the same tool arguments. A single long line can still end
in `…`. Relative paths resolve from the server's working directory.

Input schemas stay flat for strict clients: every `type` is one string, every
object lists its `properties` with `additionalProperties: false`, and no schema
uses `anyOf`, `oneOf`, `allOf`, `not`, `$ref`, `$defs`, `if`/`then`/`else`,
`const`, `patternProperties` or `nullable`.

Use native tools for simple reads and edits. Use the CLI for deferred tools
without a discovery round. Group independent file reads and schema inspection
in a single turn when possible.
New project setup leaves `budget` unset. The CLI keeps its default page size.
An existing explicit budget, even 4000, still limits MCP output.
Use the matching loaded tool for one lookup. If only `bykit_batch` is loaded,
send a single item without another discovery round. Group independent lookups
in one batch when two or more are ready. Wait for prerequisite results before
choosing dependent queries. A focused `bykit_read` accepts a one-based `at`
line. Direct and batch searches accept `count` (mutually exclusive with
`files`), `ignore_case`, `context` (0–200) and `literal` (alias `fixed`).
Use `paths` for search targets. In MCP, `bykit_find` and batch `find` also accept
a single `path` or `root` string as a one-element `paths` array. A search `root`
must be nonblank and applies only to that search. It follows the same workspace
checks as `paths` and leaves the server's working directory unchanged.
JSON queries accept `file` or `path`, SQL accepts `database` or `path` and logs
accept a single `path` before any additional `paths`. Matching aliases are accepted together.
Conflicting values return an argument error for that operation. Independent
items in the same MCP batch still run.

`bykit_batch` takes `requests`, an array of 1 to 32 objects with the fields of
a `bykit batch` plan line: `cmd` (`read`, `symbol`, `json`, `find`, `sql`, `diff`, `log`, `refs` or
`impact`) and that command's fields. `inspect` is an MCP-only `cmd` (see below). A paged batch starts with an item index when space allows.
An invalid list (empty, more than 32 requests, an unknown command, a field outside
the shared schema, or no parseable items) returns `isError: true` and runs nothing.
A known field used on the wrong command fails only that item if any item parses. An empty list
reports actionable recovery guidance (including clarifying `changes_only: true`);
a failing item of a valid list is its own `error:` line and leaves `isError` false.
An empty search returns a visible zero count and succeeds. Skipped unreadable
entries or broken ignore rules retain a warning. Missing roots and deadlines
remain errors on direct searches with no results. For a known
definition, use `bykit_symbol` with
`{"name":"parse_since","paths":["src"],"body":true}`.
In `bykit_find` or a batch `find`, `"files":true,"pattern":"*"` (or `**`/`**/*`) lists
paths, including empty files. These three patterns list paths without `files` too, except
with `count` or in literal/fixed mode, because they are no regex. So does a `find` with only
places (`paths`, `glob`) and no pattern. A pattern that matches every line, such as `.`, gives the
list too when its text would be over 20,000 characters, and the first line says so. A batch
`{"cmd":"inspect","path":P}` lists a folder or outlines a file. With `symbol` or `name` it does
what `impact` does for that symbol. An edit or run command such as `replace` rejects the batch
with a line that names the shell command.
Lists of six or more files print one line per folder, `folder/ name name`, unless a path has a
space or quote; `"full":true` prints one path per line. When `"files":true` and not in literal/fixed mode,
invalid-regex filename globs such as `*sample*`, `*relation*`, `*relationship*`, or
`*.ts` are automatically treated as path globs (intersected with any explicit `"glob"`
filters while preserving `.gitignore`, path roots, valid regexes, and literal/fixed
searches). Under automatic pagination, a clean content miss for a simple basename
like `settings.json` may include a separately labelled exact filename from the
same filtered walk. The name is a hint and contributes zero content matches.
Large `files:true` listings (>200 paths or >8,000 characters) automatically
paginate deterministically without a general 4,000-char cap: page 1 shows a directory
breakdown, the first contiguous slice, item counts, filter hints, and next-page
instructions without hiding later items in a multi-item batch. Use `page` (on
`bykit_find`, on the batch `find` item, or top-level on a single-item batch) for
complete lossless retrieval, or pass `"full":true` for the full unpaged list.

Without an explicit budget, unscoped MCP reads of supported code files over
16,000 characters can return an outline with one or more declarations.
If signatures use half the file or more, Bykit also tries an index of names
and line numbers. It only replaces the source if the result is shorter in
both bytes and characters. The per-file threshold
drops to 4,000 characters for unscoped code reads when two results together
exceed 16,000 characters or three or more results together exceed 12,000.
These thresholds never
truncate explicit views. Pass `full:true` on the read for the entire file. Line
ranges, line-number options, explicit outlines and symbol selections keep their
requested view. Within one unpaged batch, identical successful outputs over 128
bytes with the same command, target and format can reference the first item.
Separate calls can supply different slices to the client, so they remain
independent by default.

Optional top-level `changes_only: true` shortens an identical complete result
on any of the eight read-only tools if the notice is shorter. The server runs
the query again. It keeps up to 128 request and output fingerprints on this
connection for 60 seconds. A match means the rendered answer is unchanged.
Data outside the result, such as text beyond a SQL cell's display limit, can
still change. The cache key includes the current workspace, tool and arguments
except for `changes_only`. Errors and incomplete results are never shortened.
For a mixed batch, a shorter numbered notice can replace each unchanged item.
A changed read can return one contiguous edit of up to 16 removed and 16 added
lines. Its one-based position refers to the previous rendered output, excluding
the batch heading. Apply the deletion there and insert the supplied lines.
Line fingerprints are limited to 1,024 per request across all items. No source
text is retained by this comparison. Larger edits fall back to the current
result. Batches with internal duplicate references stay together. Incomplete
or failed batches and automatic outlines are excluded. Omit `changes_only`
to request the complete current output again.

### Safe binary-upgrade refresh

Long-lived `bykit mcp` processes watch only their own kernel executable path
(`current_exe()`, never scanning or killing other processes, and never trusting relative
`argv0` or `PATH` lookups):

- **Default installations (passive detection only):** When no trusted refresh manifest
  is configured, a changed binary on disk is **never** probed or executed. The server
  logs a one-time passive warning on `stderr` (and records `mcp.refresh` with reason
  `untrusted_change` when stats are enabled) and keeps serving uninterrupted on the
  current process until the user reconnects or restarts the MCP client.
- **Opt-in trusted automatic refresh:** Pass `--refresh-manifest <ABS_PATH>` (or set
  `BYKIT_MCP_REFRESH_MANIFEST=<ABS_PATH>`) pointing to a JSON manifest maintained by a
  trusted installer/updater (`{"sha256":"<64-hex>","binary":"<abs-path>"}` or
  `{"targets":[...]}`).
  - Trust boundaries enforced **before** spawning any process (including the probe):
    - The manifest must be an absolute non-symlink file outside the candidate binary's
      directory tree (an untrusted sibling file next to the binary is never accepted as
      a trust root), outside any Git repository, and outside active workspace roots.
    - The candidate binary must be an absolute non-symlink executable outside Git
      repositories and active workspace roots, with safe owner/write permissions on Unix
      and `.exe` on Windows. Launching `bykit` via a relative path `argv0` (such as
      `./bykit`) disables automatic refresh.
    - The candidate is opened without following symlinks (`O_NOFOLLOW` on Unix;
      `FILE_FLAG_OPEN_REPARSE_POINT` + `FILE_SHARE_READ` lock on Windows) and hashed
      with FIPS 180-4 SHA-256 directly from that handle, compared in constant time
      against the trusted manifest.
    - The exact SHA-256-verified bytes are what get probed and handed off (Windows holds
      the `FILE_SHARE_READ` handle lock across probe and child spawn; Linux executes
      `/proc/self/fd/<fd>`; macOS/BSD stages verified bytes into a private `0o700` dir
      as an `O_CREAT|O_EXCL` `0o500` file owned by `euid`).
  - Only after SHA-256 authorization succeeds does the server run an isolated
    short-timeout `bykit mcp` `initialize` probe, and only between requests when no
    `--browser` sessions are open and no `roots/list` reply is pending:
    - **macOS / Linux (Unix):** replaces the process image in place with `exec()` while
      idle or after flushing a response with an empty read buffer, keeping the same PID
      and stdio descriptors.
    - **Windows:** hands off over a bounded transparent stdio relay (up to 3 consecutive
      upgrades), forwarding any pending request line and buffered stdin bytes and
      falling back to the current process without dropping bytes if spawn fails.

Rejected or failed candidates are cached by `(binary, manifest)` snapshot and never
retried until the binary or manifest changes again; the existing process keeps serving
uninterrupted. Set `BYKIT_NO_AUTO_REFRESH=1` to disable both automatic refresh and
passive change detection.

**Honest upgrade & client limits:**
- Default installations without `--refresh-manifest` / `BYKIT_MCP_REFRESH_MANIFEST`
  only warn passively on `stderr`; picking up the upgraded binary requires reconnecting
  or restarting the MCP client (or opting into a trusted manifest).
- Already-running servers from older versions (`<= 0.4.25`) do not contain this
  watcher in memory and require one manual reconnect/restart to move onto a
  refresh-capable version.
- Clients that cache `tools/list` at `initialize` time immediately get the new
  binary's behavior on existing tools after a trusted handoff, but still need a
  reconnect to pick up newly added tools or schema changes.
- Servers launched from a version-pinned snapshot bundle (such as an `npx` cache
  or MCPB archive) do not change on disk until that bundle itself is updated or a
  trusted manifest points to a new versioned absolute binary path.

The server keeps the bytes of files read through read-only text paths (`read`,
`symbol`, `diff` and enclosing-context lookups, including batch requests) in
memory between calls, up to 64 MB in total and 8 MB per file, least recently used
first out. Each use compares a fresh `stat`
of the path (size, modification time, and the change time, device and inode on
Unix or the creation time on Windows) with the one taken when the file was read;
any difference reads the file again. A file modified less than 2 seconds before
it was read is never kept, so a rewrite of the same size within the file
system's timestamp granularity is never served stale. `find` scans, `json`
and every edit or write always read the file. `BYKIT_NO_CACHE=1` (or `true`,
`yes`, `on`) turns the cache off; CLI commands never use it.

Each `tools/call` adds one stats record named `mcp.<tool>` without the `bykit_`
prefix (`mcp.read`, `mcp.batch`, ...), with exit 1 for an `isError` result.
Client attribution uses an explicit `BYKIT_AGENT`, a recognized `clientInfo.name`
or environment hints, in that order. Client names are self-reported. Stats keep
only known labels and counts, never the raw client info or fingerprints.
Batch item counts distinguish success, no matches, partial scans and errors.
Repeated executions, including page requests, count toward item totals.

### Opt-in browser tool: `bykit mcp --browser`
`bykit mcp --browser` adds one opt-in tool, `bykit_page`, backed by the same headless
Chromium-family session engine as `bykit page --session` without spawning a CLI subprocess
per call. Without `--browser` the MCP tool list stays strictly read-only. `--browser`
conflicts with `--batch-only`.

- Arguments: `session` (1–16 chars of `A-Za-z0-9_-`, default `default`, at most 4 open at
  once), `url` (`http://` or `https://` only; omit to act on the current page), `actions`
  (1–32 single-key action objects matching `page --flow` step names: `click`, `fill`,
  `select`, `press`, `hover`, `real_click`, `click_role`, `click_ref`, `fill_ref`,
  `select_ref`, `hover_ref`, `wait_for`, `wait_text`, `expect`), `output` (`changes`
  default, `interactive`, `summary`, or `text`), `scope` (CSS selector for `changes`,
  `interactive`, and `text`), `wait_for`, `wait_ms` (`0..=10000`), `console`, `timeout`
  (`1..=60` s, default 20), and `close` (with only `session` and `timeout`).
- Restrictions: `*_ref` steps cannot be combined with `url`; no script evaluation (`eval`),
  `--axe`, `--evidence`, `--html`, network log, file uploads/downloads/screenshots, or
  non-`http(s)` URLs. Output is never paged. An explicit budget caps the response.
- Isolation & setup: sessions are stored under `mcp-<RANDOM>-<NAME>` and closed on stdin
  EOF (or after the idle timeout if the server is killed). `bykit setup` continues writing
  only the read-only `bykit` MCP entry; `bykit doctor` accepts `--browser` on that entry
  and reports `invalid_args` if combined with `--batch-only` or repeated. See
  `docs/browser-mcp.md`.

## Wave 1 commands

### `bykit edit`
Existing-file unified diffs and filename-prefixed `<<<<<<< SEARCH` / `=======` /
`>>>>>>> REPLACE` blocks are accepted on stdin or via `--file`. Each old block
must match exactly once. Use the native create format for new files. Git delete,
rename, mode, binary and missing-newline markers are rejected.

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
  naming the path and the match count. Overlapping matches count (`aa` matches `aaa`
  twice), for `from` too; `all` replaces matches that do not overlap. All edits are
  validated first; nothing is written unless every edit applies (all-or-nothing).
- When `old` (also of a patch fragment) matches 0 times and `new` is in the file exactly
  once, the error ends with `; new text already at line 84`, after any other hint. The edit
  still fails, and this does not say that it was applied before. The file on disk and the
  text after the earlier edits of the plan must both have `new` exactly once. If those
  edits changed the file, the line is the one on disk and the hint ends with `of the file
  on disk`. A `new` with fewer than 10 characters, not counting whitespace, gives no such
  hint; neither do hunks, `from` and `lines` edits.
- Block form: `{ "path", "from": "first line", "to": "last line", "new": "…" }` replaces
  the text from the start of `from` through the end of the first `to` after it. `from`
  must match exactly once; a missing `to` is an error (naming the line of `from`). An
  anchor that misses says why when it can: a line break where the file has a literal
  `\n` (JSON escaping through a shell), only indentation differs, or which anchor line
  first differs. When the first line is missing or a later anchor line differs, the hint
  ends with `closest lines in the file:` and 3 to 5 numbered lines of the window most like
  the anchor (same lines apart from spacing, else shared words; nothing below 30%), so
  the patch can be fixed without reading the file again. The agent names a long block by
  its two ends instead of copying it into `old`.
- Line form: `{ "path", "lines": "A:B", "new": "…" }` replaces lines A through B
  (1-based, inclusive, also `A-B`, as in `bykit read --lines`); a `new`
  without a final newline gets one when text follows. Later line edits in the same plan
  see the file as earlier edits left it. No anchor text, so no escaping to get wrong.
  An optional `"tag"` from `bykit read --lines A:B --tag` checks the same numbered
  range against the original file before this call's edits, including inside
  `changes`. A mismatch exits 2 with `PATH: file changed (line tag mismatch for A:B)`
  and writes nothing. Placement still uses the current in-plan line numbers, so a tagged
  edit also needs the same text there, and either nothing before it changed or the
  file still has as many lines. Otherwise it exits 2 (`PATH: earlier edits of this call
  changed or moved lines A:B, so their tag cannot be used (edit the last lines first)`).
  Edits that only move lines back and forth between equal ones are not noticed.
- Append form: `{ "path", "append": "text" }` adds text at the end of the file,
  inserting a newline first when the file does not end with one.
- `create` fails if the file exists unless `"overwrite": true`. Missing parent directories
  are created when the files are written, so not if the plan does not apply. If the write
  fails, only the directories that this call created and that are empty are removed, not
  another directory that has the name by now, or one that the file system gives no
  identity for. For a file in a new directory, each new directory above it, and that the
  resolved path to them has no links, is checked again after the temporary file is
  written. If one was replaced, also by a link, the call fails (`the directory DIR changed
  during validation`, exit 1) and restores the other files. Limits: bykit works with
  paths, so it cannot rule out a program that replaces a directory several times at the
  right moments, replaces an existing directory or file right after the last check, or
  replaces an empty directory just before the cleanup removes it. A new file in a
  directory that existed has no check of its directory. A temporary file can be left
  where a replaced directory was moved to, and a crash can leave temporary files and
  empty directories. A
  broken link or a file in place of a directory is an error. On Unix, so is a `..` that
  leads from a missing directory back to an existing one. A new file never replaces one that
  another process creates meanwhile: the call fails instead (exit 1) and restores the
  other files. This also goes for a broken link at that path, with or without
  `overwrite`. The rollback leaves a new file that was changed or replaced since, and the
  error names it. On a file system that has neither a rename that cannot replace a file
  nor hard links, a new file is written under its final name at once. It still never
  replaces another file, but a crash can leave it incomplete.
- Each new text is written to a temporary file beside its file and flushed to the disk
  before any file is replaced, so a crash never leaves a short file under the real name.
  On macOS each file is handed to the drive and the drive's cache is then flushed once
  (`F_FULLFSYNC`, as Git's `batch` fsync method does) instead of once per file. On Linux a
  call that writes more than 16 files flushes each file system once (`syncfs`, which
  reports a write error since Linux 5.8) instead of each file. A `syncfs` also waits for
  what other programs have not yet written, so each file is flushed instead while the
  system holds more than 100 kB of unwritten data for each file of the call (`Dirty` and
  `Writeback` in `/proc/meminfo`), or that cannot be read.
- The files are replaced one at a time in path order; after the first failure no other file
  is replaced, and the ones already replaced are restored. On Linux and macOS the old file
  trades names with the new text in one step (`renameat2` `RENAME_EXCHANGE`,
  `renamex_np` `RENAME_SWAP`), so the old file itself is what a rollback restores, and it is
  removed at the end. Elsewhere, or where the file system cannot do that, a copy of the old
  text is written first. Either way the rollback needs no more room on the disk. Only a
  new file and a directory the call creates stay open until it is done, not a changed
  file, so one call can change more files than the open-file limit allows. On Unix the
  soft limit is raised for the call when its new files need it, as far as the hard limit
  allows.
- After writing, run the configured formatter on the touched files that match its
  extensions (if configured), then print one line per file: `path  +A -R lines`. The
  formatter gets an empty stdin. A process it leaves running does not hold up bykit or its
  caller (limits as for `run`).
- Matching normalises nothing except line endings: CRLF in the file and in the plan's
  texts counts as `\n`, and the file's original style is written back.
- In a file with both CRLF and LF, every line that no edit touches keeps its ending, also
  next to equal lines. Context lines of a hunk count as untouched. Within the lines that
  an edit touches, a line that stays the same keeps its ending. Where lines are replaced,
  the first new line takes the ending of the first old one, and so on. Any other new line
  takes the ending of the line above it, or at the top of the file that of the first line.
  If no line ending is left to go by, the file gets CRLF.
- A `\r` outside a CRLF is text, also the first one of `\r\r\n`, so it stays in every line
  that no edit touches, whatever the endings of the file. An anchor must have it, too:
  `a\r\r\n` in a JSON plan, but not in a raw patch, which ignores a trailing `\r`. If
  the file has such a `\r`, or both CRLF and LF, then a `\r` at the end of `new` right
  before a line break of the file is dropped, unless the replaced text also had a `\r`
  before it. `bykit replace '\r+\n' $'\n' FILE --regex --apply` (in Bash) removes every
  extra `\r` before a line break.
- When the whole text is new (`create` with `overwrite`, JSONC writes, `init`, a
  formatter's output), the old and new lines are compared. Equal lines keep their ending
  and every `\r` before it, even if the new text lacks that `\r`. Where equal lines
  repeat, one can get the ending and the `\r`s of another. The new text decides about a
  `\r` elsewhere, so JSONC writes drop one between values, as they do other whitespace.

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

- An `@@` header without hunk lines at the end of a section or of the patch is skipped when
  the patch changes something, with `note: skipped an empty hunk (patch line N)`. Otherwise it
  is an error; if a hunk before it has no `-` or `+` line (lines without a prefix), the error
  names where that hunk starts.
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
  need a path. Create works like the JSON `create`: it fails if the file exists and makes
  missing directories.
- Items apply in patch order and see earlier results; validation, all-or-nothing writing,
  line-ending and BOM preservation, formatting and the per-file summary are those of the
  JSON plan. A trailing `\r` on any patch line is ignored. An empty patch (no hunk,
  fragment, create or append) is an error.
- A framed patch begins with `*** Begin Patch` followed immediately by a directive
  and ends with `*** End Patch`. `*** Add File: PATH` takes one `+`-prefixed line per
  content line and uses the same rules as `create`. `*** Update File: PATH` takes
  exact whole-line hunks with space, minus or plus prefixes. `@@` headers separate
  hunks and their text is ignored. Delete, move, end-of-file and unknown directives
  fail with exit 2 before writing.

- After `@@ new`, a line that starts with `*** ` is text if the fragment ends with `@@ end`.
  If an `@@ old` ends it instead, the call exits 2 (``line N: `*** PATH` is inside the new
  text of a fragment: …``). Usually the `@@ end` before the next file is missing.
- A hunk (not of a unified diff) whose whole lines are not in the file still applies when its
  old text, joined, is in the file exactly once and what it leaves out cannot change what is
  meant. A context line at the start may lack its start and one at the end its end, if the hunk
  has another old line, nothing is added beyond the cut line, and the cut splits no word or
  number (`x = 1` is not in `x = 10`); it stays whole. A removed first line may lack its
  indentation if exactly one unindented line replaces it, which then gets the indentation. A
  removed line that lacks anything else is an error, as `-return a` with `+return a + b` on
  `return a + b` would double the rest. The changed place says ` (part of the line)`; in JSON
  the place has `"partOfLine": true`.
- Otherwise, if every line of an anchor or hunk is in the file but the first or last one only
  as a part of its line, the error says what else that line has, e.g. `line 8 of the file goes on
  with " = read();"`.
- Errors about a missing file or `--file` name it. For a relative path they end with
  `; looked in DIR`. `find` and `replace` do the same for a missing path.
- Inside a Git repository, `read`, `find` and `edit` then also say where that file is:
  `; it is ../docs/a.md` for the same path from a folder above, or `; found src/b/a.ts` for
  up to 3 files of that name, the ones that share the most folders with the given path. The
  search leaves out ignored files and gives up after half a second.
- A new file gets LF, also if its `create` text has CRLF. Later edits of the same plan see
  it with LF, so their anchors match.
- If only an extra `\r` before a line break keeps an anchor from matching, the error says so.

### `bykit replace <pattern> <replacement> [paths/globs…]`
Repository-wide literal (default) or `--regex` replacement, respecting `.gitignore`.
With `--code-only`, a lexical scanner skips matches in comments and string literals
for recognized file types. Other file types still receive ordinary text replacement.
The scanner knows the raw, multi-line and doubled quotes of each language, regular
expressions in JavaScript, and the text between JSX tags, where a quote is an apostrophe. A
quote that is not closed on its line, in a language whose strings end there, starts no string.
A shell here-document is read as a script of its own, so its comments and strings are skipped
and the rest is replaced, together with both delimiters. A YAML block (`run: |`) is read the
same way. So is the dollar-quoted body after `AS` or `DO` in SQL; any other `$$text$$` is a
string, as is a Ruby percent literal (`%q(text)`, `%w[a b]`, `%(text)`).
Limit the paths or globs to the intended sources and review the dry run before applying.
Default is a dry run: print `N matches in M files (dry run)` (`1 match in 1 file (dry run)`)
and the first matches per file within budget, each file headed `path (N matches)`
(`path (1 match)`). `--apply` writes and prints the header `N matches in M files (applied)`.
For up to three changed files the report also lists paths in order, counts and the first
changed line numbers. Larger edits show totals only. Add `--all` to the original command
to list every file, or `--quiet` for totals even on small edits. `--quiet` requires `--apply` and
conflicts with `--all`. It preserves warnings, failed expectations, write checks and rollback.
Avoid paging an applied command because it would run the replacement again. `--max N`
refuses to apply above N matches (default 2000). Writing is all or nothing, as for `edit`.
A broken ignore rule at or below one of the paths is skipped, and the other rules still
apply. The line after the header (or after `0 matches`), also in the `output` of `--json`,
is then the note of `find` in parentheses. Git may ignore files that such a rule names, so
Git could not restore them. A rule can only apply below its own folder. So if a file with
a match is there, `--apply` writes nothing at all and exits 1 (`NOTE; it may apply to files
with matches, so nothing was written`), and the line of a dry run ends with `; --apply
refuses`. Otherwise, for example with a broken rule in a vendored folder without matches,
it writes. A file that is itself one of the paths is never ignored, so on its own it can be
changed.
Keeps line endings like `edit`, also in a file with both kinds.
The header is the first line of every page (also of `--page 2` and later), so the totals
never need `| tail`; the footer then only names the page and the next one.
Pattern and replacement can start with `-`, such as `- item`, `-1` or `->`. Text that looks
like an option (`-x`, `--name`, `--name=value`) exits 2 with `unexpected option`, unless `--`
comes before the pattern.
A file that holds a match but has a NUL byte or is not UTF-8 is never changed. It is not
counted in `N matches in M files`; a line, in the dry run and with `--apply`, names how
many such files there are, up to 10 of their paths and why: `not changed: 2 matching files
are binary or not UTF-8: latin.txt (not UTF-8), nul.dat (NUL byte)`. `--json` also has
`notChanged` (the listed files, each with `path` and `why`) and `notChangedFiles`. The exit
code stays 0: leaving these files is not a failure. UTF-16 files with a byte order mark
are edited as text.

### `bykit find <pattern> [paths…]`
`bykit rg` is a CLI alias for `bykit find`. Both use the same parser, search engine,
output format and exit codes. Neither requires an external `rg` executable.

Ripgrep-style search (respect `.gitignore`, `--glob`, `--type`, `-i`, `--regex`
default literal off/on as in rg: pattern is a regex). Output grouped by file:
`path` then `line: text` (each text clipped to 200 chars), as `rg --heading` prints it. `--files` lists matching
files only. A single `--count` pattern gives matching lines per file, also with `--files`.
A pattern that is no valid regular expression (`useThing(`, `foo[`) is searched as text, with
the exit codes of a literal search and on stderr `note: not a regular expression, searched
literally`; each `-e` pattern is judged on its own, and so are the parts of an alternation in
which only brackets at the end of a part are open (`foo(|bar(`). Lookaround, backreferences,
other broken alternations and too large expressions stay errors, and `replace --regex` stays strict. `--type` also takes a comma list
(`-t ts,tsx`). An argument that starts with `--` and holds a character that no flag has
(`--font-sans|--font-ui:`) is the pattern.
`--no-ignore` also searches what `.gitignore`, `.ignore` and the other ignore files name;
`.git` stays out. Two hidden flags are set by the Bash hook, so that a rewritten search
does not quietly differ from the tool it stands in for:

- `--as-grep` (for `grep -r`): a match in binary data is shown as `Binary file PATH
  matches`, in path order and after the matches in the text before it. `--files` and
  `--count` treat a binary file like any other, as grep does; for `--count` a NUL byte ends
  a line there, as it does in grep. A `--glob`, which is what
  `--include` becomes, is for the file name alone. If ignored paths were not searched, the
  result is `partial` with `not searched, unlike grep: out/, x.log; add --no-ignore to
  include them` (up to 5 names, then `and N more`; a folder of which nothing was searched
  has one name); with nothing skipped there is no note. `.git/` is named only when a file
  directly in it, such as `packed-refs`, holds a match (`index` and files over 1 MB are not
  looked at), and `--no-ignore` then searches all of it, too. Symbolic links are not
  followed and are named (`links not followed (search one by naming it): …`). Files are read
  once and the folders are listed a second time.
- `--as-rg` (for `rg`): the rules of rg for what is searched. Hidden files and folders are
  left out unless an ignore file names them with `!`, `--type` selects them or a `--glob`
  matches; a `--glob` also brings back ignored files and does not apply to files that are
  named; `.gitignore` is read only in a Git repository, and `.rgignore` is read.

Repeated `-e` patterns without `--count` find the lines that match any of them, as in rg.
With two to 32 patterns, `bykit find -c -e P -e Q -- PATH` shares one directory walk
and reads each file once. Totals follow argument order. A line matching both
patterns counts once for each. Each pattern's line ends with its first hit in path order,
`, e.g. FILE:LINE: text`, with at most 80 characters around the match; a single pattern
given with `-c -e` has it in the note below the counts. The `counts` array is without it. Two
non-overlapping hits of one pattern on that
line count as one line and two matches. Use `--json` for the `counts` array of
`{pattern, files, lines, matches}`. The extra `scannedFiles` and `binaryFiles`
fields count successfully scanned text files and files where binary detection
stopped the scan. As with a single pattern, matches already seen in earlier
buffers of a large file can count before a later binary byte stops the scan.
A complete default CLI view reports these counts on stderr.
The counts describe only the selected paths and filters. The top-level
`total` counts patterns with hits. The exit status is 1 if none match and 2 for an
invalid pattern or missing path.
Pages like every command. See Bounded search execution.
`--chars N` (default 200) sets the width. A longer line whose first match lies beyond
the visible part (minified code) is shown as `(col N) …window…`, starting a third of the
width before the match; other clipped lines end with `…`. When any line was clipped, a
final line says so and names `--chars N`. `replace` previews use the same window at 200.
`--max N` (N >= 1, not with `--count`) keeps the first N matches in path order (with
`--files`, the first N files) and adds the line `(--max N: first N of TOTAL matches)`; the
context after the last kept match stays, the context before the first dropped one goes.
`-` as the only path searches the text from a pipe: `git status --short | bykit find '^ M' -`.
Its lines have no file name above them, and `--count` prints only the number.
`-v`/`--invert-match` shows the lines without a match. `-o`/`--only-matching` shows only the
matched text, each match on its own line, and counts these matches. With `--count` and several
`-e`, `-v` gives a total for each pattern. Neither goes with `--enclosing`, and `-o` not with
`-v`, `--files`, `--count` or context.
`--enclosing` shows the declaration around a match where the language can be scanned.
Long declarations keep the lines near the match and a command for the complete range.
Files larger than 256 KiB use ordinary matches and context.
Without options that change the view, a pattern that is a plain name (3 or more ASCII
letters, digits or `_`) with at most 6 matches gets the same view when one match lies in
the declaration of that name and the lines take at most 1,500 characters and fit on a page.
`-C 0`, `-F`, `--all`, `--json`, `--max` and `-i` keep the bare lines.

- `-C N`/`--context N` (0 to 200, default 0; not with `--files` or `--count`, else exit 2)
  also shows the N lines before and after each match as `41- text` (a match is
  `42: text`). Groups that overlap or touch are merged; a `--` line separates the
  others within a file. Totals, the summary and the index count only matches. Context lines
  are clipped from their start, and a clipped one also brings the final line about `--chars`.
  `-B N`/`--before-context N` and `-A N`/`--after-context N` set only the lines before or
  after, also together with `-C`. `-n` is accepted and changes nothing.
- `$` (and `\z`) match before `\r\n` as before `\n`: with one of them in the pattern, each
  line is tested without its line break. If the pattern names `\r`, it is also tested with
  the `\r`, so `\r$` finds CRLF lines. A `\r` elsewhere in a line is not a line end. The
  `\r` of a line break is never shown.
- Matching is line by line. A pattern that can match only text with a line break is an
  input error (exit 2), however the break is written: `\n`, `\x0A`, `[\n]`, a raw one
  (also with `-F`), with the `x` flag, or only through anchors, as in `(?m)a$\s^b`. For
  this check, `^`, `$`, `\A` and `\z` count as line anchors, with or without the `m` flag;
  with the `R` flag they are ignored. Word boundaries (`\b`, `\B`, `\<`, `\>`, `\b{start}`
  and the like) count too, as in `foo\b\n?bar`, and so do all repetition limits. `-i` is
  part of the check. The regex parser decides what each part can match.
  Patterns that only allow a break (`foo\s+bar`, `[^x]`, `foo\n?`, `foo|a\nb`) match
  within a line, and one that can match nothing (`a^b`, `foo\bbar\n`) gives `no matches`.
  If the pattern turns the `u` flag off anywhere, parts can match single bytes, so word
  boundaries are not taken into account. A pattern that needs a break only because of them
  then gives `no matches`, and one that can match nothing can exit 2.
- Invalid UTF-8 in a shown line appears as `�`.
- `--glob` patterns, glob paths and the file names they are matched against are compared in
  composed Unicode form (NFC), on every platform. So a typed `görüş/**` also matches a
  directory whose name is stored decomposed (NFD: `ö` as `o` and U+0308), as macOS keeps
  names from older disks and many archives, and a decomposed glob matches a composed name.
  Paths are printed as they are stored. This holds wherever a glob selects files: `replace`,
  `refs`, `symbol` and the `paths` of a check. File contents and the rules of ignore files
  are not converted: a pattern finds text only in the form it is typed in.
- A file that cannot be read or a directory that cannot be listed is skipped, and the
  result is `partial`: every page has a footer with `skipped 2 unreadable paths, e.g.
  a.txt: Permission denied (os error 13)` (the first one in path order), also with
  `--files`, `--count` and `--json`. Under `--all` this is the first line after the
  header, in parentheses. Without matches, `no matches` comes with the same note (exit 1).
- If only some of several path arguments do not exist, the others are searched. The first
  line (under `--all` the one after the header) is then `path does not exist, not searched:
  gone; looked in DIR`, the result is `partial`, and the exit code is 2, with or without
  matches. If none exists, it is an error (exit 2).
- A broken rule in an ignore file above a search root is skipped in the same way; the
  other rules still apply. The note is `skipped 1 broken ignore rule, e.g. ../.gitignore
  line 3: error parsing glob …`, after the one about unreadable paths (` · ` between
  them). Files that the rule was meant to ignore are then searched. Any other walk error
  fails the search. Broken rules at or below a root are reported in the same way, also if
  the `--glob` or a glob path leaves out all files they could apply to. A rule that
  several paths reach counts once. An ignore file that cannot be read, and the rest of one
  after text that is not UTF-8, are left out without a note of their own.
- `json --unused-in` also goes on and reports unreadable paths and broken rules above a
  path and at or below one (see there). `replace` fails on the first
  path it cannot list and on a broken rule above a root, and writes nothing; for rules at
  or below a root, see there. `mv --refs` fails its search on those, on an unreadable file
  and on a matching line that is not UTF-8. Broken rules at or below the current directory
  don't stop it: the move is already done and the search only reads. It gives the note of
  `find`.

### `bykit batch [--file PLAN.json] [--json]`

Run read-only requests in one process. Read a JSON array or one JSON object per
line from stdin or `--file`. Blank JSONL lines are ignored. Paths are relative
to the working directory.

- `{"cmd":"read","path":"src/main.rs","lines":"1:30"}` accepts one of `lines`,
  `symbol`, `at` or `outline`.
- `{"cmd":"symbol","name":"main","paths":["src"],"body":true}`
- `{"cmd":"diff","file":"src/main.rs"}` also accepts `cwd`, `staged` and `base`.
  Use `paths` instead of `file` for a list of changes.
- `{"cmd":"json","path":"package.json","query":"name"}` also accepts `keys`.
- `{"cmd":"find","pattern":"TODO","paths":["src"],"fixed":true}` also accepts
  `files` or `count`.
- `{"cmd":"sql","database":"app.db","query":"SELECT count(*) FROM users"}` runs
  like `bykit sql`: read-only, SQLite or `.csv`/`.jsonl` (table `data`); also
  accepts `profile` alone, `schema`, `inspect` or both of the latter with the optional table name in `query`, and
  `path` in place of `database`.
- `{"cmd":"log","paths":["logs"],"match":"ERROR"}` runs like `bykit log`; also
  accepts one `path`, and `query` (ranked keywords) in place of `match`.

The whole plan is validated before execution. Invalid plans, unsupported commands
and unknown fields exit 2. Results go to stdout in order, with one-based
`=== [i] cmd target ===` headers. `--json` emits an array of objects with
`index`, `cmd`, `target`, `text`, optional `summary` and optional `error`.
Output is unpaged. Item errors and incomplete scans exit 1 after all items run.
All successful items exit 0.

Requests run in parallel: `read`, `json`, `sql` and `log` on several threads, `find` and
`symbol` on at most two, since each scan already uses threads of its own.
Results keep the plan order and are the same as a run one request at a time.
In both CLI and MCP batches, default file diffs at the same repository root
can share Git calls for the working tree and index. Each file keeps its own
result. Ambiguous patches fall back to individual calls. Diffs with an explicit
`cwd` run after other requests, one working directory at a time.
Each call adds one stats record named `batch`.

### `bykit symbol NAME [PATH...] [--body]`

Searches files and directories with the same ignore rules as `find`. With no
path, searches the current directory. Uses the declaration parser of
`read --symbol` for Rust, TypeScript, JavaScript, Python, Go, Java, C#, Kotlin,
Swift, SQL, CSS/SCSS and supported script formats. `Owner.name` and `Owner::name` select a member. Results give the
path and inclusive 1-based source range. Multiple declarations are listed in
path order. `--body` includes numbered source when there is one match and no
skipped paths or scan limits. No matches exit 1. The command respects common\npaging options. `--all` removes the search deadline.

### `bykit inspect NAME [PATH...] [--glob GLOB] [--deps]`

Show a declaration body, file imports, likely callers with enclosing names,
other references and a dependency summary in one read-only CLI command.
The search scope, exclusions and lexical limits match `impact --symbol`.
Callers and import relevance are estimates. A qualified name or a narrower
path helps disambiguate definitions. The compact view shows at most five
declarations, 60 body lines each, 12 imports per declaration, 25 calls,
15 references and three likely tests. Use `--page` for more of this view or
`--all` for the unabridged report including dependent file paths.

Use `-d` or `--deps` for one hop of static JS/TS context. Bykit checks up to six
relevant imports per declaration against the original file walk. Explicit paths,
globs and ignore rules still apply. For example, `bykit inspect price -d src config`
allows both directories. This does not load modules or run the code.
Simple relative imports can supply short named helpers (up to eight lines) or
numeric and boolean properties from local JSON, including small flat maps.
Context rows use up to 1,024 bytes per declaration. Nested modules must anchor
file reads to `__dirname` because the runtime working directory is unknown.
This option can reveal configuration values. Files over 64 KiB, ambiguous
targets and dynamic imports are skipped. Missing details do not prove a
dependency is absent. A skipped unrelated file still produces a partial warning.

### `bykit refs NAME [PATH...] [--glob GLOB]`

Finds a symbol's declarations (same parser as `symbol`) and then every other line that uses it as a whole identifier, grouped by file with 1-based lines and trimmed source; declaration lines are not repeated as references, `Owner.name` searches for `name`, and paths, `--glob` and ignore rules work as in `find`. In `.css`, `.scss`, `.sass` and `.less` files, and in every file when NAME looks like a style name (it starts with `.`, `#`, `%`, `@`, `$` or `--`), `-` is part of an identifier, so `.btn` does not match `btn-primary`. No matches exit 1; standard paging and `--json` apply.

### `bykit log PATH... [--match REGEX | --query TERMS]`

A file pattern (`logs/*.log`) is expanded as `read` does, but includes ignored files.

Reads saved logs and returns diagnostic excerpts with physical 1-based log
lines. Specify files or directories. Directories include regular `.log` files at
that level. ANSI escapes and carriage-return progress redraws use the same
diagnostic rules as `run`. `--match` filters the diagnostic excerpts, so use
`bykit find` to search every line. By default, complete repeated diagnostics
are grouped within each file in first-seen order, with a count and last line.
Grouping ignores leading timestamps, named timestamps and supported request,
trace, span and correlation IDs. Other fields such as order numbers stay distinct.
`--all` or an explicit `--match` keeps individual hits. The diagnostic scan
reports when it stops after 2,000 groups or individual hits. The summary counts
occurrences in the retained results. The original log and the command
that created it are unaffected by inspection.

`--query TERMS` ranks every line instead of extracting diagnostics. TERMS splits into
lowercase words of letters, digits and `_` (each once, at most 32); a word matches a line
token that starts with it or a `_`-separated part of one that does, ignoring case. Lines are
scored with BM25 weights, so a term on few lines (an error code, an invoice id) counts far
more than one on many (`error`, `timeout`), and the score is multiplied by the number of
distinct terms the line holds. The best lines are shown with one line of context on each
side as `PATH:LINE: text`, at most 20 windows that do not overlap, best first (ties in path
and line order), separated by `--`; the footer counts matching lines and windows. No match
prints `no lines matched query "TERMS"` and exits 0. A query without words, or both
`--match` and `--query`, exits 2. A first pass measures term frequency. A second pass scores
every match and retains only the best candidates. CLI stdin uses a replay buffer that
spills to a temporary file above 8 MiB. File inputs are read twice. Lines longer than
32 KiB are searched in chunks and shown as an excerpt around a match. `bykit_log` and batch
`log` requests take the same `query` field. `bykit diagnose LOG --root DIR` connects failures in a saved log
to short local source excerpts; see `docs/diagnose.md` and `bykit diagnose --help`.

### `bykit deps FILE [ROOT]`

List direct file imports and importers for a TypeScript, JavaScript, Rust, Python
or Go source file. Scan ROOT (default `.`) for importers, respecting ignore
files. Output sorted, unique paths in `imports (N)` and `imported by (M)`
sections. A separate `unresolved` section lists local references that could
not be resolved. JavaScript resolves relative paths, index files, dynamic
`import()` and `require()`, and bare imports through the nearest
`tsconfig.json`/`jsconfig.json` `baseUrl` and `paths` (JSONC, relative `extends`);
an alias that matches but finds no file is unresolved. The importer scan only
parses files whose bytes mention the target's name. Rust
resolves module declarations and `crate::`, `self::` and `super::` paths.
Python resolves relative imports and modules under ROOT. Go resolves packages
in the importing file's Go module and lists their non-test Go files. Resolution
is static and does not run a build or load third-party packages.

Paths use forward slashes and are relative to the working directory when
possible. Missing FILE exits 2. Global `--json`, `--budget`, `--page` and
`--all` use the standard output format and paging.

### `bykit history PATH [--lines A:B] [--limit N] [--blame]`

Compact Git history of one file (Git CLI, 30-second deadline per call). Default: up to
`--limit` (15) commits, newest first, one row each: `hash · YYYY-MM-DD · author · subject ·
+added/-removed`, following renames (`--follow`). With `--lines A:B` it lists the commits that
touched those lines (`git log -L A,B:PATH`) and counts only the changed lines inside the range.
When more commits exist, a last row says `… older commits: --limit 2N`.

`--blame` summarizes `git blame` of the working-tree file (or lines A:B): consecutive lines
last changed by one commit collapse into one row, `L10-L24  hash  YYYY-MM-DD  author  subject`
(a single line prints `L7`). Lines not yet committed print `0000000  -  uncommitted`.
`--limit` does not apply to blame; long results page as usual.

Exit 2: an invalid `--lines` or `--limit 0`, outside a Git working tree, a directory, a path
neither in the working tree nor in history (with `--blame` or `--lines`: not on disk, not in
HEAD, or a range past the end of the file). An untracked file has `0 commits`. `--json`,
`--budget`, `--page` and `--all` work as for other paged commands.

### `bykit read <path[:A-B]>... [--lines A:B | --symbol NAME | --at LINE | --outline]`
- `FILE:A-B` or `FILE:A:B` is the same as `FILE --lines A:B`. Only the last one or two `:`
  parts are read as numbers, so `C:/src/a.rs:10-20` (or with backslashes) keeps its drive letter, and a path
  that exists as written is never split. `FILE:A-B,C-D` prints several ranges. With `--lines`, `--symbol`, `--at`, `--around` or
  (for one file) `--outline`, it exits 2.
- Several files: `bykit read a.ts:40-90 b.ts:10-30` prints one `==> PATH:A-B <==` section
  per file, separated by a blank line. A file without its own range uses `--lines`, else
  `--outline` or explicit `--all` (`==> PATH <==`). Without these flags, `bykit read a.ts b.ts`
  groups the unnumbered sources into one paged result in argument order. The default
  page holds at least 16,000 characters. An explicit `--budget` still takes precedence.
  The same stream backs every page, without a single-file overview.
  `--symbol`, `--at` and `--around`
  take one file. `--tag` needs a range for every file.
- When some of several paths cannot be read, the others are printed. The first line of every
  page names the rest, such as `not read: A (no such file), src (is a directory; ...)`, and
  the exit code is 1. `--json` adds `"partial": true` and `notRead`, the list of these paths.
  When no path can be read, one error names them all.
- A pattern (`bykit read 'src/*/index.ts'`, also with a range behind it) reads the files it
  matches, because PowerShell and cmd do not expand it. `*` stays inside one folder, `**`
  crosses folders, ignored files are left out, and a lone pattern without a match exits 2. A name that exists as
  written is no pattern, and `--rev` takes names only.
- With a line range (`--lines` or inline) or `--outline` and no `--budget`, the page size is
  at least 16,000 characters, so the chosen range or outline is not cut at the default
  4,000. An outline then fits whole up to 24,000 (see paging); a 5,500-line file with 260
  declarations has an outline of about 15,000 characters.
- default: whole file if it has at most 12,000 characters (see paging; with `--budget`,
  if within budget), unnumbered, otherwise the outline plus first lines; the
  footer gives the total page count (`outline + first lines · 7 pages · full text: --page 1`).
- Use `--line-numbers` to show source line numbers or `--no-line-numbers` to hide them.
  Choose at most one. With neither flag, short whole files and whole-file `--all` reads
  stay plain. Outlines, explicit pages and tagged ranges keep their numbers. One declaration
  (`--symbol` or `--at`) or line range is compact, as described next.
  Either flag on a whole file selects source directly, skipping the automatic overview.
  Page footers still report source positions. File headings, tags and source text stay
  intact. Outline filters always match the numbered entries. For `--around`, explicit
  numbering adds prefixes to the excerpt, while hiding numbers omits the match location.
  MCP `bykit_read` and each `read` request in `bykit_batch` or `bykit batch` accept
  `"line_numbers": true` or `"line_numbers": false`. Omit the field for default formatting.
- `--symbol` can repeat, and after the first file an argument that no file has and that is
  not written as a path or range is another name (`read a.ts -s A B`). Several names or files
  print each declaration under `==> FILE:A-B <==`. What is not found is named in the first
  line (`not read: …`) and the exit code is 1.
- A folder of a file pattern that exists as written is read as a folder, not as a pattern
  (`app/[id]/*.ts`).
- Paths in printed commands are quoted when a POSIX shell or PowerShell would change them, in
  double quotes unless the path holds a character that keeps its meaning there.
- `--symbol NAME`, `--at LINE` and `--lines A:B` put the 1-based inclusive `A:B` range
  above the unnumbered source, unless a line-number flag chooses another format:
  `--line-numbers` numbers every line and `--no-line-numbers` drops the heading too.
  MCP and batch reads with `symbol`, `at` or `lines` do the same when `line_numbers` is omitted.
  CLI `--compact` (`-c`) asks for this format by name, as in
  `bykit read src/main.rs -cs main`. The heading repeats
  on each page. The footer reports the lines shown on that page. The range stays
  in `--json` output. This flag conflicts with both line-number flags.
- In a complete default CLI declaration view or a short single-file `find` result,
  one quoted run of at least four literal spaces or tabs can be hard to count.
  Bykit reports its line and counts on stderr when there is room. This describes
  visible source characters, without interpreting escapes. Source on stdout stays
  unchanged. Explicit pages, budgets, `--json`, `--all`, and explicit declaration
  formatting suppress the note. MCP and batch output stay unchanged.
- `--at LINE`: the narrowest declaration block enclosing 1-based `LINE` (with its docs
  and attributes, formatted like `--symbol`). Out-of-bounds lines or lines outside any
  declaration exit 2.
- `--outline [--match PATTERN]`: declarations with line numbers (functions, classes, types, exports),
  also accepts a directory (walks non-ignored text files: each file's path, then its
  outline); `--match PATTERN` keeps only matching outline lines (regex). The footer of a
  paged outline counts them (`412 declarations`; a directory: `412 declarations in 30
  files`), and so does the header of `--all`. A line ending in `{` or `;` is shown without
  it (not in Markdown): `12: export class Engine extends EventEmitter`.
  regex-based, for TS/JS, Rust, Python (`.py`, `.pyi`) and Markdown (headings). For Go, it
  lists the top level and the lines in groups such as `const (`; a method belongs to its
  receiver type (`Server.Start`), and a line in a group to its keyword (`const.Max`). For
  Java, it lists the types, also those directly inside another one, but not those in methods
  and other blocks. They are found by their brackets, not by their indentation (only a file
  whose brackets or quotes do not fit together is read by indentation). Annotations, comments
  and line breaks can be anywhere before the body, and the outline shows the line of the
  name. A note is the first line of these two outlines:
  `(top level only)` or `(types only)`. Every other file, including `.vue` and
  `.svelte`, gets the general code patterns and the note
  `(may be incomplete: no rules for this file type)`. If nothing is found, the note follows
  `0 declarations`; a blank file has no note. The note is also in the outline of the default
  view. It is part of the text, so it is on page 1 only and, with `--json`, in `output`.
  Lines that start in a comment, a template literal or another string over several lines
  are not declarations (TS/JS, Rust, Python, Go, Java). If brackets or quotes in the file do
  not fit together, no line is hidden, except above the first JSX in the file. From the first
  unclear place on, no more lines are: JSX whose tags, brackets and quotes do not fit
  together (also type parameters such as `<T>(` in a file that can hold JSX, and tags with
  type arguments), or a `/` that could be a division or start a regular expression with
  quotes or brackets in it. The lines inside a JSX element are not declarations, and in Python
  neither are lines that start in brackets or after a `\` at the end of a line.
  A declaration can follow Rust attributes or JS/TS decorators on the same line, if the scan
  is sure there and they start on that line (not in `.vue` and `.svelte`). A JS/TS default
  export without a name (a function, class or value) is listed as `default`, but
  `export default name` is not. Rust `union`s are listed, and a raw name such as `r#type` is
  listed as `type`. A Rust `extern "C" {` block is listed as `extern`, with its items
  indented under it. They belong to the module around the block, so it is not part of the
  owner path. Items on the same line as the block are not listed. Members of a
  class, interface, TS `namespace`, Rust `impl`/`trait`/`mod` or Python class are listed
  indented under their container, one space per level at any depth, as `LINE: signature`
  trimmed and clipped to 110 characters: TS/JS methods, properties, getters/setters,
  constructors and `#private` names with any of `public/private/protected/static/readonly/
  async/override/abstract/declare/accessor`, and `export`ed `function/async function/const/
  let/var/type/enum` in a namespace; Rust `fn` (including `fn new`), `const`, `type`,
  `struct`, `enum`, `union`, `static`; Python `def`/`async def` and class-body assignments.
  A Rust container header may span several lines, including an unindented `where`
  or opening brace. Members of `impl a::B` have owner `B`. Macro invocations such
  as `foo::bar! { … }` are omitted from the member list.
  A container inside a
  container (a nested class, namespace, `mod`, `trait` or `impl`) opens a new level. A Rust
  `impl<T> Trait for Type` is named `Type`. In TS files, overload signatures (a line with
  `(`, ending in `;`, without `{`) directly followed by a declaration of the same name and
  owner fold into it, shown as `  (+N overloads)`.
  C# (`.cs`), Kotlin (`.kt`, `.kts`), Swift (`.swift`), SQL (`.sql`) and CSS/SCSS (`.css`,
  `.scss`) have no note: a lexer skips their comments (nested in Kotlin and Swift), strings
  (C# verbatim, interpolated and raw strings, Kotlin and Swift multi-line and raw strings,
  with the code of `{…}`, `${…}` and `\(…)` interpolations; SQL quoted names and `$tag$`
  bodies), and a parser of their brackets knows where each declaration ends, so `--symbol`,
  `--at` and `symbol --body` give exactly its lines, with the `///` or `/** */` doc
  comments, attributes and annotations above it. C#: `namespace` (also file-scoped
  `namespace A.B;`, which owns the rest of the file), `class`, `struct`, `record`
  (`record struct`), `interface`, `enum`, `delegate`, methods (generic, `async`, `=>`
  bodies, explicit interface members `IFoo.Bar`), constructors (`Type.Type`), finalizers
  (`~Type`), properties, indexers (`this`) and operators (`operator`); fields and top-level
  statements are not listed. Kotlin: `class` (with `data`, `sealed`, `enum`, `value`, …),
  `interface`, `fun interface`, `object`, `companion object` (named `Companion` when it has
  no name), `fun` (`suspend`, generic; an extension function `Foo.bar` has owner `Foo` at
  the top level), `val`/`var`, `typealias` and secondary `constructor`s. Swift: `class`,
  `struct`, `enum`, `protocol`, `actor`, `extension` (named after its type), `func`
  (operators by their symbol), `init`, `deinit`, `subscript`, `var`/`let`, `typealias` and
  `associatedtype`; `#if` lines are skipped, so both branches are read. Members are those
  of the container bodies, not those in function bodies. SQL: each `CREATE [OR REPLACE |
  OR ALTER] [TEMP | TEMPORARY | UNIQUE | MATERIALIZED | …] TABLE | VIEW | FUNCTION |
  PROCEDURE | TRIGGER | INDEX | TYPE | SEQUENCE | SCHEMA | DOMAIN`, case-insensitive,
  named without its schema (`public.users` is `users` with owner `public`), with the whole
  statement up to its `;` outside parentheses and `BEGIN … END`/`CASE … END`. `DELIMITER`
  lines change the delimiter, and in a file with `GO` or `/` batch separator lines a
  function, procedure or trigger without a `BEGIN … END` or `$$` body ends at the separator.
  CSS/SCSS: rules and at-rules with a block at the top level, and those inside `@media`,
  `@supports`, `@layer`, `@container`, `@scope` and `@document`, indented under them, with
  their whole `{…}` block; SCSS top-level `$variables` too. Their name is the selector or
  the at-rule with its prelude, whitespace collapsed (`.btn, .btn-alt:hover`,
  `@media (max-width: 600px)`); each selector of a list, the at-rule keyword (`@media`)
  and, for `@keyframes`, `@mixin`, `@function`, `@layer`, `@property` and similar, the
  bare name (`spin`) and `@keyframes spin` also select it. Rules nested in other rules and
  SCSS control flow (`@if`, `@each`, `@include`, …) are not listed.
- `--symbol NAME`: the declaration block of that symbol. A name matches a top-level
  declaration first and a member only when no top-level one has it, and a type rather than
  its own member of the same name (a C# constructor); `Owner.name` (or
  `Owner::name`) selects a member, where Owner is the container path joined with `.`
  (`Outer.Inner.run`, `store::Disk::open`); when no owner path matches exactly, one that
  ends with it does. `NAME#N` selects the Nth (1-based) of several matches. A name that
  still matches several declarations exits 2. In Rust, `r#type` and `type` are the same name,
  but `r#2` is the second `r`. The error lists up to eight matches as `LINE: selector`, where
  the selector is `Owner.name` when that is unique among them, else `Owner.name#N` or
  `name#N`. A container's block includes its members; an implementation's block starts at
  its first overload signature. In TS/JS, Rust, Python, Go and Java, the block also has what
  is directly above it: doc comments (`/** */`, Rust `///`, any Go comment), attributes,
  annotations and decorators, also over several lines. A decorator must be at the indentation
  of the declaration, with its other lines indented further or starting with a closing
  bracket. Other line comments count only below one of these. A blank line outside a comment
  or any other code ends the search, also code on the same line as an attribute. Line numbers
  stay those of the file, and the outline shows the line of the declaration itself.
  In Python, a block ends at the next line with the same or less indentation, except inside
  brackets or a string or after a `\` at the end of a line, and except comments and closing
  brackets. Comments with that indentation at its end are not part of it. In languages with
  braces, the
  end comes from a scan of the brackets that skips comments (nested ones in Rust), strings,
  JS/TS strings that go on after a `\` at the end of a line, Rust and Go raw strings, Java
  text blocks, Rust character literals, JS/TS template literals (not their `${}`) and regular
  expressions. The block ends at a `;` outside brackets, or after the line that closes its
  `{}` block (in JS/TS, also one that completes its `=`; in Go, after any line outside
  brackets), unless that line or the next one shows that it goes on (`|`, `.`, `=`, `{`,
  `as`, …). A JSX element whose tags, brackets and quotes fit together is skipped as one
  value, so its text can hold quotes. Any other JSX counts as code, and so does all JSX after
  eight of these in a declaration.
  A JS/TS `/` starts a regular expression only where a value has to follow. After
  `)` or `}` it is a division, but without a space after it, it is unclear if it could also
  start a regular expression with quotes or brackets in it (not after `}` below JSX that
  counts as code). The block goes up to the next declaration at the same level, without what
  belongs to that one above it, when a `/` is unclear, the brackets or strings do not fit
  together, JSX that counts as code is outside brackets, or a `<` outside them stays open
  (not in Go, and not for a `<` or `<<` between spaces in a JS/TS value). So it can show too
  much. It can still end too early because of quotes in JSX that counts as code, other
  unrecognised regular expressions, and strings over several lines in languages without
  rules of their own.
- Markdown: `#` lines in fenced code blocks (`` ``` `` or `~~~`, closed or up to the end
  of the file) are not headings, in the outline and for the end of a section.
- `--lines A:B`: that range, unnumbered below its `A:B` heading: a number on every line made
  it about 10% longer than `sed -n`. Add `--tag` for numbered lines with `tag: HEX`
  on the first line of the output. Tagged ranges must exist in full. The 16
  lowercase hex digits encode a 64-bit FNV-1a hash of the original on-disk bytes
  of lines A through B, inclusive. LF and CRLF count as stored, and the last
  line contributes a line break only if it has one. For BOM-marked UTF-16 the
  hash uses the original code units in file byte order. The BOM is outside the
  range for UTF-8 and UTF-16. Tags detect accidental changes and provide no
  security guarantee. `--tag` requires `--lines`.
- `--page N` (without the modes above): page N of the whole file with line numbers.
  `--lines`, `--symbol`, `--outline` page the same way when they overflow. `--all`
  prints the whole file, unnumbered.
- `--around TEXT [--chars N]`: for minified or very long lines, each occurrence (first
  five) as `match i/n at line L, column C:` with N characters (default 300) on each
  side; `…` marks cut text.
- `bykit read FILE --changes`
  prints the whole file and saves an opt-in line-hash baseline on the first `--changes` read,
  then prints only changed line hunks on subsequent `--changes` reads (`--changes-scope NAME`,
  `--changes-reset`); plain `bykit read` never touches this state. Check `bykit read --help`
  and `docs/code-changes.md`.

### `bykit init [--skill]`
In the current repository: write a starter `bykit.json` (detect package manager/check
scripts where obvious), append the agent instruction block (below) to `AGENTS.md`
and/or `CLAUDE.md` if present and not already there. If `CLAUDE.md` starts with an existing
`@AGENTS.md` or `@./AGENTS.md` import, write the guidance once in `AGENTS.md`.
An unchanged block of an earlier version is replaced by the current one. A customized block
stays. Prints what it
changed, one line per file: `created <path>` for a file that did not exist, `updated <path>`
for one that did, and `Already initialized; no changes` when nothing changed. Idempotent.
With `--skill`, install the bundled skill under `.agents/skills/bykit/SKILL.md`.
When `.claude/` or `CLAUDE.md` exists, install it under `.claude/skills/bykit/SKILL.md` too.

### `bykit hook install` and `bykit hook uninstall`

Opt in to a Bash hook in this Git repository. Without an agent flag the target is Claude Code
(`.claude/settings.local.json`, PreToolUse and PostToolUse), as in earlier versions. Choose agents with
`--agent AGENT` (repeatable: `claude`, `codex`, `gemini`, `opencode`, `grok`, `antigravity`,
`all`) or the flags `--claude`, `--codex`, `--gemini`, `--opencode`, `--grok`,
`--antigravity` and `--all`. In `hook install`, `hook uninstall` and `hook status`, `--all`
means every agent and nothing else: it is not the global `--all`, so no `~N chars` line is
printed and `--json` reports `"page": 1`:

| Agent | Project file | Registration |
|---|---|---|
| Claude Code | `.claude/settings.local.json` | `hooks.PreToolUse` and `hooks.PostToolUse`, each matcher `Bash\|PowerShell\|Grep`, `bykit hook claude`. Strict mode redirects supported `Grep` file-list searches to `bykit_find`. Filename globs stay native. Setup upgrades earlier matchers in place and adds a missing `PostToolUse` entry; until then `doctor` reports the hook as `outdated`. |
| Codex | `.codex/hooks.json` | `hooks.PreToolUse` matcher `Bash`, `bykit hook codex` |
| Gemini CLI | `.gemini/settings.json` | `hooks.BeforeTool` matcher `run_shell_command`, `bykit hook gemini` |
| OpenCode | `.opencode/plugins/bykit.js` | plugin that calls `bykit hook opencode`: `server` with `tool.execute.before` and `.after` (tool `bash`) for OpenCode 1, `setup` with `execute.before` and `.after` (tool `shell`) for OpenCode 2 |
| Grok | `.grok/hooks/bykit.json` | `hooks.PreToolUse` and `hooks.PostToolUse` matcher `Bash`, `bykit hook grok` |
| Antigravity | `.agents/hooks.json` | named `bykit` group with `SessionStart` and `PreToolUse` matcher `run_command`, `bykit hook antigravity` |

Antigravity receives a short `injectSteps` reminder at session start. For supported
`run_command` calls, the hook returns only `overwrite.CommandLine`. It preserves native
reads and edits and skips daemon commands, sandbox bypasses and unknown arguments.
Setup preserves disabled groups and removes only Bykit's old `Bash` hook when migrating.

Grok sends its own field names (`toolName: run_terminal_command`, `toolInput`); the hook reads
both these and Claude Code's names. Grok does not read the project file `.grok/settings.json`
that earlier versions wrote, so install and uninstall remove Bykit's entry from it.

Install adds Bykit's entry once; a second install changes nothing. Uninstall removes only that
entry, drops the `hooks` containers it leaves empty, and preserves every other key and hook.
The OpenCode plugin file belongs to Bykit as a whole: install refuses to replace a file that
Bykit did not write, and uninstall deletes only its own file. All selected files are checked
before any is written, so an invalid file or a protected path leaves every agent unchanged.
Both commands honor `BYKIT_READ_ONLY`, protected paths and the events log.
`bykit hook status [--agent ...]` (read-only) lists every agent, or the selected ones, as
`installed`, `not installed` or `unreadable`; `bykit doctor` shows the same under `hooks`.
Bykit must be on the agent's PATH.

The hook rewrites literal `npm test`, `node --test`, `cat FILE`, `grep [-F] WORD FILE`,
`head -n N FILE` (also `-N`, `-nN` and no count) and `sed -n 'A,Bp' FILE` into compact Bykit
commands. In Claude Code's auto mode every command stays as written: it was reviewed before the
hook runs, and a changed one can be denied.
A `node`, `bun`, `deno`, `tsx` or `npx` command that is word for word `scripts.test` of the
`package.json` in its folder is a test run too: it is what `npm test` runs.
For two to eight verified text files, `cat` becomes `bykit read --all -- FILE...`.
`grep -r` becomes `bykit find --as-grep`, and `rg` and `rg --files` become `bykit find
--as-rg` (see `find`).
A `grep -E` pattern that `find` reads differently stays as written: back references, escapes
other than `\w \W \s \S \b \B` and punctuation (`\d` is a plain `d` to grep), brackets
that hold a backslash, a `[` or a doubled `&`, `~` or `-`, a repetition of nothing (`a|*b`,
`(?:a)`), a `?` after another repetition (`a+?`), a `)` without its `(` and braces that are
not `{N}`, `{N,}` or `{N,M}`. An `rg` command that names a file with a NUL byte in its first 64 KB stays, too.
`git diff REV` becomes `bykit diff --base REV` only for `HEAD` or `@` with any `~N` and
`^N` steps: `--base` compares with the merge base, which is REV only when HEAD holds it.
Other revisions stay as written; ranges (`A..B`, `A...B`) go to `bykit diff` unchanged.
Hook statistics classify the invocation after a literal `cd DIR &&` even if the
directory is outside the permitted rewrite root. On Windows,
Codex, Grok, Antigravity and OpenCode 2 under PowerShell also recognize literal `Get-Content FILE -TotalCount N` (including
`-Path` and `-LiteralPath` forms). File reads use bounded text checks before rewriting.
A plain `curl [-s] [-S] URL` GET (including `-sS`, `--silent`, or `--show-error`)
with exactly one literal URL that
`bykit http` accepts (`http://` to a loopback host) becomes `bykit http URL`; any other
flag, `https://`, a remote host, an expansion in the URL, a pipe, redirection or `;` chain
stays as written. In particular, curl handles redirects and HTTP failure exit codes itself
when `-L`, `--location`, `-f`, or `--fail` is present.
Longer Claude test timeouts are carried into `bykit run`. Semicolon chains, loops,
heredocs, multiple `&&` operators and unsupported pipelines stay as written.
Claude can assign different prefixes to MCP tools installed directly and through
plugins. When discovery is needed, search for the short tool name. A strict
Grep redirect also supplies a CLI fallback when neither MCP tool is loaded.
The host applies its permission rules to the rewritten command. Plan-mode and
outside-sandbox calls keep their original input. Strict redirects return a denial
with a suggested tool. Rewrites use `hookSpecificOutput.updatedInput` for PreToolUse hosts,
`hookSpecificOutput.tool_input` for Gemini CLI BeforeTool, and `{"command": ...}` for the
OpenCode plugin.

#### Note for a model that asks for one step per reply

Every reply reads the whole conversation again. When a model asks for two single reads,
searches, edits or tests in a row, `bykit hook claude` adds one line to the second
(`hookSpecificOutput.additionalContext` of `PreToolUse`). `bykit hook codex` adds it to the
first, because Codex models rarely join steps on their own. It says to ask for steps that do
not need each other's result in one call. A session sees it at most twice, at least 20
calls apart. Calls less than 1.5 seconds apart count as one reply, and joined steps
(`A; B`, `A && B`) or another command start the count over. Codex gets it only on a call
that is not rewritten. The other hosts have no field for the model in that event. For
Antigravity the `SessionStart` reminder says the same.
`steps.json` in the state directory holds a hash of up to 16 session ids with counters.
Claude Code starts its `Explore` and `Plan` subagents without the user's `CLAUDE.md`, so they
never see the guide of `bykit setup`. Their first call (`agent_type` in the event) gets a short
form of it in the same field, unless it already runs bykit.
In a long session Claude goes back to `cat`, `sed -n` and `grep`. When a script reads files with
them and is not rewritten, `bykit hook claude` lets it run and adds one line that names the bykit
commands to use from the next call on. It rests for the next 19 calls. Scripts with a
here-document, pipes from other programs and commands that already run bykit get none.
`BYKIT_STATS=off` or `BYKIT_HOOK_STRICT=0` turns all these notes off, and nothing is written.

#### Output compaction after a call (`PostToolUse`)

Most shell commands are compound and stay as written, so `bykit hook claude` shortens what
the model sees after `Bash` and `PowerShell` (`stdout`) and `Grep` in content mode
(`content`). It replies with `hookSpecificOutput.updatedToolOutput`: the `tool_response`
with that one field changed. Every path, line number and text stays, in order:

- Terminal escapes and the `\r` of `\r\n` are removed.
- At least 6 neighbouring lines that are each one path with a folder become
  `folder/ name name name`, one line per run of the same folder. Only when the command runs
  `git ls-files`, `git diff|show|log --name-only`, `find`, `fd`, `ls`, `dir`, `Get-ChildItem`
  (`gci`), `rg --files`, or `rg`, `grep`, `git grep` with `-l`, and nothing in the command
  prints the lines of a file (`cat .gitignore; find src` stays as it is, as those lines can look
  like paths). Filters behind a `|`, redirections, `$(...)`, groups and PowerShell blocks are
  understood; a program the hook does not know counts as one that prints lines. So do a patch
  (`git show`, `git log -p`), the `.Line` of a `Select-String` result, and a printed variable
  that holds the output of such a command. A run with a
  space or quote in any path stays as it is.
- Two or more neighbouring `PATH:LINE:TEXT` lines of one path become a `PATH` line and
  `LINE:TEXT` lines, if the command prints no other lines or the path has a folder or an extension; `PATH-LINE-TEXT` context lines join the group. A blank line separates
  a group from a following line of another kind. For shell tools only when the command runs
  `grep`, `rg`, `git grep`, `Select-String` or `findstr`; for `Grep` always.

Text printed from a file therefore keeps its lines. A command with `<<` gets the first
step only. The hook replies only when it saves at least 200 characters and 5%, and prints
nothing for any other shape, `interrupted`, `isImage`, output that Claude Code saved to a
file, input over 256 KiB or invalid JSON. Other fields of the result pass through. `BYKIT_DISABLE_HOOK` turns it off. A reply is logged
as hook outcome `compact_output` with `rawBytes` and `outBytes`.

Grok and OpenCode get the same for their shell tool, OpenCode also for `glob`. Grok's model
reads a text with its own `exit: N` line, so the reply is that text as a string
(`updatedToolOutput`). The OpenCode plugin sends the text in `output`, takes `{"output": ...}`
back, and does not call Bykit for a text under 200 characters. Codex and Gemini CLI get no such
entry. Antigravity's `PostToolUse` does not tell the hook what the tool printed.

`bykit hook <agent>` is that handler: the host starts it with the event on stdin (a pipe or a
file). Typed at a terminal it reads nothing, prints an error that names
`bykit hook install --agent <agent>` and exits 2.

### `bykit setup [--global] [--binary PATH] [--agent A]... [--all] [--dry-run] [--uninstall] [--print] [--no-hooks] [--mcp] [--no-mcp] [--no-instructions] [--no-skill]`

Configure MCP servers, Bash hooks, marked agent instructions (`<!-- bykit:start --> ... <!-- bykit:end -->`), and (in project scope) starter skill/init files in one atomic step.
Target agents are selected with `--agent` (`claude`, `codex`, `gemini`, `cursor`, `opencode`,
`grok`, `antigravity`, `windsurf`, `hermes`, `pi`, `omp`, `all`) or `--all` (which means every
agent, not global `--all`; next to an `--agent` it adds nothing).

- **Project-only mode (default, no `--global`):** runs inside a Git repository and never writes to
  user-global home directories. Without `--agent` or `--all`, detects project markers (`.claude/` or
  `CLAUDE.md`, `.codex/`, `.gemini/`, `.cursor/`, `.opencode/` or `opencode.json`, `.grok/`,
  `.antigravity/` or `.agents/mcp_config.json`, `.hermes/`, `.pi/`, `.omp/`) and exits 2 with the
  valid choices if none are found.
- **User-global mode (`--global`):** works outside Git repositories and targets detected agents under
  `$HOME` / `%USERPROFILE%`. In auto-detect mode (no explicit `--agent` or `--all`), a single
  malformed agent config is skipped with a note so other detected agents still succeed. `--binary PATH`
  overrides the executable written into MCP and hook entries (and passes `--self` to global hooks).

Claude Code uses the CLI, and a registered MCP server costs about 870 tokens in every model
turn. So setup adds Claude's `bykit` MCP entry only with `--mcp` (refused with `--no-mcp`), and
otherwise prints a `note:`. An existing `bykit` entry is still kept and refreshed, `--uninstall`
removes it, and `--print` is unaffected. Other agents get their MCP entry by default.

MCP, hook, and marked instruction targets:

| Agent | Project MCP / instructions | Global MCP / hook / instructions (`--global`) |
|---|---|---|
| Claude Code | `.mcp.json` · `CLAUDE.md` | `~/.claude.json` · `~/.claude/settings.json` · `~/.claude/CLAUDE.md` |
| Codex | `.codex/config.toml` · `AGENTS.md` | `~/.codex/config.toml` · `~/.codex/hooks.json` · `~/.codex/AGENTS.md` |
| Gemini CLI | `.gemini/settings.json` · `GEMINI.md` | `~/.gemini/settings.json` (MCP + hook) · `~/.gemini/GEMINI.md` |
| OpenCode | `opencode.json` · `AGENTS.md` | `~/.config/opencode/opencode.json` · `~/.config/opencode/plugins/bykit.js` · `~/.config/opencode/AGENTS.md` |
| Cursor | `.cursor/mcp.json` · `AGENTS.md` | `~/.cursor/mcp.json` |
| Grok | `.grok/config.toml` · `AGENTS.md` | `~/.grok/config.toml` (TOML MCP + hook) · `~/.grok/AGENTS.md` |
| Antigravity | `.agents/mcp_config.json` · `.agents/hooks.json` · `AGENTS.md` | `~/.gemini/config/mcp_config.json` · `~/.gemini/config/hooks.json` · `~/.gemini/GEMINI.md` (legacy-only homes keep `~/.gemini/antigravity/mcp_config.json` and `~/.antigravity/hooks.json`) |
| Windsurf | `--print` only | `~/.codeium/windsurf/mcp_config.json` |
| Hermes | `AGENTS.md` (`--print` for MCP) | `~/.hermes/config.yaml` (`mcp_servers.bykit`) |
| Pi (`pi`) | `AGENTS.md` | `~/.pi/agent/AGENTS.md` |
| Oh My Pi (`omp`) | `AGENTS.md` | `~/.omp/agent/AGENTS.md` |

`bykit setup --print --agent <A>` prints the ready-to-paste JSON/TOML MCP snippet without touching
disk (unpaged and unwrapped).

`bykit setup --print-instructions` emits a JSON object with `owner` and `child` strings
derived from the managed block. Hosts can use these when the provider has no managed
instructions. The command requires no agent or repository and works in read-only mode.
The block recommends `bykit find NAME FILE` for a single line,
`bykit read FILE -s NAME` for a full definition and `bykit read F 'D/*/F'` for several files
or a pattern.
Both host hints include `bykit sql DB --discover` or one SQL query,
`bykit diff --tree` for tracked paths and `bykit log FILE` for error triage.
Repeat `-e` with `-c` for independent counts. The line says `RE`, not `P`: agents took `P`
for plain text and repeated the count with a regular expression.
`inspect` covers definitions and callers. Use `-s` only for a known symbol name.
The owner hint fits 183 characters and the child hint fits 148.

A host that already provides these instructions can set `BYKIT_HOST_GUIDED=1`
in its provider and MCP child processes. This omits the default MCP
`initialize.instructions` string and the Antigravity `SessionStart` reminder.
The specialized guides for `--batch-only` and `--browser` remain available.
Tool schemas, root validation, permissions and hook behavior are unchanged.
Leave the variable unset for ordinary standalone use.

Project `setup` migrates an exact standalone `init` block in place. Modified text
is preserved. A later `init` skips files with the setup marker. `doctor` recognizes
both formats and follows the existing CLAUDE.md import of AGENTS.md.

Unless `--no-instructions` is given, `setup` appends or updates a short marked block
(`<!-- bykit:start --> ... <!-- bykit:end -->`) in each target agent's instruction file without
modifying foreign content (skipping project `CLAUDE.md` when it starts with `@AGENTS.md` and
`AGENTS.md` is also managed). `--uninstall` removes only Bykit's own MCP entries (pruning empty
containers), hooks, and the marked instruction block (deleting the `.md` file only if it becomes
empty). All target files (hooks unless `--no-hooks`, MCP unless `--no-mcp`, instructions unless
`--no-instructions`, and project `bykit.json`/`SKILL.md` unless `--no-skill`) are validated and
checked against `BYKIT_READ_ONLY` and `protected_paths` before any write occurs. Before modifying
pre-existing files (when not `--dry-run`), originals are backed up to a timestamped folder under
Bykit's local state directory (`%LOCALAPPDATA%/bykit/backups/` or `~/.local/state/bykit/backups/`)
and reported with a `backup:` line. `--dry-run` prints planned operations without writing or creating
backups. `bykit doctor` reports project MCP and hook health per agent. It tests the
local MCP handshake only when the configured executable resolves to the running
Bykit binary. Other executables remain unverified. This does not test the host's
own connection. `bykit mcp --batch-only` lists and accepts only `bykit_batch`.

### `bykit update [--check | --auto on|off]`
Replaces a standalone binary with the latest GitHub release, in its own folder, through the
published install script and its checksum test. It then rewrites the marked blocks that already
exist in global instruction files. MCP entries and hooks stay as they are. `--check` only
compares versions. Copies owned by Bycoda, npm or Homebrew are refused with the command that
updates them. `BYKIT_VERSION` picks a version. This and `--auto` are the only bykit commands
that contact the internet on their own account, and nothing does so unless asked.

`--auto on` updates now and then once a day: the first bykit call after 24 hours starts
`bykit update` in the background and does not wait for it. Its output is in `update/auto.log`
in the local state directory. `--auto off` stops it. `BYKIT_READ_ONLY` refuses updates.
The install scripts ask once in a terminal whether to turn it on, with no as the default;
`BYKIT_AUTO_UPDATE=1|0` answers in advance. Without a terminal it stays off.

### `bykit stats [--since 7d] [--json] [--savings | --ui [--port PORT] [--no-open] [--for SECONDS]]`
`--savings` groups local calls by agent and command. Only calls with both raw and
emitted byte counts contribute to net savings. Negative savings indicate output
growth. Dividing the byte difference by four gives a rough output token estimate.
This does not measure the entire model conversation, cache usage or billing.

Reads the stats log (`%LOCALAPPDATA%/bykit/stats.jsonl` / `~/.local/state/bykit/`):
per command count, total output chars, truncated chars saved, failures
(`find: 3 calls, 2140 output chars, 0 truncated chars saved, 1 failure`).
Each log line: `{ts, cmd, cwdHash, exit, outChars, truncatedChars, ms, page, reason?, timeoutPhase?, v?,
rawBytes?, summaryKind?, agent?, hookOutcome?, outBytes?}` — `page` is the requested page number, `"all"`, or null for
commands that never page (`run`, `check`,
`serve`, `wait`, `ask`, `mv` without `--refs`); `v` is the bykit version that wrote the line (absent before 0.2.6; such lines
still count). `reason` is present on nonzero exits and contains a short category. A complete
`find` with no matches records `no_matches` (exit 1). An incomplete scan for `find` (exit 1)
or `json --unused-in` records `partial`. Other errors are classified before any config warning
is put above them. No file contents, paths, or arguments are logged.
Hook outcomes count rewrites, redirects, shortened outputs (`compact_output`), commands
already using Bykit and pass-through categories. A pass-through may be intentional. Agent names come
from the hook protocol, a recognized `BYKIT_AGENT` value or a single recognized
host environment marker. Unattributed measurements use `unknown`. For measured
runs, saved bytes equal raw output bytes minus printed bytes and may be negative.
Browser timeouts in `page` and `shot` can include a fixed `timeoutPhase`
(for example, `browser_connect`, `navigation`, `load`, `selector`, or `capture`).
The summary counts phases separately under `timeout phases` (JSON: `timeoutPhases`).
Older records still count toward `timeout` with no phase.
A `run`/`check` command that ran and failed is `timeout` when bykit killed
it at its deadline, `interrupted` when a signal to bykit stopped it (Unix; also `ask`, and
a one-shot `page` or `shot`), otherwise `command_failed`; the command's output is never
matched. Input
errors of `run`/`check` themselves (empty command, unknown check, bad `--timeout`) are
classified like any other error. `edit`: `not_found`, `multiple_matches`, `schema`,
`exists`, `changed`, `io` or `other`; of several failed edits, the first one counts. Other
commands: `io`, `path_syntax`, `not_found`, `multiple_matches`,
`read_only`, `sql_syntax`, `timeout`, `refused`, `usage`, `browser`, `network`, `script`, `git`,
`data`, `config`, `command_failed` or `other`. SQLite lock errors use `database_locked`.
Port failures distinguish `port_lookup`, `port_stop_failed`, `port_still_in_use`, and
`port_protected`. Argument errors and page-range errors carry `usage_unknown_flag`,
`usage_missing_arg`, `usage_conflict`, `usage_bad_value`, `usage` or `page_range`. The text
report appends the reasons per command, most frequent first: `(not_found 3 · schema 1)`; when
the window holds more than one version, each line adds per-version failures oldest first,
`[unversioned: 12/100 failed · 0.2.6: 1/80 failed]`; when any call asked for a page other than 1,
`; pages: 2+ ×14 · all ×4359`. `--json` adds `reasons`, `versions` (`{count, failures}` per
version, `unversioned` for lines without `v`) and `pages` (`1`, `2+`, `all`) maps, each omitted
when empty. Lines logged under `cli` (argument errors outside any subcommand) are reported
like a command when they carry a `reason`; older `cli` lines without one stay hidden.
After a `run` or `check` child starts, `rawBytes` records the size of the shared stdout/stderr
log when bykit finishes waiting, if known. The file grows as the child writes, and a detached
descendant can append more after the measurement. `outChars` still counts Unicode characters
in bykit's printed output, including its footer, the final newline and any JSON wrapper.
The counts use different units and include different content, so subtracting them
does not measure a saving. Counting characters in every raw log would require a
read on paths that only use file metadata for the measurement. The fixed `summaryKind` values
are `plain` (only the tail), `full` (`--all`), `generic` (diagnostics selected by the general rules),
`gh_logs`, `pytest`, `cargo_test`, `tsc`, `eslint`, `vitest`, `jest`, `go_test`,
`npm_install`, `docker_build`, and `unavailable` (a size was known, but waiting for the
command or processing its output failed). The runner name also covers its summary inside a script wrapper. Failures and
timeouts can carry both fields. The kind can identify the tool, but it always comes from this
list: it never holds arguments, paths, check names or text from the output. Records from before these fields still count in the existing totals.
A `check` with several names logs one record for the call, not one per check, because
`outChars` is the size of the one output of the call and cannot be split between checks, and
because `calls` and the measured call count stay the number of invocations. `exit` and
`reason` are those of the first failed check; `rawBytes` is the sum of the log sizes of
all checks that started (checks that did not run add nothing); `summaryKind` is that of
the first failed check that was measured, else of the first measured one.
Text adds a measured call count, log bytes at wait end, printed Unicode characters
including footer, newline and JSON wrapper, and counts by kind. JSON adds
`runOutput` with `count`, `rawBytes`, `outChars` and a `kinds` map, once per
measured command. The addition only includes records with both fields and is omitted
when there are none. Unrecognized non-null kinds, including non-string values,
are reported as `unknown`. Missing or null kinds still count in the overall totals.

`BYKIT_STATS` set to `off`, `0`, `false` or `no` (any case) disables logging for that process;
any other value leaves it on.

With `BYKIT_STATS=routing`, the stats report adds a per-agent breakdown.
JSON records under `--json --all` and the dashboard aggregate expose
`agents.<name>.routing`. Its `invocations` sums `cli`, `mcpSpecialist`,
`mcpBatch` and `mcpOther`. Each batch counts once. `hookEvents` and
`otherEvents` are separate. CLI counts include rewritten commands. There
is no correlation ID to prove which CLI invocation followed a given rewrite.
The breakdown uses existing local events and logs no new arguments or results.

With `--ui`, `bykit stats` starts a read-only local HTTP dashboard bound strictly to `127.0.0.1`
(default ephemeral `--port 0`), generates a 128-bit session token from OS randomness, and prints
`http://127.0.0.1:<PORT>/#t=<TOKEN>` on the first line (flushed immediately). Only `GET` and `HEAD`
requests with an exact loopback `Host` (`127.0.0.1:<PORT>` or `localhost:<PORT>`) are accepted;
`/api/stats` additionally requires the token in `X-Bykit-Token` (compared in constant time) and
accepts an optional `?since=24h|7d|30d|all` filter. All responses carry strict CSP and isolation
headers with zero inline scripts or external assets. The dashboard displays measured
metrics including `truncatedChars` for paging and `rawBytes` and `outBytes` for measured runs, plus an optional
client-side `localStorage` estimator for paged-out context. `--no-open` suppresses opening the
system browser (which only happens on a terminal); `--for SECONDS` stops the server after the given
duration, and the server otherwise stops after 15 minutes of inactivity or on Ctrl-C. `--port`,
`--no-open` and `--for` require `--ui`; `--ui` cannot be combined with `--json` or `--page`.

Session auditing is disabled unless the local Bykit state directory contains a
regular `session-audit.sha256` file holding a 64-digit hexadecimal digest. The
Bycoda desktop test integration checks this digest against the local audit helper
before running `bykit stats --audit --json`. Removing the file disables both
the command and the dashboard scan. Standard statistics are independent.
For an offline output-token check, run
`python bench/audit_run_tokens.py --version 0.4.30 --state STATE_DIR --sessions CODEX_HOME/sessions --hours 24`
with Python 3.11+ and tiktoken. Pass the Bykit state directory containing
`stats.jsonl` and the opt-in marker. This separate script counts UTF-8 logs
(up to 8 MiB) and normalized Codex command output using o200k_base. It requires
a matching log path, size, exit status, timestamps and recorded output byte
and character counts. Missing logs and unpaired calls contribute no estimate.
For MCP, the script counts tool response text separately using unique tool,
second and character-count matches. This weaker match does not prove transcript
coverage. Neither count measures billing or a whole session without Bykit.

The optional **Check sessions** action uses the same token and loopback checks for
`/api/audit`. It covers the running version's last 24 hours independently of the
chart range. It compares measured `run` output sizes across agents and looks for
records of all eight read-only MCP tools in recent Codex JSONL files under `CODEX_HOME` (default
`~/.codex`), in `sessions` and `archived_sessions`. A match requires one stats
record across versions and one distinct Codex call ID with the same working
directory hash, tool name, completion second, response character count and page number.
This is corroboration by metadata. Missing matches can reflect other clients,
clock boundaries, incomplete history or ambiguous records.

Each project's `totals.mcp` counts all eight tools, including one call per batch.
`totals.direct` counts the seven dedicated tools and `totals.tools` groups calls
by tool name. Each group reports `calls`, `laterPages`, `matched`, `transcriptFull`
and `transcriptPartial`. The original flat fields retain their batch-only meaning.
Turn records include `mcpCount`, `directCount` and per-tool counts.

For a matched MCP call, the audit checks the direct function output by call ID
or its enclosing Codex custom tool output by wrapper ID. An exact text block or the
entire response embedded verbatim (at least 32 bytes) counts as full.
A matching interior block, prefix or suffix of at least 96 bytes is evidence
of a partial match. Other cases stay unverified. The text comparison runs
in memory during the scan. These counts measure recorded text overlap and
cannot establish attention, provider receipt or billed usage.

The dashboard caches session offsets and matching metadata in memory until exit.
Each check reads at most 1 GiB of session data and skips lines over 8 MiB.
The response includes folder basenames, short hash and turn identifiers, times
and aggregate counts. Prompts, arguments, full paths and tool results stay out
of the response. No session scan runs on CLI or MCP calls.

### Bounded search execution

`find` enumerates ignored-aware paths with `ignore::WalkBuilder::build_parallel`,
sorts/deduplicates paths, then searches sorted batches of 64 files with up to eight
workers and `grep-searcher` per file. One folder, or several of which none holds another,
is searched while it is walked, for the first quarter of the scan deadline; after that the
walk only lists, and the files it has not searched follow in sorted batches. The results are
in path order either way. Content scanning runs to the end so the total is known:
every matching line of every file is collected, then paged. `--files` stops at a
file's first match; `--count` counts all matching lines. Binary files stop at NUL;
BOM-marked UTF-16 is decoded by grep-searcher.

For a complete, short multi-file count, the default CLI also prints the total
number of matching lines on stderr. A line counts once even if it contains
several matches. The per-file counts on stdout are unchanged. Partial scans,
explicit pages or budgets, `--all`, `--json`, MCP and batch omit this note.

The early stop on budget is gone; it is replaced by a 2-second scan deadline, checked
between batches (the first batch always completes). `--all` has no deadline. If the
deadline is hit, results and page count cover only the first files in path order, up to the
first one that was not scanned, and the footer
says `page 1/≥7 · <summary> · scan stopped after 2s, narrow the query` (JSON adds
`"partial": true`). The `≥` also appears when unreadable paths or broken ignore rules were skipped. Tests shorten the deadline with `BYKIT_SCAN_DEADLINE_MS`; it is not
a user setting.

Footer summary is `412 matches in 63 files` (`--files`: `63 files`). When there is more
than one page, page 1 starts with an index of the whole result, at most half the page, and
a blank line:

```
412 matches in 63 files, ~38,000 chars with --all; where:
host/: 60 in 12 files
src/features/chat/: 180 in 21 files, 4 subdirectories
src/shared/ui/Button.tsx: 60
src/shared/ui/Menu.tsx: 35
src/*: 77 in 28 files
```

It starts from one entry for all matching files (the longest common directory) and opens
the entry with the most matches (ties: the first) into its directories, collapsed while a
directory holds only one, and its files, as long as the lines fit; an entry that does not
fit stays closed. A directory's files sit beside its subdirectories as one entry
`dir/*`, which can open in turn. Every matching file is counted exactly once, so the entries
cover the whole result, and the parts with the most matches get the most detail. A file is
`path: matches`; a directory `dir/: matches in N files`, with `, N subdirectories` when it
has more than one. With `--files` and `--count` the entries are directories only and say
`N files` (`--count`: matches and files). The rest of page 1 and the next pages hold the
result. Stats' saved-character count covers output not shown on the requested page.

## Wave 2 commands

### `bykit diff [paths…] [--staged] [--base REV] [--file PATH]`

`bykit diff --name-only [paths…]` prints the tracked paths changed against the index, like
`git diff --name-only`. Add `--staged` to compare the index with HEAD. Both use a single
Git query, omit untracked files and print `no changes` for an empty result. This mode
does not accept ranges, `--file`, `--base`, `--status` or `--conflicts`.

`bykit diff --tree` selects the same paths as `--name-only`, including with `--staged`
and path filters. It folds consecutive shared directories into headings that end
in `/`, with two spaces per level. The order and Git-quoted paths are preserved.
Short top-level headings may be joined to their children when the local token
estimate favors repeating the prefix. This estimate depends on the tokenizer.
The list stays flat if folding would not shorten it, a name starts with a space
at a component boundary, or the tree would need paging. Use `--tree --all` for
the whole tree regardless of the page budget. Plain `--name-only` keeps one full
path per line.

`bykit diff --status [paths…]` shows branch and ahead/behind information, then
staged, unstaged, conflict and untracked counts by folder. Rename and conflict
paths are listed separately. `bykit diff --semantic` reports declarations added, removed, or edited across
Git's changes using outline rules plus a line diff; check `bykit diff --help` and
`docs/code-changes.md`.

Uses Git CLI (30-second deadline for each invocation; no external diff/textconv).
By default the Git helper uses the system search path. On Windows, Bykit can
skip the extra launcher process for the recognized Git for Windows
2.56.1.windows.1 x64 UCRT64 installation. It checks the SHA-256 of the resolved
`cmd/git.exe` and reproduces the launcher's HOME, PATH order, MSYSTEM and
PLINK_PROTOCOL for the Git child only. Unknown launchers, nonstandard layouts,
ambiguous home directories and installations with `etc/git-bash.config`
keep the launcher. This optimization only applies to internal Git queries.
Set the process environment
variable `BYKIT_GIT` to an absolute path to a trusted Git executable to select it for
Bykit's Git queries only. An explicit path always runs as supplied, including
a path to the launcher itself. On Windows the path must end in `.exe`. An empty value
keeps the default. An invalid override fails rather than falling back. A direct
Git executable can avoid launcher startup costs, but may also omit environment
setup for filters or credential helpers. Leave the variable unset if needed.

Default lists what changed from HEAD to the working tree, staged and unstaged together
(`git diff HEAD`, renames found), grouped by folder: a line starts with the folder from the
repository root and a final `/`, then names its files, separated by `, `:
`src/app/ main.rs +2 -1, new.rs A +3 -0`. Files at the root are on lines without a folder.
A file is `NAME +A -R` with Git's one-letter status before the counts (`A`, `D`, `T`, and `U`
for every conflicted file, also one that is the same as in HEAD); `M`, the most common, is
left out. The root comes first, then the folders by name; files are sorted by name. A line
holds up to 120 characters unless one file needs more, so pages, which end between lines,
seldom split a folder; the next line of a folder starts with the folder again. A rename has a
line of its own with whole paths, `old -> new R +A -R`, after the other files of its folder,
and so does a path that holds a control character, `, `, ` -> ` or `/ `, or whose last word
is one capital letter (`Plan B`): it is quoted (`"b/one, two.rs" +1 -0`). Counts are line
changes from HEAD; binary changes have zero textual line counts. Final line: `untracked: N`
(individual files, as `git status --untracked-files=all` counts them, including with
`--staged`). Optional path arguments filter the files and the untracked count using Git
pathspec semantics, after `--`. The footer of a paged list says `N changed files` (files, not
lines). `--staged` lists the index against HEAD the same way, with index counts. A change
that only the index has (staged, then undone in the working tree) shows only with `--staged`.
Before the first commit the list compares the empty tree with the working tree (every tracked
file is `A`), and `--staged` the empty tree with the index.
- Up to 0.4.1 the list had a row per file, `path  XY  +A -R`, with Git's two-column porcelain
  status and counts that summed index and working-tree changes. It needed `git status`, which
  checks every tracked file again after the diff has; the list now takes about half the CPU
  time on macOS and less on Windows, and fewer tokens than `git diff --stat` for the same files.
- Git processes: 2 at the same time for the list: the diff (`--raw --numstat -z HEAD`, or
  `--cached`) and `git ls-files -t -z --others --unmerged --exclude-standard --full-name` for
  the untracked files and the conflicts (with the pathspec `:/` when no path is given, so that
  a folder below the root counts the whole repository). Before the first commit, up to 4 more
  run after the diff fails: HEAD, the Git folder, the empty tree's ID (it depends on the
  object format), and the diff against it. Outside a repository the error is that of ls-files.

A range, `bykit diff A..B` or `A...B`, lists the files of `git diff A..B` (`A...B`: from the
merge base) the same way, without the untracked line, or `no changes`.

`--base REV` lists what changed since the merge base of REV and HEAD, up to and including
the working tree: commits on this branch, staged and unstaged changes, and untracked files
(counted, as always). With `--staged` it stops at the index: the merge base against the index,
so unstaged edits and deletions that are only in the working tree are left out (conflicts, the
untracked count and the status letters work as without `--staged`). Changes that only REV's side
made do not appear. bykit does not run `git fetch`; in a partial clone, Git may still download
missing objects.
The first line names the merge base, `base: ID8 (merge base of REV and HEAD)` (the first 8
characters of its ID); with several merge bases it says so,
`base: ID8 (merge base of REV and HEAD; the first of N merge bases)`. The files then follow
in the format of the list above (`U` for every conflicted file, also one that is the same as
in the merge base), with counts from the merge base to the working tree (with `--staged`, to
the index). Path arguments filter the files and the untracked count. The
`N changed files` summary and JSON (`output`, `page`, `pages`, `truncatedChars`) work as
without `--base`; the base line is not a changed file. With `--file`, there is no base line:
the output is the diff, or the answer, of the `--file` rules, which can put a note about a
rename first.
- `--base` and `--staged` can be used together (they were a usage error before). Git compares
  the merge base with the index (`git diff --cached ID`), for the list and for `--file`.
- REV is resolved once, to the full ID of a commit (`git rev-parse --verify REV^{commit}`,
  so an annotated tag works and a branch, tag, ID or `HEAD~2` are fine); the diff gets only
  that ID. If REV cannot be resolved, Git gets it again to find out why. A REV that starts with
  `-` is refused before Git runs, so it can never be read as an option, and so is one with `..`
  in it (`A..B` and `A...B` are not revisions). An empty REV is refused too.
- `:/TEXT` (the newest commit whose message matches) works: it takes the rest of REV as its
  text, so `^{commit}` is not added to it. `REV:PATH`, `:PATH` and `:N:PATH` name a file, a
  folder or a submodule entry of a tree, never a commit: they are told apart by a colon outside
  `{…}` (a colon inside braces, as in `HEAD@{yesterday 10:00}`, belongs to a date or a
  pattern), `^{commit}` is not added to them (it would become a part of the path and could find
  another file), and they end in `REV:PATH is not a commit`, or in `unknown or ambiguous
  revision` if the path is not there.
- If REV and HEAD have several merge bases (after merges that cross), the one that
  `git merge-base REV HEAD` prints is used. bykit asks for `git merge-base --all`, whose first
  line is that same one, and the base line says how many there are (see above).
- Errors, all exit 2 with one line: `--base REV: a revision cannot start with '-'`,
  `--base REV: give one revision, not a range`, `--base needs a revision`,
  `unknown or ambiguous revision: REV`, `ambiguous short ID: REV matches N objects`,
  `REV is not a commit` (a blob, a tree, a path in a tree, or a tag of one; a full ID that is
  not here is unknown), `no common ancestor of REV and HEAD`, and `HEAD has no commits yet`.
  A REV of 4 to 39 hexadecimal digits that `git rev-parse --disambiguate=REV` finds several
  objects for gets the ambiguous-ID error; that option does not depend on the language or
  version of Git's messages, and the count is of objects of any kind, so two blobs count too.
  Any other REV that cannot be resolved stays `unknown or ambiguous revision`, because Git
  words these cases only in text. "No common ancestor" is the exit code 1 of `git merge-base`,
  not its text, so a warning on Git's error stream cannot hide it; any other exit code is a
  Git failure and is reported as one, except that bykit then looks if HEAD has no commits or
  if the ID is no commit. The error about the common ancestor adds
  ` (shallow clone: the common history may be missing)` only if Git says that the repository
  is shallow (`git rev-parse --is-shallow-repository` prints `true`). Outside a Git repository
  the error is the usual one (exit 1).
- Git processes: 4 for the list. The ls-files runs at the same time as the other three, which
  run one after the other: REV, the merge base (`merge-base --all`) and the changes. `--file`
  needs the first two of these and its diffs. Without `--base` nothing is added. An error that
  needs to find out its cause (an unknown REV, a HEAD without commits, a short ID, a path in
  REV) runs up to 5 more.

`--file PATH` (short form `-f PATH`) prints that tracked file's unified working-tree diff, or index
diff with `--staged`, within the shared budget. This mode selects PATH exclusively;
positional path filters are ignored.
- PATH starts at the current directory. If Git knows nothing there (no tracked or untracked
  file, nothing staged) and it is not a directory, PATH starts at the repository root, so
  every path in the list works from any directory. When both exist, the current directory
  wins; if the one at the root has changes (unstaged, or staged when there is nothing
  unstaged), a first line says so: `note: PATH was read from
  the current directory; PATH at the repository root has changes (run there to see them)`.
  Next to an unstaged diff, staged changes at the root are not looked up without `--staged`.
  `./PATH`, paths with `..` and absolute paths never start at the root. The root is the
  current directory itself if it holds a repository: a `.git` folder with a `HEAD` that Git
  accepts (`ref: refs/…`, or an object ID), `objects` and `refs`, or a `.git` file `gitdir: PATH`
  whose folder has them (a linked worktree's `commondir` file names the folder that holds
  `objects` and `refs`), and `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR` and
  `GIT_OBJECT_DIRECTORY` are not set, and the `config` of that folder does not move the root:
  `core.worktree` names the current directory itself (a submodule's does), or is absent, and
  `core.bare` is not set. A linked worktree ignores both, as Git does; includes are not
  followed, and a `config` that cannot be read counts as moved. An empty or old `.git` that
  Git skips, one with a `HEAD` that is neither, does not count, so the paths from the root keep
  working below it. When in doubt, bykit runs the second diff, which only costs a process.
- PATH is a plain name, so `[`, `*` and `:` mean themselves. Only if no file has that name and
  it starts with `:` or contains `*`, `?` or `[` is it a Git pathspec from the current directory.
- A file of the list is its folder and its name together (`src/app/ main.rs` is
  `src/app/main.rs`).
- The paths of a rename line of the list, `old -> new`, are accepted as PATH, but only if no file or folder has
  that name (a file with that exact name comes first). Both names are read from the repository
  root, as the list prints them, whatever the current directory is, and the output is the
  diff of the two together, which shows the rename if Git finds one (the row does not have
  to be in the list): `git diff -M HEAD` for both
  (changes in the working tree included, as the counts of the row are), the index with
  `--staged`, the merge base with `--base`. A name that holds ` -> ` itself is not split,
  and neither name can be empty. A row without a diff is an unknown file.
- Without `--staged`, the diff is the working tree against the index. If it is empty and
  something is staged for PATH, the staged diff is shown, with no line before it. This holds for a
  file, a folder, and a deletion, and is the text that `--staged` prints. It is the change
  against HEAD, except for a file that was only removed from the index (`git rm --cached`) and
  is still on disk: that shows its staged deletion. A file or folder that has
  unstaged changes shows only those, as `git diff` does. If it has staged changes, too, a
  line before the diff says so: `note: PATH also has staged changes (--staged: only those,
  --base HEAD: all changes since HEAD)`, without the second option before the first commit.
  A conflict does not count as a staged change.
  A tracked file without changes, or any directory without changes, prints `no changes`. An
  untracked or ignored file prints `untracked file, no diff: PATH`. All exit 0. A file Git does
  not know exits 2 (`file not found in this Git repository: PATH`); if it is on disk, the
  error says to check upper and lower case, or to run bykit in its submodule.
- With `--base REV`, the diff is the merge base against the working tree (against the index
  with `--staged`), so it also holds a deletion that is only in the index, which is not looked
  up. A file that the diff does not show is "known" as before (tracked, untracked or ignored,
  or a directory), or when a commit between the merge base and HEAD touched it, so a file that
  was added and deleted again on this branch prints `no changes` (one or two more `git
  rev-list`, only for a path that is otherwise unknown). A file that exists only on REV's side
  is unknown: exit 2. The note and the lookup from the repository root work as without
  `--base`.
- With `--base REV`, a file that is new compared with the merge base but is a rename of
  another file shows as the rename: a first line `note: renamed from OLD since the base ID8
  (merge base of REV and HEAD)`, then the diff with `rename from` and `rename to`. The old name
  is looked up only for such a file (one `git diff --raw --find-renames` of the whole tree, one
  diff of both names, and below the root one `git rev-parse --show-prefix`, at the same time
  as the first). The whole tree is read, and that cannot be limited: a pathspec would hide the
  old name, because Git pairs files only inside it, so the cost is that of a `git diff --raw`
  against the merge base (not measured). The new file has to be PATH itself, compared by
  its whole path from the repository root (an absolute PATH has to be below the current
  directory); a folder that holds one new file, also one with the name of the folder (`x/x`),
  is never changed. The first line is not part of the patch: `git apply` and `patch`
  skip it, as they do the `note:` above. A copy is not looked for, a rename below Git's
  similarity limit (or one that Git skips because there are too many files) stays a new
  file, and a type change is never changed. Names come from `--raw -z`, so `diff.noprefix`,
  `diff.mnemonicPrefix` and quoted names do not matter; the diff that is shown keeps those
  settings.
  The old name alone shows its deletion.
- Files in the diff are always named from the root (`diff.relative` is ignored). At the root, a
  changed file takes two Git processes at the same time, for the diff and for what is staged
  (one with `--staged` or `--base`, and one more for the note); a file without an unstaged
  diff takes up to 3 (the diff, what is staged, what Git knows). Below it, a second diff, of the path from the root, runs
  concurrently (not for `./PATH`, `..` or absolute paths); one more process tells if anything
  is staged at either place, and the lookups of what is staged run only if it is: an unknown
  path takes 5 processes instead of 6 (and `--staged` or `--base` skip the staged lookup).
  Other lookups need an empty diff. An unknown path cannot take fewer: each answer waits for
  the one before it (the current directory comes first, then the root, then a row of the
  list), and a path that has a diff runs none of them (limit, documented).

No changes is success; outside Git or Git/deadline failure exits 1. Paths are decoded
lossily as UTF-8; Git's NUL-delimited records preserve spaces, tabs and rename fields.

bykit starts Git with `GIT_TERMINAL_PROMPT=0` and `GCM_INTERACTIVE=never`, whatever the
caller set, so Git does not ask for credentials in the terminal and Git Credential Manager
does not open a window. Filters and other programs Git starts get both variables. Not covered,
so that the user's own setup keeps working: askpass programs (`GIT_ASKPASS`,
`core.askPass`, `SSH_ASKPASS`), other credential helpers, and prompts by ssh itself for a
password, passphrase or host key. If the deadline stops a program that has turned off echo in
the terminal, echo can stay off (`stty sane` or `reset` restores it on Unix).

### `bykit json FILE [query]`

FILE can be a pattern for a query or `--keys` (`bykit json 'config/*.json' name`): each file
answers as `FILE: value`, or under `==> FILE <==` when it takes several lines. A file without
the path shows `FILE: error: …` and the exit code is 1; when all fail, these lines are the
error.

`bykit json FILE [FILES...] --check` validates the supported formats without printing
their contents. It reports invalid or unreadable files and exits 1 if any fail.

Reads JSON, JSONC (`.jsonc`, JSON5-compatible parser including comments and trailing
commas), YAML (`.yaml`/`.yml`) and TOML (`.toml`); other extensions use strict JSON.
Outputs selected value as pretty JSON, including quotes around strings. Absent query
selects the root. Paths use dotted object keys and bracket array indices: `a.b[0].c`,
`[0].name`; `[-1]` counts from the end. Keys holding dots, brackets or spaces go in quoted
brackets: `a["key.with.dots"]`, `a['it\'s']` (JSON escapes inside double quotes). A leading
`.` or `$` is accepted (`.scripts.build`, `.[0]`, `$.a`, `$[0]`), and `.` or `$` alone select
the root. Wildcards and recursive descent (`[]`, `[*]`, `..`) are refused with a hint to use
`--keys`. When the root is an object holding a key equal to the whole text (locale keys such
as `settings.title` or `Copy link.`), that literal root key is used instead; this applies to
the query, `--set path=value`, `--delete` and `--has`.
Queries, `--keys` and `--has` also accept double-quoted fields as in
`packages."node_modules/astro".version` or `."a.b"[0]`. An existing
key containing the actual quote characters takes precedence, even if a later
field is missing. Edits and `--expect` require explicit brackets for this
alternative spelling, such as `packages["node_modules/astro"].version`,
so a read alias cannot redirect a write.
A leading `.` always starts at the root (it was never valid before): `--has .hidden` now
finds the key `hidden`, as the query `.hidden` does, unless a literal root key `.hidden`
exists. A leading `$` is the root only while the root has no key `$`. With such a key,
`$`, `$.x` and `$[0]` mean that key as before, even when nothing is found under it. Where
`$` is the root, `--set '$=1'` is rejected like any change of the root; `--set '.$=1'` and
`--set '$.$=1'` add the key. Once a `--set` adds it, the later `--set`s of the call read a
leading `$` as that key, as separate calls would. How that `--set` itself and those before
it are read does not change: on `{}`, `--set '$.x=1' --set '$.$={}' --set '$.x=3'` gives
`{"x":1,"$":{"x":3}}`. All paths of a call are otherwise resolved in the file as it was
before the call.
Missing paths, malformed paths, invalid data and wrong container types exit 2. A not-found
error names the failing segment and what is there (`path not found: no key "biuld" in
scripts; keys: build, test (+4 more)`, `items has 3 elements, no [7]`, `name is a string, not
an object`; up to 8 keys in document order).

TOML that is nested more than 100 levels deep is invalid data (exit 2, `TOML is nested
more than 100 levels deep`), also when an edit would make it so. Arrays, inline tables and
keys that are open at the same time count, with each part of a dotted key. Each key of a
table header counts twice, as it can stand for an array of tables. Strings and comments do
not count. The parser's own limits (fewer than 80 nested brackets, or parts in one key)
come first where they are lower. TOML is read and edited on a thread with a 32 MiB stack.

- `--keys`: immediate object keys in document order (JSON/JSONC), or array indices,
  at the optional query. Scalars fail. YAML/TOML parser ordering is not guaranteed.
- `--missing-in OTHER`: sorted dotted/bracket paths present in FILE but absent in
  OTHER, recursively including containers, empty objects and array indices. Values
  are not compared. OTHER may use any supported format. Root itself is not listed.
- Repeatable `--set path=value` splits at the first `=` outside `[...]` and quoted
  fields (escapes respected), so `--set 'a["x=y"]=1'` sets key `x=y`. With unbalanced
  brackets (a literal root key such as `a[`) the first `=` splits. The value is parsed as
  strict JSON if possible and otherwise stored as a string. `--set '{"k": v, …}'` (an argument that parses as a
  JSON object) sets each entry as a literal root key, so keys may contain dots or
  spaces. All `--set`s apply in one validated write, reported as `updated FILE: N added, M replaced`. Parent containers must exist (they are never created; the error names
  the missing segment and suggests the `--set`s that create everything the path still walks
  through: `--set 'a.b={}'` for `a.b.c=1`, one step per missing key as in
  `--set 'a={}' --set 'a.b={}'`, `--set 'q=[{}]'` for `q[0].x=1`, `--set 'q=[null]'` for
  `q[0]=1`. When several `--set`s of a call miss parents, they cover all of them in the
  order of the call, each once: `--set 'a={}' --set 'b={}'` for `a.x=1`, `b.y=2` and `a.z=3`.
  Pasted as is in bash (also Git Bash), PowerShell 7 or Windows PowerShell 5.1,
  they make the original call succeed. They never contain `"`, which 5.1 removes inside
  an argument: keys that need quotes are written `"a['x.y']={}"`, and paths that start with
  `-`, with a key `$`, or hold a `/` outside `['…']` get a leading `.` (`'.-n={}'`). A hint
  is only given when a trial run of exactly these steps and then the complete original call
  works and reads every path as before. There is none, for example, when the call itself
  replaces such a parent, or sets several elements of the same missing array and the first
  one does not need all its slots. There is also none with an array of more than 16 elements or with characters a shell could change:
  `"`, curly quotes, `\`, control characters, `/` with `:`, or `'` with `$`, a backtick or
  `!`. So there is none for YAML when it needs an array that is not empty, or for TOML when
  it needs null); final object keys can be added or
  replaced. Array indices must already exist (no sparse growth or append; negative indices
  address existing elements).
- `--set-each JSON`: FILE is a directory; JSON (or `-` for stdin) is
  `{"de.json": {"Key": "text"}, "fr.json": {…}}`. Each entry sets literal root keys in
  that file (relative to FILE, no `..` or absolute paths; the file must exist;
  formats can be mixed) exactly as a JSON-object `--set` does, keeping its indentation, key
  order, newline style, BOM and encoding. YAML and TOML files follow the rules below. Every file is parsed and rendered before any is
  written and the writes roll back together on failure. A plan that names one file twice
  exits 2 with `--set-each names one file twice: "B.yaml" and "b.yaml"; nothing written`:
  the same name, another spelling, or a link, junction or hard link to it. Files are
  compared by device and file id, and also by real path, because some file systems have no
  ids. Two files that differ only in case are fine. Output: `updated N files: A added,
  R replaced`. It cannot combine with the other json modes.
- `--expect path=value` (repeatable): a value FILE must hold before `--set` or `--delete`
  writes, read like `--set` (`path=value`, or a JSON object of literal root keys). Values
  compare as JSON (`1` and `1.0` differ); the text after `=` also matches a string equal to
  it, so `--expect version=1.0` accepts `"1.0"`. All are checked in the file as read,
  before any change. One that differs or is missing: exit 1, nothing written, `N of M
  expected values differ; nothing written`, then one line per difference such as
  `de.json "Save": found "Speichern", expected "Sichern"` or `de.json "Gone": missing,
  expected "x"` (values cut after 120 characters). On success the summary adds `(M values
  as expected)`. Without `--set` or `--delete` it only checks: `checked FILE: M values as
  expected`. The stats reason is `changed`.
- `--expect-each JSON` (with `--set-each` only): `{"de.json": {"Key": "old text"}, …}` (or
  `-` for stdin, but not for both plans), literal root keys per file, compared as the
  JSON-object form of `--expect`. Files may be named that `--set-each` does not change;
  they are only checked. Every file is checked before any is written, with the same exit
  code, error and summary as `--expect`.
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
  document order. It cannot combine with the other json modes. When a file could not be
  read, a directory could not be listed or an ignore rule above, at or below a path is broken, the
  list is incomplete, because keys may be used there. The walk goes on, but the result is
  `partial`, the exit code is 1 and everything goes to stderr, so a script that deletes
  the listed keys gets none. The first line (after the size line of `--all`) is then
  `incomplete, keys may be used in what was skipped (NOTE)`, with the notes of `find`.
  Files that are skipped on purpose are not reported.
- `--delete path`: remove existing object key or array element (later indices shift).
  Repeatable: all paths are removed in order, or none. Root keys are recognized as they
  were before the call, and array indices shift after each removal. If a path with a space
  cannot be parsed, the error also says `no root key has exactly this name`.
  Root mutation/deletion is rejected. Mutations and `--missing-in` cannot combine
  with queries/`--keys`, or with each other.
- A link stays: the file that it leads to is changed. `init` does the same.

A number is printed as the file writes it, whatever its size or precision
(`9007199254740993123456`, `3.141592653589793238`, `1e400`), also by `--keys`-free queries of
a whole document and in change and `--expect` lines. A JSON or JSONC number written in a
`--set` or `--expect` value keeps its text too. `--expect` compares numbers by their exact
value: `1e5` matches `100000.0`, but `1` does not match `1.0`. YAML and TOML read numbers as
64-bit, and so are the values that `--set`, `--expect` and `--expect-each` give for them.

JSON writes change only the edited text: every other byte stays, including compact arrays,
string escapes and the spelling of numbers. A new member is set off like the last one; a new
object or array is written one entry per line with the file's indent, or compact in a file
without indentation.

JSON/JSONC mutations validate fully before writing, then use existing same-directory
atomic write and concurrent-change detection. Deletes preserve remaining order, new keys
append. Trailing-newline presence, LF/CRLF, BOM and supported encoding are preserved. Of a
key that is there twice, a read or `--set` takes the last, and `--delete` removes both.
A JSONC write renders the whole file again, with the indentation of the first indented line
(including tabs; unindented input stays compact), and produces strict JSON:
comments/trailing commas are not retained.

YAML and TOML writes change only the edited text; every other byte stays. The result is
read back and must equal the value the same edit gives in JSON, including number types
and TOML dates. Otherwise, or when an edit is unclear, exit 2 with
`cannot edit FILE safely: <reason>; nothing written` (stats reason `refused`). Setting a
value that is already there writes nothing, except for YAML text that needs quotes (below).
Files with a bare CR, or with both CRLF and
LF, are still refused. Deleting takes the lines from the key, `-` or `[header]` to the end of
the value (for a TOML table, the last value of each of its sections), with the comments
on and between them. Comments and blank lines above and below stay. A new key goes right
after the last value, before any comment below it. A TOML table without values gets it
below its header, and a TOML root without values above the first header's comments.

- YAML: replaces scalars (block or flow style) and empty `{}`/`[]` with scalars, `{}` or
  `[]`; adds keys to block mappings; deletes whole-line entries and items. Strings keep
  their quotes when they can, and are quoted when YAML 1.1 or 1.2 could read them as
  something else. Setting equal text that is written without quotes (`no`, `08:00`,
  `2024-01-31`) adds them when YAML 1.1 or 1.2 takes it for another type, also inside an
  equal array or object; `1.2.3` stays as it is. `.inf` and `.nan`, which read as null,
  become `null` when null is set. Where that cannot be changed safely, for example because
  of an anchor, an alias or `<<`, setting the equal value is refused too, and the reason says
  why: `k is text without quotes, which some YAML readers take for another type, and quotes
  cannot be added safely: k has an anchor` (or `k is .inf or .nan, which some YAML readers
  take for a number, and it cannot be changed to null safely: …`).
  - A key is added to an empty `{}` by turning it into a block below its key, with the
    comment after it left on its line. The indentation is that of the mappings next to it,
    else of the file's mappings, else of its sequences (the most common one), else 2. In
    an item without a comment, or as the whole document, the entry replaces the `{}`.
  - Next to a `<<`, only values written in that mapping itself, or under such a value, can
    be replaced: they win over merged ones. Reads show `<<` as a normal key and do not
    merge it, so a key that only comes from the merge is missing. Adding or deleting
    there, also below such a value, and paths through `<<` are refused.
  - The first key of an item, after its `- `, is deleted by moving the next key up into its
    place, along with its indentation. The next key must be on the next line in the same
    column. Refused when the first or last deleted line has a comment after it, or when a
    comment or blank line comes before the next key.
  - Refused: several documents; anchors, aliases or tags on the path or in what is
    deleted; `<<` in what is deleted; block scalars as targets; containers that are not
    empty, as target or new value; adding or deleting in flow collections, such as a `{}`
    inside one; adding to a `{}` on a line of its own or over several lines; duplicate
    keys; tab indentation; keys on the path that are not strings (`80:`); explicit `? key`
    entries when adding or deleting them; deletes that leave a collection empty; U+0085,
    U+2028, U+2029 and U+FEFF; files the event parser rejects.
- TOML: replaces any value that is not a table; adds and deletes keys in tables, dotted
  keys, inline tables and `[[tables]]`; deletes array elements and tables. Strings keep
  their quotes when they can. Objects are written as one-line inline tables. A date or
  time can only be replaced by another one. Reads print it as
  `{"$__toml_private_datetime": "…"}`, and setting that object writes a real date. A key
  added to a table that exists only through its subtables' headers goes into a new section
  at the end of the file, after a blank line so that comments above stay apart: `[parent.key]`
  for an object, otherwise `[parent]` with the key. Refused:
  null; integers beyond 64 bits; replacing tables, or arrays and inline tables that hold
  comments or dates; such a new section when the path goes through `[[tables]]` or
  dotted keys, or the table has dotted keys; deletes that would make the
  parent disappear; deleting from inline tables with dotted keys; unclear comments (right
  below a deleted section, or beside a deleted element that shares its line).

### `bykit check [name…] [--keep-going] [--changed] [--timeout SECONDS] [--grace SECONDS]`
### `bykit run [--timeout SECONDS] [--grace SECONDS] [--grep REGEX] [--tail N] -- command [args…]`
### `bykit run --detach [--name NAME] -- command [args…]`
### `bykit run --ps`, `bykit run --logs NAME [--tail N] [--grep REGEX]`, `bykit run --stop NAME_OR_PID`

`check` runs the named `checks` command array from merged `bykit.json`, default
`changed`. Arbitrary check names are accepted; unknown names or empty commands exit
2. After `unknown check: NAME`, a second line lists the configured names, sorted (`checks: a,
b`; the first 20, then `and N more`), or says that no checks are configured. Runs from invocation directory, with inherited environment and closed stdin.
`run` executes its argument vector directly (no implicit shell); shell syntax requires
an explicit shell command. In `node -e CODE` and `python -c CODE`, quotes that all arrive as
`\"` lose the backslash when the first one stands where the language cannot read it. Windows PATH resolution supports `.exe/.com/.cmd/.bat`.

`run --detach` starts a background job without a foreground timeout. It closes stdin,
redirects stdout and stderr to one file in bykit's log directory, and returns
`started: NAME · pid PID · log: PATH` after recording the job. Names are case-insensitive,
use 1–32 ASCII letters, digits, underscores or hyphens, and are generated if omitted.
Starting an existing live name exits 2.

`run --ps` lists running and exited jobs with their PID, time since launch and log path.
`run --logs NAME` reads the saved output. `--grep` keeps matching lines with original line
numbers, and `--tail` limits the result after filtering. Use `--budget` and `--page` to
page that result, or `--all` to see it in full. Exited jobs remain readable until their
name is reused. Their old log files are retained.

`run --stop NAME_OR_PID` looks up the name first, then the PID. It checks the saved
process creation identity before stopping the job and reports `stopped: NAME (pid PID)`.
Both `--detach` and `--stop` are blocked by `BYKIT_READ_ONLY`. Records live in bykit's
per-user state directory under `jobs`. Set `BYKIT_JOBS_DIR` to use a different directory.

`run --grep REGEX` prints only the output lines that match REGEX (Rust `regex` syntax, matched
against each line without terminal escapes), each as `N: line` with N its line number in the
log, then `grep: M of T lines match /REGEX/` (a log of one line: `grep: 1 of 1 line matches
/REGEX/`; or `grep: no line of T matches /REGEX/`).
`run --tail N` prints the last N lines, then `tail: last N of T lines`. When the command exits nonzero and those last lines omit the first strong failure, bykit prepends that first failure block (`first error, log lines A-B:` or `first error, log line A:`, up to half the budget) so `--tail` never hides why the command failed. Both together keep the
last N matching lines (`grep: last N of M lines matching /REGEX/ (T lines)`). The full output
is still saved, the `log:` and `exit:` lines follow as usual, and the exit code is the
command's. Lines longer than 1000 characters end in `…`. What does not fit the budget is left
out with `… K more lines (see log)`: the last lines with `--tail`, else the first ones. An
invalid or empty REGEX, `--tail 0`, or either option with `--all` exits 2 before the command
starts.

A `checks` entry is either a command array or `{"command": [...], "paths": ["src/**",
"tests/**"]}`. `paths` are glob patterns relative to the directory of the project bykit.json
(`/` separates directories; `src` and `src/` also match everything below `src`; a pattern
without `/` matches in any directory; patterns and file names are compared in composed
Unicode form, as for `find --glob`). Another key of such an entry is a config warning; a
missing or wrong `command` or `paths` exits 2. `check --changed` takes the named checks, or
all configured checks without names, and the changed files from git in that directory
(`git diff --cached`, `git diff`, both `--name-only --no-renames --relative`, and untracked
files that are not ignored). When at least one of those checks sets `paths`, only the checks
whose patterns match a changed file run; the others are reported as skipped. When none sets
`paths`, all of them run. Output starts with `changed: N files` and one `NAME: skipped (no
changed file matches its paths)` or `NAME: skipped (no paths set)` line per skipped check,
then the report of the checks that ran, as for several names (also for one). Nothing to run
prints `checks: none to run` and exits 0. Outside a git work tree it exits 1 (`check
--changed needs git: …`).
`bykit check --affected` (conflicts with `--changed`) expands git-changed files through
reverse dependencies and related tests before matching configured `paths` globs; check
`bykit check --help` and `docs/impact.md`.

Several names (`bykit check lint test`) run one after another, in the given order, each with
its own log. All names are looked up first, so nothing has started when a name is refused
(exit 2): `unknown check: NAME` with the list of names as above, `check given twice: NAME`
(stats reason `usage`), or `check NAME: empty command`. A bad `--timeout` or `--grace` is
reported once, as for one check. Without `--keep-going`, the first failed check ends the
call and the checks after it are listed as `not run`; with it, all of them run. The exit
code of the call is that of the first failed check in the given order, else 0. `--timeout`
and `--grace` apply to each check, so the call can take that long N times. `--keep-going`
with one name or none changes nothing: that call is exactly the single check above, also
with `--json`, `--all`, `--budget` and in the stats.

The output of a call with several names (stdout if every check passed, else stderr; no
`error:` prefix):

    checks: 1 passed, 2 failed, 1 not run
    lint: exit 0  log: PATH
    test: exit 1  log: PATH
    build: exit 124 (deadline exceeded)  log: PATH
    deploy: not run

    == test ==
    …the output of that check, as `run` prints it, without its `log:` and `exit:` lines…

    == build ==
    …

The first line counts only what is not zero. Each check has one line: its name, then what
`run` prints after `exit:` (`1`, `124 (deadline exceeded)`, `137 (signal 9)`), then its log. A
check that could not start has no log, and its message is its output. The hint that follows
`exit:` on a deadline stays in the output of that check. Passed checks print nothing else.
All of it shares the `--budget`, including any config warning. With `--json`, only the
combined report budgets for JSON escapes and the wrapper. The lines of all checks
come first and stay whole. What is left is divided between the failed checks with one common
limit of characters for each, so a short output leaves its room to the others and the first
failure cannot use all of it. An output over the limit keeps its first and its last lines
with a `…` line between them. If the limit would be under 40 characters, the outputs are left
out and the first line ends with ` (output left out, see the logs)`. If even the lines do not
fit, they hold only name and exit code, without the first line and the logs. `--all` prints
the whole log of each failed check, and the `~N chars` line as for `run`. With `--json` the
text above is the `output` field of the usual
`{"output": …, "page": 1, "pages": 1, "truncatedChars": N}`;
`truncatedChars` is 0 unless the lines themselves do not fit the budget.

The foreground deadline defaults to 300 seconds. Cargo build, test, check and
clippy and JavaScript package-manager builds (`npm run build`, `pnpm build`,
`yarn build`, `bun run build`) default to 900 seconds. An explicit `--timeout`
takes precedence and must be a positive integer in seconds. For servers that
keep running use `bykit run --detach --name dev -- pnpm exec expo start`.
At the deadline, Unix sends SIGKILL to the command's process group by default.
`--grace SECONDS` (1–60, Unix only) sends SIGTERM, then gives the group that long
before sending SIGKILL to the remaining group. It always waits that long, even if the
command ends sooner. Windows rejects `--grace` (exit 2). On Windows, bykit tries
to put the command in a Job Object, nested inside any inherited job when allowed.
At the deadline it terminates the job, including members whose parents already
exited. A forced stop of bykit closes the job handle and ends its members when
Windows accepted the kill-on-close limit. A process that explicitly breaks away
from this job, such as one started by `bykit run --detach`, survives its timeout
and forced-stop cleanup. The job is assigned just after spawn, leaving a window
in which a child can start outside it. If assignment or termination fails, bykit
tries to stop its own process tree and the direct child. A fallback or unconfirmed
job cleanup reports `processes may still be running`. On normal exit, bykit
disarms kill-on-close before closing the job so surviving members keep running.
Both platforms exit 124 for a deadline and print
`exit: 124 (deadline exceeded)` with a hint to raise `--timeout` or use
`bykit wait PORT` for a background server. A command that exits 124 on its own
prints plain `exit: 124`. Normal exit codes pass through. A nonempty single line
of complete plain output without a retained log omits the redundant `exit: 0`
footer on success. On Unix a signal
produces `exit: N (signal S)`, with N equal to 128 + S. Spawn failures exit 1.

Unix: a SIGINT (Ctrl-C), SIGTERM or SIGHUP to bykit while the command runs does not end
bykit at once. The command leads a process group of its own, so the signal does not reach
it. bykit sends the same signal to that group, so the command sees what it would see
without bykit, and waits for the command itself to exit: at most `--grace` seconds, 2
without `--grace`. A second signal to bykit ends the wait. Then SIGKILL goes to what is
left of the group, such as the background jobs of a shell, which ignore SIGINT. bykit
prints its usual output from the log so far, always with the `log:` line, then
`exit: N (interrupted by SIGINT)` (or `SIGTERM`, `SIGHUP`), and exits with N: 128 + the
signal number, so 130, 143 or 129. `; processes may still be running` follows the signal
name if the group could not be stopped. `check` with several names starts no further
check, also with `--keep-going`: the others are `not run`. A signal during the `--grace`
wait of a deadline ends that wait and is reported in the same way. A signal that was
ignored when bykit started (`nohup`) stays ignored. A process that left the group (a
session of its own) is not stopped. SIGKILL cannot be caught: bykit ends without output,
and the command and its group keep running. Git and the other helpers that bykit waits
for get the signal too and are killed if they do not exit in 2 s; bykit then prints
nothing and ends by the signal. `run --detach` jobs are not touched.

Full stdout/stderr share a persistent `run-*.log` in `%LOCALAPPDATA%/bykit/logs`
on Windows (OS temp/bykit/logs if unset), or in `$XDG_STATE_HOME/bykit/logs` for
an absolute XDG state path on Unix. Otherwise, Unix uses a private
`~/.local/state/bykit/logs` directory, or `bykit-UID/logs` under OS temp if that one
cannot be used. It skips a HOME, `.local` or `.local/state` that belongs to another
user or that everyone can write to. It does not check the directories above HOME, or
the temp directory itself. Bykit removes group and other write access from the `bykit` or
`bykit-UID` directory, and all group and other access from `logs`. It uses neither
through a link, nor if they belong to another user or cannot be written to. If no
directory can be used, it fails before it starts the command. Bykit creates the log
before it starts the command. If bykit itself is forcibly stopped (Unix: SIGKILL), its
final log footer may never print. Look in the log directory for the persisted file.
Any child still running can keep writing to it. Streams may interleave, as with a
shared shell redirect. UTF-16 with a byte-order mark is decoded for display
including `--all`. The log retains its original bytes. Git's internal captures
use separate temporary stdout/stderr files so warnings never become status records.

Logs are kept by default. To prune eligible logs older than N days at the start
of a run or check, set `BYKIT_RUN_LOG_MAX_AGE_DAYS=N` to a positive integer.
Pruning checks the modification time and only considers regular files named
`bk-<six alphanumerics>.log`, the previous `run-kept-<six alphanumerics>.log`,
or `http-kept-<six alphanumerics>` with `.log` or
`.json` (bodies kept by `bykit http`), directly in the log directory. Files with open
inherited redirects, links, legacy log names and files that cannot be checked
safely are skipped. On Unix, pruning also checks the resolved ancestor chain,
including for XDG state paths. The log directory and its parent must be owned
by the effective user and have no group or other write bits. Higher ancestors
must be owned by root or the effective user. Shared writable ancestors must
have the sticky bit. These checks affect pruning only. Log creation still uses
paths and trusts the configured state location and its ancestors against
concurrent replacement. Windows requires an absolute LOCALAPPDATA path to prune.
On Unix, an independent open of a log by pathname does not inherit the redirect's
advisory lock. Pruning can unlink that pathname while the independently opened
descriptor remains valid. Leave pruning off if another process needs to reopen
old logs by name. Deletion is best effort.

When the command exits, bykit exits too, even if the command left a process running. That
process keeps writing to the log, but not to bykit's own output, so the caller's pipe closes
at once. On Windows, bykit turns off inheritance of its three standard handles before it
starts a program, and never turns it on again. Other handles that bykit's parent passed on
are still inherited. PowerShell, or a `cmd` pipeline, can pass on its own output this way: the
shell gets its prompt back at once, but a program that reads that shell's output through
a pipe waits until the process left running exits. On Windows the command uses bykit's
console, as it would use a shell's, so Ctrl-C in that console reaches the command as well as
bykit. Only when bykit has no console does the command get a hidden one of its own (no
window); starting one costs about 15 ms.

Runner summaries. Before the generic selection below, the log (not argv, so `uv run pytest`,
`python -m pytest` and `cargo test -p x` all qualify; logs over 64 MiB are skipped) is
tested for a pytest, `cargo test`, `tsc`, ESLint, Vitest, jest or `go test` shape, also inside
npm, pnpm or yarn v1 scripts, then for `npm install`/`npm ci` and `docker build` (all but
the first two are described after this paragraph). pytest: a final `N failed, M passed … in Xs`
line (with or without the `=` banner) plus the `short test summary info` section. cargo: one
or more `test result:` lines. The summary prints one line per failure, then the totals, then
the usual `log:`/`exit:` footer (exit code, `--all` and budget handling are unchanged; the
`log:` line can be left out, see below):
`FAILED id - reason` (pytest keeps `FAILED`/`ERROR`; a reason pytest clipped with `...` is
restored from the `E` line of the ONE failure section whose title is exactly that test
(`name`, `Class.name`, or `ERROR at setup of`/`teardown of` + that for errors); with no
match or several sections of the same title (the same test name in two modules) the reason
stays as pytest printed it, never borrowed from another section; when `assert expr, "msg"`
produces `AssertionError: msg` without `assert `, the `E assert ...` line and up to two
`where` lines from that same unique section are appended with ` | `) and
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

A failing pytest or cargo run also takes the generic path when the summary would leave out a
line that path shows (a line its hit rules pick, or any of the last eight lines) and that is
not the tool's own. A `$ command` line outside the parts below does so too.
- pytest: before the banner and after the totals, no shown line is accepted. Without a banner
  (`-q`), this covers everything before the totals that is not listed here. Accepted: the
  bodies of the `FAILURES`/`ERRORS` sections (not `PASSES` or a plugin's own section,
  and each section only once), progress, result, xdist, `--durations` and coverage rows,
  section titles, and reasons of several lines (`CI`, `-vv`) that repeat the failure report.
  Skip and xfail reasons must not be hits. pytest's `warnings summary` (and its `(final)` one
  after teardown) is accepted when the totals count the warnings, its title appears only
  once, it ends with a blank line and the `-- Docs:` line, it holds only tests or files
  (`a.py::test`, `a.py:3`, `a.py: 12 warnings`, `<frozen …>:3`) and messages indented by two
  spaces, none of its lines is a hit, and, without a banner, no progress row follows it. Any
  other shown warnings summary, shown `-s` or `-rP` output and pytest-cov's failure take the
  generic path. `stopping after N failures` lines
  (`-x`, `--maxfail`) are printed before the totals.
- cargo: accepted are the output blocks and name lists of failing tests and the lines of cargo
  and libtest, including `name --- FAILED` (`-q`) and edition 2024's doctest times. So
  `--nocapture` output, the output of passing tests (`--show-output`) and compiler warnings take
  the generic path when it would show them.

`tsc`, ESLint, Vitest, jest and `go test` follow the same rules (shape of the log, never argv;
summary only when the extracted counts equal the tool's own; otherwise the generic path below
runs unchanged; the same budget cut, with `… N more errors|problems|failed tests in the log`;
terminal escapes are ignored when matching). A log is tried as pytest, then cargo, then tsc,
ESLint, Vitest, jest, `go test`, `npm install`, `docker build`. Inside a script only the first
seven are tried. An unwrapped log with script lines in it is never tried as one of those
seven.
- `tsc` (plain output, the format used when piped, no `--pretty`): every non-blank line must be
  `file(line,col): error TSnnnn: message` or a message-chain continuation (text indented by at
  least two spaces, no tab, under a diagnostic; at most 8 per diagnostic; not a stack-trace
  `at …` frame, not a line that reads as another tool's error such as `Error: …`, `error …:`,
  `panic`, `Traceback`, and not a `path:line:col` location), the exit code must
  be nonzero, and there must be at least one diagnostic. tsc prints no total in this format,
  so the diagnostics themselves are the count; a `Found N errors` line, if present, must
  equal it. Output groups diagnostics under their file (a new group starts whenever the file
  changes): `file` then `  line:col TSnnnn message`; a file with a single diagnostic is one
  line, `file:line:col TSnnnn message`; continuation lines joined with ` | `,
  each row clipped at 240 chars (a lone long message gets a visible `…`; a diagnostic with
  continuations that would not fit falls back instead of being cut), then
  `tsc: N errors in M files` (M = distinct files). That line is left out when N is at most 8
  and N = M (every row a file of its own): such rows are counted at a glance, and the line
  would make the summary of a short log longer than the log.
  Fallbacks: a continuation that breaks the rules above, any other line (a diagnostic without a file such as `error TS5058:`, a trailer from
  another command, `--pretty` output, `Found` that disagrees), exit code 0, or no diagnostic.
  A clean `tsc` run prints nothing, so there is nothing to summarize.
- ESLint, default `stylish` formatter: a non-indented file line, indented `line:col  severity
  message  rule` rows, then `✖ N problems (E errors, W warnings)` and optionally the
  `N errors and M warnings potentially fixable with the `--fix` option.` line. Output keeps
  the file line (relative to the working directory when the path lies inside it), then one
  row per problem, `  line:col severity message (rule)`; a file with one problem is one line,
  `file:line:col severity message (rule)`; then the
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
- jest, default reporter (29/30, piped): `PASS|FAIL file` suite headers (optional `(N s)`),
  `  ● suite › test` failure blocks whose body is indented by four spaces, then one
  `Test Suites: …` and one `Tests: …` line, after which only blanks, `Snapshots:`, `Time:` and
  `Ran all test suites…` may follow. Output: `FAIL file > suite › test (line:col): message` (the
  location is the first `at …file:line:col` frame of the block naming the suite's file; the
  message is the block's first paragraph, at most three lines, plus for a matcher failure
  (`expect(…)`) the `Expected…`/`Received…` lines of the next paragraph, joined with ` | `; diffs
  and code frames are left in the log), then the `Test Suites:` and `Tests:` lines with their
  padding collapsed, and the `Snapshots:` line unless it is `N total` or `N passed, N total`.
  Used only when the blocks equal the `Tests` failed count, the FAIL headers
  equal the `Test Suites` failed count with at least one block each, and the exit code is
  nonzero. Every line is validated: before the totals only suite headers, blocks, blanks, verbose
  rows (`✓`/`✕`/`○`/`✎` tests, on Windows also `√`/`×`, and the describe names above them), a
  `Summary of all failing
  tests` section (more than 20 suites; it must repeat exactly the same failures, which are listed
  once) and a `Snapshot Summary` with jest's own ` › N snapshots …` lines and a `Snapshots:`
  line to report. Any indented line can be a describe name. One that is a hit (or a warning in
  the last eight lines) is accepted only when the title of a failure in the same suite has it
  at the same depth. So such a name above only passing tests takes the generic path; `error
  handling` and similar names are no hits. Fallbacks: more `✕` rows than
  failed tests, several `Snapshots:` lines, `● Test suite failed to run`,
  console output (`console.log` blocks), any other line or indentation, anything after the
  totals (`Jest did not exit…`, a coverage table), `Tests: 0 total`, several totals lines, or a
  mismatch. A clean run (exit 0, nothing failed, no
  block) is only those totals lines and the footer.
- `go test` (plain or `-v`): `--- FAIL: Name (Ns)` results (nested for subtests), test output
  indented under them (with `-v`, under the preceding `=== RUN`/`CONT`/`NAME`), `panic:` traces,
  `# pkg` build-error blocks and the `ok pkg time|(cached)`, `FAIL pkg time`,
  `FAIL pkg [build failed|setup failed]` and `? pkg [no test files]` lines. go prints no test
  count, so the check is per package: every `FAIL pkg time` package needs a failing test or panic
  printed before it, no failing test or panic may precede an `ok` line or follow the last package
  line, `[build failed]` needs a `# pkg` block above it (dependent packages share it), and the
  exit code is nonzero exactly when a package failed. Output in log order: `FAIL pkg`, then one
  row per failing test, `  Name: output | output` (up to five whole output lines that fit in the
  row with the panic, then `… N more lines in the log`; a single line may be cut with `…`; a
  parent whose only failure is a failing subtest is implied by the `Parent/child` row and left
  out); a panic is its
  `panic:` line, up to three tab-indented detail lines (a timeout's `running tests:`, not the
  `[recovered]` repeat) and the first frame outside the runtime and standard library,
  `pkg.Func at file:line` (relative to the working directory when inside it), attached to the
  test whose `--- FAIL` precedes it, else its own `  panic: …` row; build blocks print their
  header and error lines as go printed them, then `FAIL pkg [build failed]`. Totals:
  `go test: N failures[, B build failed] in F of P packages` (N counts the rows above, so also a
  panic outside any test; P counts `ok` and `FAIL` packages, not `[no test files]`). Dropped:
  `=== RUN`/`PAUSE`/`CONT`/`NAME`, `--- PASS`/`--- SKIP` and their output, lone `PASS`/`FAIL`,
  `exit status N`, `go: downloading`, `coverage:`. Fallbacks: no tests to run (the `testing:`
  warning or the `[no tests to run]` note, in any package); output of a test that did not fail,
  in any run, that is a hit (without its `file.go:N: `) or a warning in the last eight lines; a
  left-out output line of a failing test that is a hit, one of the last eight lines or may be
  trouble (as for docker below); any other line (a program's own unindented print,
  a data race report, `go: …` errors, benchmarks), indented output with no test above it, a FAIL
  package nothing explains (`os.Exit` in `TestMain`), a log ending inside a package or trace, an
  exit code that disagrees. A clean run (exit 0) is `go test: ok in P packages` and the footer only.
- Script wrappers: up to three nested script headers at the start: npm's blank line,
  `> pkg@1.0.0 test` (npm 6 and pnpm up to 10 add the folder), `> command` and blank line;
  yarn v1's `yarn run v1…` and `$ command`; or a bare `$ command` (pnpm 12, nested yarn).
  Each outer command must only run the next script, with no options before `--`. From the
  end, outermost first, every level must have exactly its manager's trailer: none for npm 7+,
  npm 6's error block or `Test failed.` line, pnpm's `ELIFECYCLE` line, yarn's error and info
  lines, or yarn's `Done in …` on success. Reported codes must equal the exit code. The tool
  between them is summarized with the unchanged exit code, after one line per script:
  `> pkg@1.0.0 test: jest` (an unchanged package is not repeated) or `$ jest`, clipped at 240
  chars. Fallbacks: a script named `pre…`/`post…`, several scripts, a wrapper line in the
  middle, workspace output, package manager warnings, a multi-line command, no tool output,
  an exit code below 0 or from 124 up, pytest or cargo logs with other output or warnings, or
  script lines over a third of the summary's budget. npm's log of one successful workspace
  looks like a normal run, so that one can be summarized.
- `npm install`/`npm ci` (npm 7+): every line must be npm's own. Success (exit 0, one totals
  line): up to 10 distinct warning lines (deprecations last, each clipped at 240 chars), then
  `… N more npm warnings in the log`, the totals and the vulnerability line. Funding notes,
  audit advice and npm's update notice are dropped. Failure (nonzero, one `code` line first,
  npm's log path last): the `npm error` lines, cut with `… N more npm error lines in the
  log`, then any warnings and always the log path. Fallbacks: script or git `command` errors,
  other notices, a warning that is only counted but reads like a failure or is in the last eight
  lines, the start of a private key block, a URL path that may hold a token (below), any
  unknown line, a mismatch.
- `docker build --progress=plain` (BuildKit): `#N` lines are grouped by step. Every line must
  be known, and every step must finish. Success: `docker build: N steps, M cached`, the
  `naming to …` lines, the short image digest and all build check warnings. Failure: the one
  failing Dockerfile step with ALL its output, the Dockerfile location, the `ERROR:` line, the
  step count (plus cancelled steps) and all build check warnings. BuildKit's own report must
  match that step. Fallbacks: output of any other step that may be a warning or failure
  (broader than the rules below) or that has text in the last eight lines (a short export after
  a step with output), a private key block that does not end, several failing steps, cancelled steps unless the failing
  command exited with 1–123, clipped output, a summary over budget (also measured as JSON),
  no image digest, the legacy builder, compose, bake, any unknown line, a mismatch.

A summary is used only when shorter in tokens than the generic output, if its size is
known: when no line before the last eight can match its rules, it is exactly those lines.
Tokens are estimated from the text alone, the same way on every machine: the pieces that the
`o200k_base` tokenizer cuts text into before it merges them (a word with the space or sign
before it, up to three digits, a run of signs, line breaks; about 16 of one ASCII sign and each
other sign apart). Characters would mislead: pytest's 80-char `=== test session starts ===`
banner is 7 tokens, a tsc row of the same length about 27.
When those lines are the whole log, that output has no `log:` line (see below), so the
summary counts its own `log:` line unless it is whole too, as the tokens of a typical one
(`log: C:/Users/name/AppData/Local/bykit/logs/bk-wv0WEl.log`, 17), so the choice does
not depend on where the log is. A test or lint tool's summary outside a script gives way
only to a generic output that is the whole log, so none of the tool's lines go missing. So a
short pytest log can print as pytest printed it, a short tsc log prints as rows without
`error` and brackets, and the warnings of a successful `npm install` can be missing from the
output when listing them would be longer; they stay in the log.

Summaries can show lines that the generic path would not, so they mask credentials as `***`:
- Known formats in script lines, npm lines, docker step, error and check lines, and the failure
  and problem rows of the test tools: GitHub, GitLab, Slack and npm tokens, `sk-`/`sk_` keys
  (with a digit), AWS key ids, JWTs and private key blocks. Their prefix stays, as in `ghp_***`.
- Script lines, npm lines and the failing docker step's title, output and error line also mask
  URL logins, `Authorization` values of any scheme, and values of names that contain key,
  token, secret, password, passwd, passphrase, credential or auth. That covers `name=value`,
  `--name value`, `-H 'Name: value'` and quoted values after `name:`, but not ordinary words
  like `author`, `monkey` or `keyboard`. `invalid token at line 3` and `_auth: must be …` stay.
- npm lines also mask URL queries and keep URL paths. A path part that looks random (or an
  all-capitals word of eight or more letters) outside npm's, yarn's and GitHub's public hosts
  takes the generic path; deprecation texts are not checked.

Masking goes by names and formats: `-u user:pass`, `-p x`, `DB_PASS=x` and unquoted
`password: x` stay. Test tool rows keep other values, since assertion messages need them. The
generic path and the log are not masked, but a small successful output that may hold a
credential by these rules shows only its last lines instead of printing whole.

Not summarized, so they take the generic path: ruff, mypy, `tsc --pretty`, Vitest reporters
other than the default, ESLint formatters other than `stylish`, docker builds and npm
installs run inside scripts, the legacy docker builder, compose and bake.

For a direct `gh run view ID --log-failed` or `gh run view ID --log`, bykit also looks for
lines with a job, a tab, a step, a tab, then a timestamp and the step's output.
The detector accepts `=true` on either log flag, a repository option such as
`gh run -R OWNER/REPO view ID --log`, and `gh.exe` or `gh.cmd` on Windows.
A matching log uses the general diagnostic selection on the step output and groups it
under compact job and step headings. Shortened names include a fingerprint of
the full name. A leading BOM and terminal escapes stay out of the diagnostics.
`##[error]` is a strong hit. A group title that states a failure is a strong hit.
Command titles starting with `Run ` and other group markers can appear as context.
A line without a timestamp
stays with the job and step of the line before it if it names the same ones, like the later
lines of a message. Any other line uses the general rules and has no job or step; after a
job's section, such lines get the heading `(no job or step):`. Context and folded hits stay within
each job and step section. No test totals are inferred. The exit status is gh's, so
the selection may show failures with `exit: 0`. The raw last lines, full log and
`--all` output follow the usual rules.

Terminal output selects diagnostic lines in two tiers, each with two preceding lines.
Lines that state a failure (strong, six following lines): `above baseline`,
`(baseline N`, `"exitCode": 1`-style and `"success": false` JSON fields, `error TS…`,
`error[E…]`, `error:`/`fatal:`/`panic:` at line start, `panicked at`, `FAIL`/`FAILED`,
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
`… ok`) is never a hit, nor context: it ends the following lines of the hit above it.
Hits that differ only in digits print once with `(×N similar)`;
the first five distinct folded hits of each group still print as bare lines (no context)
so a handful of failing test names stay visible, and when more are folded the count reads
`(×N similar, M more in log)`. After exit code 0, log lines with the same message before
their fields (`[warn] db: slow query ms=812 table=users`) also fold: the first two print,
the rest are counted. When every folded hit prints as such a line, the count is
left out. Identical repeats are only counted. A folded hit is still
the preceding context of the next distinct hit, so a new error message keeps its `FAIL …`
header.
A strong hit whose context does not fit still shows its own line. Chosen lines print in
log order with `…` between gaps, so a failure in the middle of a long log is not
crowded out. Unrelated output stays in
the full log.

Lines are matched and shown without terminal escapes (colours, cursor moves, titles, link
targets); the log keeps every byte. A carriage return inside a line (not the one of a CRLF)
ends a state that the program then redraws. Each state is checked and counted like a line
of its own, but the same state again in one line is no new hit. A line without a hit, shown
as context, shows its last non-blank state. A shown line has at most 300 characters: its
start, or, when the first strong hit (else the first weak one) ends after character 300, a
window around that hit, with `…` for the text left out on either side. Each later strong hit
of the line or state that the windows before it do not show gets its own window, up to ten
windows per state. Later hits have no context of their own. They are chosen after the first
hits of all lines and states, and no new block is added for them after the first 200 of the
400 diagnostic blocks. Later weak hits are not shown. In a line or state of more than 300
characters, a zero count or a phrase like "error handling" clears only its own words.

The whole line is checked, whatever its length. Lines are read in parts of 32 KiB with
bounded memory. Parts overlap, so a hit or color code where a part ends is still found.
For states too long to be checked as a whole:
- A passing marker at the start still applies. A state starting with `test ` also
  counts as passing when it ends in `... ok`, including across parts.
- Matches longer than 2 KiB can be missed.
- An escape sequence of more than 4 KiB that a part ends in counts as text.
- They are not compared to find a repeated state. For other states, up to 10,000 different
  ones with hits per line are remembered for this.

A line over 32 KiB without a hit shows, as context, the last state in its first part.
The selection warns that long lines (over 300 characters, or 32 KiB with all states) may
contain additional hits, and when the diagnostic block limit omits hits. The warning does
not mean that text was not checked.

A command that exits 0 with no diagnostics prints whole when its output, without trailing
blank lines, has at most 40 lines and 2,000 characters and fits the budget.

A command that only prints, searches or lists files is treated differently when it exits 0:
`rg`, `grep`, `git grep`, `git ls-files`, `ls`, `find`, `fd`, `dir`, `cat`, `bat`, `type`, `head`, `tail`,
`nl`, `jq`, `wc`, `sed -n` that only prints, `git show REV:PATH` and `git cat-file -p` (also as
`.exe` or by path), and a `powershell`/`pwsh -Command` or `bash`/`sh`/`zsh -c` script in which
every command is a known one of this kind and at least one reads, searches or lists. A script
with anything unknown, a redirect into a file or an unclosed quote is not. Its output prints
whole up to 16,000 characters, or up to the budget that was asked for (`--budget` or config).
A longer one prints its first whole lines and `lines 1-A of N · rest: bykit read LOG --lines
B:N`. It shows like any other output when its first line alone is too long, when it may hold a
credential, or when it is too long and its log is not UTF-8 text. `--json` output keeps the
usual rules, except that a search or listing program run directly prints whole when it fits.

When any other success leaves lines out, `last N of T lines:` comes before the
last lines. `output shortened:` comes there instead when a count would mislead (progress
redraws, NUL separators, only blank lines at the end) or a line is only clipped.

Otherwise, the last eight lines of output (each clipped to
200 chars, trailing blank lines dropped) are always shown as they are, with escapes and
carriage returns. A hit in them that their visible part lacks is added to the diagnostics
above, without context, and folds like any other hit; hits they show are not counted. When
there are diagnostics, passing test lines are left out of the last lines, and so are blank
lines at their top or after another blank line; the very last line always stays. The
last lines come after `… last lines:` when diagnostics precede them, so a runner's final summary survives a full budget; diagnostics
use the budget left after them. The selection counts the gaps between lines and the
deadline hint. With `--json` it also counts escapes and the JSON wrapper, so the first errors and headings
are not cut off later. A summary of a known tool that is too long with its escapes is made
again with a lower limit; if it then does not fit its own rules, the general selection is
used. The budget also counts any config warning above the output. Output ends with
`log: PATH` and `exit: N`
(plus the deadline hint when a deadline is exceeded). The `log:` line is left out when the
output shows all that the log holds: a success printed whole as above; a log of at most
eight lines, none over 200 chars; a
short failing log whose whole text (no line over 200 chars, no carriage-return redraws) fits
the budget and is no longer than the diagnostic selection plus a typical `log:` line (printed
unchanged without `… last lines:` so short errors stay intact); or
a tsc or ESLint summary that lists every problem, none cut or masked, outside a script. It
stays after a deadline (processes may still write to the log), with `--all`, `--grep`,
`--tail` and `--json`, when the output does not fit the budget, and in the report of several
checks. Failure summaries use stderr
and success uses stdout. The budget counts the encoded output, including JSON escapes
and the final newline. When clipping is needed, bykit keeps the footer and takes the
last rows first, preserving the totals and last lines that fit. The deadline hint can
be dropped to fit the log path and exit status. If those two lines cannot fit, bykit
keeps just the exit line when possible. Smaller budgets get an ellipsis or empty
plain output, or valid JSON `{}` or `0`. JSON uses a minimum effective budget of
one character and omits the newline when the budget is one. Clipped output adds
`… more (see full log)` or `…` when room permits. Log contents never enter stats.
`run`/`check` never page and reject `--page` (exit 2). With `--all` the whole captured
output replaces the selection above (header line `~N chars` first, still ending with
`log:` and `exit:`).

## Wave 3 commands

### `bykit sql DATABASE [query] [--discover | --profile | [--schema] [--inspect]]`
The scalar `floor(x)` is available even when bundled SQLite lacks optional math
functions. Schema mode takes an optional object name. SQL statements belong
in normal query mode and are never executed as a fallback in schema mode.

Read-only SQLite (bundled, no `sqlite3` install needed). The main database opens
read-only. SQLite can still create an empty `-wal` file and create, rebuild or
update the `-shm` WAL index when the filesystem permits it. SQLite also applies
its normal close-time WAL cleanup if it can take an exclusive lock and the
checkpoint succeeds. This can remove the sidecars. bykit never opens a database with
`immutable` or `nolock` to avoid them: that is unsafe if the database can change, and it
would miss what only the `-wal` file holds. So the sidecars are a limit. A WAL query in a
folder that SQLite cannot write to (a read-only filesystem, or no permission) can fail when
SQLite cannot use or initialize them. The error then ends with `; this database is in WAL
mode, so SQLite must open or create its -wal and -shm files next to it: use a writable
folder (copy the database, with its -wal file if there is one)` and exits 1; only a file
whose header says WAL gets that. bykit uses normal SQLite locking for live databases.

A statement SQLite reports as able to write is refused before it runs (exit 2).
`PRAGMA` reads what the database holds, such as `journal_mode`, `user_version`, `page_size`,
`auto_vacuum` or `table_info(T)`. A setting that each connection has for itself, such as
`foreign_keys` or `synchronous`, is refused with that reason: the value of bykit's own
connection says nothing about the program that uses the database.
Each call takes one statement. Whitespace, comments and empty semicolons can
follow its final `;`. An unfinished block comment after it or another statement
gives exit 2. Each query defaults to a 30 s deadline (exit 1 on timeout).
For an explicit query use `bykit sql DB QUERY --timeout N` or `timeout` on bykit_sql and batch SQL items. Seconds are unsigned integers. Zero disables the execution deadline. An explicit CLI timeout bypasses the daemon.
A missing table lists the database's tables (`; tables: a, b`, up to 12, `(+N more)`); a
missing column lists the columns of the tables named after FROM/JOIN, or `; see --schema`
when none resolve. The write refusal reads `read-only: the statement could change the
database (bykit sql never writes)`.
- Waiting for a database lock is capped at five seconds or the shorter query deadline from statement start.
  If SQLite still reports a lock, the error suggests retrying after the other transaction finishes.
- no query: `N tables and views` (a single one by its kind: `1 table` or `1 view`), then
  `name  R rows` (`1 row`) per table/view; a table
  too slow to count shows `rows not counted (too slow)` instead of failing the listing, and
  one that cannot be read, such as a view of a table that is gone, `rows not counted (REASON)`.
  Only when none could be counted is it an error.
- `--schema [table]`: CREATE statements, one per line in name and type order. A
  named table includes its explicit indexes and triggers. A named view still
  shows its CREATE statement and any triggers it owns.
- A lone `1` before a statement (`bykit sql DB 1 'SELECT …'`) is ignored: the guidance
  up to 0.4.35 said `or 1 SQL`, and agents typed the number.
- `--discover [table]` is a CLI option for SQLite. It shows names and declared
  types for up to 64 columns in each of up to 12 ordinary tables. It also shows
  **actual values** from columns named `status`, `state`, `type`, `kind` or
  `category` (case insensitive), excluding generated columns. These labels can
  be sensitive. Use `--schema` for definitions only. Labels come from the first
  512 rows in scan order. A prefix sample is marked and cannot establish absence.
  More than eight distinct labels including NULL, non-text values or labels
  outside the short text format suppress the column's values. Text must begin
  with a letter and contain only letters, underscores or hyphens, up to 24 bytes.
  Other inspection modes and `--timeout` cannot be combined with `--discover`.
- `--profile [table]` gives column names and observed SQLite storage classes.
  With MCP use `profile:true` and an optional table name in `query`. It uses
  the same ordinary-table and column limits as inspection. This mode excludes
  `schema` and `inspect`. It reads up to 512 complete rows in scan order and
  checks for a further row. A cumulative 1 MiB budget covers UTF-8 text and
  blobs in reported rows. SQLite can still load the next row. CSV and JSONL
  use the existing full import before sampling. The heading distinguishes
  all rows from a prefix sample. Uniform columns show a single type, mixed
  columns show counts, and zero observed rows give `unknown`. Text matching
  YYYY-MM-DD exactly or starting with YYYY-MM-DD followed by T or a space
  and HH:MM is labeled by shape. No calendar validity is inferred. The
  output omits cell values, DDL and defaults. No distinct indexes are built.
- `--inspect [table]` reports row count and per-column counts of NULL, integer,
  real, text, blob and distinct non-null values. Only nonzero storage class
  counts appear (e.g. `null=1 integer=3`). Omitted classes have zero rows.
  An empty table shows `none` and a distinct count of zero for each column.
  It scans one table without
  returning cell values or default expressions. With multiple tables, name
  the one to inspect. CSV and JSONL use `data`. The optional argument is a
  table name, never a SQL statement. Add `--schema` to prepend that table's
  definitions, including any literal defaults, in the same read snapshot.
  Only ordinary tables with up to 64 columns and UTF-8 identifiers up to
  1,024 bytes are supported. The aggregate uses one read snapshot and the
  default 30-second SQLite query deadline. A failed scan returns no
  partial counts. Use `--schema` alone when only definitions are needed.
- query: a header of column names, then rows, with one tab between columns (cells
  clipped to 200 chars, newlines and tabs flattened to spaces,
  `NULL`, `<blob N bytes>`), then `R rows`. Pages like every command. Before paging,
  a result is limited to 16 MiB of buffered row data and 250,000 buffered lines.
  SQLite values and encoded rows have a 64 MiB limit. Exceeding a limit exits 1
  with an error and no partial result. These limits also apply to `--all` and
  `--json`. SQLite's own working memory is limited to 1 GiB for the process (a hard heap
  limit); a query that needs more fails with `SQLite ran out of memory (limit 1024 MiB);
  narrow it with WHERE or LIMIT` (exit 1).
  A stored BLOB or text over 64 MiB cannot be shown: SQLite loads a column whole when a query
  selects it, and bykit does not raise the limit to load it. The other columns of the row
  work, and so does `length(column)` of a BLOB, which does not load it. The error reads
  `SQLite value or row exceeds the 64 MiB size limit; select length(column) for the size of
  a large BLOB, or narrow the query` (exit 1).

### `bykit shot IMAGE.png [--compare OTHER.png [--ignore X,Y,W,H]… [--out diff.png] [--tolerance 8] | --crop x,y,w,h --out OUT.png]`
PNG only (screenshots). Plain: `W×H px`, the four main colors with shares (antialiasing
merged), transparent share, and, for images of at least 200×200 px, a note when 98 % or
more is one color (blank capture; a small solid crop is expected). `--compare`:
`identical`, `sizes differ`, or `N pixels differ (P%)` (`1 pixel differs (P%)`), the changed
region's box and the main colors of the changed pixels before → after; `--out` writes a diff image (changes
red, ignored pixels dimmed and bluish, the rest dimmed). It is not written when no pixel differs.

Separate changes also get their own boxes. After `changed region: …`, which is still the box
around all changes, comes `separate changes: N, largest first`, then a line `  x X, y Y, W×H px`
for each of the 8 largest boxes, and `  (+N more)` if there are others. Boxes with the same
area are sorted by top, then left. With one change there is no list. Changes with fewer than
16 unchanged pixels between them, across and down, always count as one. This uses a grid of
16×16 px cells: the changed pixels of a cell have one box, and the boxes of neighboring cells
are joined if fewer than 16 pixels are between them. So diagonal changes that are a little
further apart can also be joined. The boxes of separate changes can overlap, for example a
frame and a change inside it.

`--ignore X,Y,W,H` (repeatable, only with `--compare`): the pixels in this area do not count
as changed, so they are not in the number, the boxes or the colors. Shares are still shares of
the whole image. The second line is always `ignored: N pixels (P%)`, where pixels in several
areas count once. If nothing else differs, the first line is `identical outside the ignored
area (W×H px, tolerance T)`, also when the areas cover the whole image. Each value has four
whole numbers; spaces around them are allowed. Exit 2: `--ignore expects X,Y,W,H in whole
pixels, got …`, `--ignore X,Y,W,H is an empty area`, and `--ignore X,Y,W,H falls outside the
W×H px image` for an area that is not completely inside, however large its numbers; also
`--ignore` without `--compare`. Images of different sizes are not compared, so nothing is
ignored: after `sizes differ: …` comes `ignored: 0 pixels (images of different sizes are not
compared)`. Then each area has to fit into at least one of the images, or the error is
`… falls outside both images (W×H and W×H px)`.

`--crop x,y,width,height` (not x1,y1,x2,y2) writes the region to
`--out` and echoes the box; a region that is empty or not completely inside the image, however
large its numbers, exits 2. Writes are atomic. An image may have at most 268,435,456 pixels
(16,384 × 16,384, the largest `--size`). This is checked with the size in its header, before
memory is used for its pixels: `PATH: PNG too large: W×H px, at most 268435456 pixels`
(exit 2). An image of that size takes 1 GiB of memory, or 1.5 GiB while a grayscale one is
read. `--compare` reads two, and with `--out` it also makes the diff image.
If a reservation for a large PNG buffer fails, `shot` reports
`PATH: cannot allocate memory for PNG` (exit 1). PNG codec allocations and
systems that terminate a process when memory runs out remain limits.

#### `bykit shot URL --out a.png [--size 1280x900[,800x900]] [--theme light|dark[,…]] [--selector CSS] [--wait MS] [--wait-for CSS] [--full-page] [--reduced-motion] [--timeout 30]`
URL is `http://`, `https://` or `file://`; `--compare` and `--crop` are refused. Runs the
first Chromium-family browser found (`BYKIT_BROWSER`; Windows: Edge, Chrome under
Program Files / LocalAppData; macOS: Chrome, Edge, Chromium app bundles; else
`google-chrome`, `chromium`, `microsoft-edge`… on `PATH`) headless with a temp profile, one
session for all files, force-killed with its process tree on exit, error or `--timeout`
(exit 1, `timed out after Ns`), also when it fails to start. Unix: a SIGINT, SIGTERM or
SIGHUP to bykit during a one-shot `shot` or `page` also stops that browser and deletes its
profile; the call prints `error: interrupted by SIGTERM` (or the other name) and exits with
128 + the signal number. A session browser is not stopped: such a call just ends. After a
SIGKILL of bykit the one-shot browser and its profile stay. On Windows its children are
found as for `port --kill` below, but `taskkill` never runs for a browser of `shot`, `page` or
a session. It does not check start times, so even while the browser's pid is held it could
stop an unrelated process whose own parent once had that pid. If the process list cannot be
read or the browser does not end, only the processes found so far and the browser, through
the handle bykit holds, are stopped, and that counts as processes that may still be running.
Then its profile is deleted, retried for up to 3 s. If its processes may still be running, `warning: browser processes
may still be running` goes to stderr, or is added as a line to the call's error (so `--json`
errors stay one value); the exit code does not change. Transport: DevTools protocol over a websocket on
`--remote-debugging-port=0`, located through the profile's `DevToolsActivePort` file
(`--remote-debugging-pipe` needs inherited fds 3/4, unavailable to Rust's `Command` on
Windows); 127.0.0.1 only, lifetime of the profile. Per file: `Emulation.setDeviceMetricsOverride`
(scale 1, not mobile), `setEmulatedMedia` (`prefers-color-scheme`, `prefers-reduced-motion`),
navigate, wait for `load`, then `--wait-for` (polled until it matches), then `--wait`.
`--selector` scrolls the first match into view and clips to its box; `--full-page` clips to
the content size; neither: the viewport. Beyond the graphics texture limit (usually 16,384
px) Chromium repeats the start of the page, so a clip longer than 8,192 px on a side is
captured in pieces of at most that size, one after another, and joined. A page that changes
between the pieces can show a seam. A clip of more than 268,435,456 pixels is refused before
its first piece is taken (exit 1): `a capture of W×H px is too large (at most 268435456
pixels): capture a smaller part with --selector`. For this, the width and the height of the
clip are rounded up. The size of the finished image is checked, too, before it is written,
as the browser can round differently. Pieces are joined one row at a time.
The captured PNG of a piece is dropped once it is decoded. Files: one per theme × size, in that order;
`--out a.png` gives `a.png` for one combination, else `a[-theme][-width].png` (theme part
only with 2+ themes, size part only with 2+ sizes; `-WxH` if two sizes share a width),
e.g. `a-dark-1280.png`. Output: one line per file, `path: W×H px`, plus
`· CSS at x X, y Y, W×H` (page CSS pixels) with `--selector`. Errors: no browser (exit 2),
`cannot load URL: <net error>`, `selector not found: CSS`, element with no size,
invalid `--size`/`--theme`/selector (exit 2). If `--wait-for` runs out of time, the error
names its selector: `timed out after Ns while waiting for CSS`, followed by ` (raise
--timeout)`, `: the page did not answer (raise --timeout)` if it never did, or `: a dialog
(alert) blocks the page`.

For `shot URL`, `page` and sessions, `--timeout` and `--wait` can have any value that the
option accepts. Times of more than about ten years count as ten years. Sending a message to
the browser is limited by the deadline, or by the cleanup's own limit, but gets at least 50 ms.
After that: `timed out after Ns while sending to the browser (raise --timeout)`. The browser
can have received a part of that message, so nothing more is sent on this connection.
Everything after it fails with `browser connection lost: an earlier message was not sent
completely`, including cleanup calls. A one-shot browser is still stopped.

## Wave 4 commands

### `bykit page URL [--text [CSS]] [--html CSS] [--eval JS] [--console] [--a11y[=CSS]] [--network] [--click CSS]… [--click-role ROLE=NAME]… [--real-click CSS]… [--hover CSS]… [--select CSS=VALUE]… [--drag FROM TO]… [--dialog accept|dismiss] [--size WxH] [--theme light|dark] [--wait MS] [--wait-for CSS] [--timeout 30]`

`--evidence FILE.png` captures a viewport PNG after actions and waits. The
same call returns the accessibility tree, console messages and failed
requests. It can use an existing `--session` tab without navigating again.
`--a11y=CSS` can scope the tree. The network summary counts all observed
requests and lists failed ones. The PNG must be a new file in an existing
directory. The text follows ordinary output paging and includes the saved
PNG path.

Same browser, discovery, transport and cleanup as `shot URL`; one `--size` and at most one
`--theme`. With `--console`, `Runtime.enable` and `Log.enable` run before navigation; with
`--network`, `Network.enable` does too.
Order: emulate, navigate and wait for `load` (earlier console events dropped), each action in
order (`--click`: polled until the first match exists, then `scrollIntoView`, focus and
`click()`, then a render wait), `--wait-for`, `--wait`. Output, one section after another:
- `TITLE · FINAL_URL · W×H` (`(no title)` when empty);
- `--- dialogs: N ---`, only if a dialog opened (see "JavaScript dialogs");
- `--- console: N ---` and one line per `Runtime.consoleAPICalled` (`type: args`),
  `Runtime.exceptionThrown` (`exception: first line of the description`) and
  `Log.entryAdded` (`level: text`), each with ` (file:line)` when known, newlines
  flattened, clipped to 400 characters; the browser's own `favicon.ico` request is skipped.
  N counts all of them, but only the first 2,500 and the last 2,500 lines are kept, with
  `(N messages left out here, E of them errors)` (`1 of them an error`) between them. Errors
  are lines of the types `error`, `exception` and `assert`. With `--network`, only the start of a message of more
  than 4 KiB is used, or `(N characters, too long to redact)` (see `--network`). Each message
  becomes a line when it arrives, and browser events that bykit does not need are not kept.
  Limit: with `--console`, one browser message can have up to 128 MiB. A longer console
  message ends the connection, and the call fails with `browser connection lost: …`. Without
  `--console` or `--a11y`, the limit for replies is 16 MiB;
- `--- network: N requests, F failed ---` and its rows (see `--network`);
- `--- eval ---` and the `Runtime.evaluate` result (`returnByValue`, `awaitPromise`):
  strings raw, `undefined`, other values compact JSON, unserializable ones by description;
- `--- html CSS ---` and the first match's `outerHTML`;
- `--- a11y: N nodes ---` or `--- a11y CSS: N nodes ---` and its tree (see `--a11y`);
- `--- a11y changes ---` or `--- a11y changes CSS ---` and `- old` / `+ new` diff lines
  (or `(no changes)`) comparing the password-redacted accessibility tree before and after
  the call's actions (`--a11y-changes[=CSS]`; requires at least one action, `=` required
  for a selector);
- `--- axe: N violations ---` (`--axe FILE`): runs the user's local `axe-core` script on the
  page and prints each violation's impact, rule id, node count, help text and first targets;
- `--- text CSS ---` (or `body`) and its `innerText`, trailing whitespace trimmed.
Without `--text`, `--html`, `--eval`, `--console`, `--a11y`, `--a11y-changes`, `--interactive`, `--changes`, `--summary`, `--extract`, `--annotate`, `--axe` and `--network`, `--text` is
implied. Errors: not a URL, an invalid selector (also for `--a11y` and every action),
`--text`/`--html`/`--a11y` matching nothing (exit 2); `--click CSS: no element matched within
Ns`, other action errors, `page script failed: …`, cannot load URL, timed out (exit 1).
`--wait-for` names its selector when time runs out, as for `shot URL`. For a page read
with no actions or network report, an explicit selector can be checked once the DOM
is ready, while other resources are still loading. If actions were
completed before the error, the line below its message says how many, without their
selectors or values: `1 of 3 actions completed before this error` (`1 of 1 action …`). This
covers failures in a later action, in the waits and in the output. The failed action is not
counted, even if it can still take effect. If dialogs opened, the dialogs section comes next.
The first line is always the error, which `stats` uses.

#### Page actions: `--click CSS`, `--click-role ROLE=NAME`, `--click-ref REF`, `--real-click CSS`, `--hover CSS`, `--fill CSS=TEXT`, `--select CSS=VALUE`, `--press KEY`, `--drag FROM TO` (all repeatable)

With `--session`, `--a11y` labels interactive elements with references such as `[@e1]`.
`--interactive[=CSS]` lists just the controls in the page or subtree, e.g.
`@1 link Home` or `@2 button Save`. Field values are omitted. A toggle's role ends
in `+` (pressed), `-` (released) or `~` (mixed). Ordinary buttons have no suffix.
Use `--all` to get every row in one response. Narrow the scope if the tree is
incomplete or contains more than 5,000 controls.

`--changes` implies `--interactive`. Repeat the same `--interactive=CSS` for scoped
updates. Rows start with `+ ` for additions, `~ ` for changes and `- ` for removals.
Unchanged controls keep their numbers. A value-only edit may yield `(no changes)`.
A missing baseline, different selector, tab or document yields `(full snapshot)`.
These session modes conflict with `--a11y` and `--a11y-changes`, and with `--evidence`
outside `--flow`.

Pass `--click-ref '@e1'`, `--hover-ref '@2'`, `--fill-ref '@3=alice'` or
`--select-ref '@4=Pro'` to act on the DOM element from the most recent snapshot.
Use the same session and tab, and omit the URL. Both reference spellings work.
Fill and select split at the first equals sign. Select prefers an option's value
over a unique label. Hover uses real mouse input. Both hover and fill by reference
bring the verified tab to the front so focus and pointer events reach it.
A fresh full snapshot, navigation
to a new document or removal invalidates old references. Take a new snapshot to recover.
Use `--wait-for CSS` for asynchronous results. After clicks, hover, select and
key presses, Bykit watches for a DOM change and a frame, with a 50 ms fallback.
An explicit selector takes over after the final frame. Main-frame navigation
waits for the new DOM within the command timeout.

#### Page flows, assertions, summaries, and extra tools

- `--flow FILE.json`: run 1 to 256 ordered actions from a JSON array (up to 1 MiB), each an
  object with one action key and one string value (`click`, `real_click`, `hover`, `wait_for`,
  `fill`, `select`, `click_role`, `press`, `click_ref`, `hover_ref`, `fill_ref`, `select_ref`,
  `wait_text`, `expect`). Conflicts with inline action flags, `--expect`, `--wait-text`,
  `--close`, `--tabs`, `--close-tab`. Reference steps require `--session` and no URL. A flow
  cannot execute JavaScript, masks entered `fill`/`select` values in page output, caps flow
  output at 32,768 characters before CLI paging, and stops at the first failed step without
  replaying submitted actions.
- `--wait-text TEXT` and `--expect CONDITION` (`text=TEXT`, `url=URL`, or `selector=CSS`):
  repeatable inline actions executed in command-line order alongside other actions.
- `--summary`: prints the page header, completed count, main heading or form purpose when
  available, up to 8 visible fields (labels and states without values), 4 visible errors, and
  6 important actions; explicit sections such as `--text`, `--a11y`, `--a11y-changes`, or
  `--interactive --changes` still print.
- `--evidence FILE.png` with `--flow` (or when an inline `--expect` or `--wait-text` fails):
  requests a best-effort viewport PNG only on failure, skipped when the flow contains a fill,
  select, or printable key, or when a password/masked field or embedded document is present.
  See `docs/page-flow.md`.
- Additional source-checkout `page` tools: `bykit page URL --extract CSS` (extract one
  matched HTML `table`, `ul`, `ol`, or `dl` as structured JSON), `bykit page --session NAME
  --annotate FILE.png` (save a viewport PNG labeled with session control refs; always requires
  `--session`), and `bykit page --session NAME --back` / `--forward` (repeatable history
  navigation in action order, no URL). See `docs/page-tools.md`.

Actions run in the order they appear on the command line, mixed freely (`--fill '#q=bykit'
--press Enter --click '#go'`), after navigation (or, in a session without URL, on the
current page) and before `--wait-for` and `--wait`. Each action first waits, like
`--click`, until its selector matches (`--press` needs none) within `--timeout`.
- Clicking also focuses the element.
- `--click` and `--fill` first check that the element exists, which changes nothing, and then
  send the script that acts on it. That script is sent again only if it answers that the
  element is gone, as then it changed nothing. Errors (exit 1), each after `--click CSS: `
  or `--fill CSS: `:
  - `no element matched within Ns`: the last answer was that nothing matches.
  - `timed out after Ns: the page did not answer (raise --timeout)`: no check was answered,
    or a dialog opened during the last one. Nothing was changed.
  - `timed out after Ns before the click was sent (raise --timeout)` (`before the change was
    sent` for `--fill`): nothing was changed.
  - `timed out after Ns after its script was sent, which can still take effect: the page did
    not answer (raise --timeout)`: for example, because of a slow handler. `failed after its
    script was sent, which can still take effect: …` means that the browser answered with an
    error, for example because the page was replaced.
- `--click-role ROLE=NAME` does what `--click` does, but to the only node of the main frame
  that `--a11y` would print with this role and whole name. Here, the 5,000-node limit does
  not apply. It is still a scripted click.
  - The value is split at the first `=`. The role and name are compared exactly, including
    upper and lower case. The name can be plain (`button=Save`) or quoted as `--a11y` prints
    it (`button="Save"`, a JSON string). A name that starts with `"` must be quoted. In both
    names, whitespace and control characters become single spaces, and none are left at the
    ends. `ROLE=` matches only nodes without a name.
  - Exit 2, before the browser starts: no `=`, a role that is empty or contains spaces, a
    name with invalid quoting, a name with a masked part (two or more mask characters, such
    as `•••`), and a name of exactly 121 characters that ends with `…`, which is how
    `--a11y` shortens one. Give the whole name instead. Names with a masked part never
    match, also if the masked part is the value of a secret field (see `--a11y`).
    Values are never compared, and neither is anything below a field whose value
    `--a11y` hides. Limit: the few names that really look masked or shortened need
    `--click CSS`.
  - Nodes that the tree ignores and text that `--a11y` leaves out as repeated do not match.
    Nodes in open and closed shadow roots do. The contents of iframes do not, but the
    iframe element itself can.
  - Without a match, it looks again until `--timeout`: `no element matched within Ns`. It
    waits at least 50 ms between two looks, and after a slow one as long as that took, up to
    1 s. With several matches, it fails at once and clicks nothing: `N matches, nothing was
    clicked (use --click CSS)`. Below that are the first 5, then `(+N more)`. Each line has
    the tag with its id, or else its first class, the states, and the closest named node
    around it, such as `button#save disabled, in dialog "Settings"`, but never a value.
  - A match that is not an element (text, the page itself or content from CSS) is refused:
    `the match is not an element (use --click CSS)`. As with
    `--click`, an element without a `click()` method, such as one in an SVG, gets a `click`
    event at its middle instead, and a click on a disabled control succeeds but does nothing.
  - The click goes to the DOM node that was found, so it never goes to another node that
    took its place. The main frame's `loaderId` must be the same before the tree is read and
    after the node is found, as a new page can use the same node ids. The click script first
    checks that the node is still in the page. If the node or the page was replaced before
    the script was sent, or the script answers that the node is gone, it looks again until
    `--timeout`: `the page could not be checked: the element was replaced`. Other errors
    from the browser before the click have one second: `the page could not be checked: …`.
  - Limit: the role, the name and the number of matches are not checked again with the
    click. They can change after the tree is read, for example if the page reuses the same
    node for another button.
  - The click is never sent again after an unclear result. The errors are `timed out after
    Ns before the click was sent` (nothing was clicked) and, as for `--click`, `timed out
    after Ns after its script was sent, which can still take effect: …` or `failed after its
    script was sent, which can still take effect: …`. Every error begins with `--click-role
    ROLE=NAME: `, with the name shortened as in `--a11y`, unless the page crashed or the
    connection failed. A tree that is too large for one reply (see `--a11y`) is an error:
    `the accessibility tree is too large (use --click CSS)`.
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
  anything else exits 2 listing the names. `Control+`, `Shift+`, `Alt+` and `Meta+` before the
  KEY (`Control+k`, `Shift+Tab`) hold those modifiers; with `Control`, `Alt` or `Meta` nothing
  is typed. The page is in front and has focus, so a script's `focus()` fires its handlers
  too. A single character is also sent as text
  (`char` event) so it types. The same render wait as after a click follows each press.
  If `keyDown` was sent, even if only in part or without a reply, one `keyUp` follows, also
  after the deadline. It is never sent twice. `char` is sent only if `keyDown` worked and its
  reply did not come while a dialog was open. Before the `keyUp`, bykit looks for open dialogs
  and waits until they have closed, up to 0.5 s after the deadline. If one is still open, the
  `keyUp` waits for the last step for dialogs. For input that the page may have ignored, see
  "JavaScript dialogs". Errors begin with `--press KEY: ` and say how far it got, as for
  `--real-click`: `before its input was sent` or `after its input was sent, which can still
  take effect`. A single character is shown as `(one character)`, as it can be part of a
  password. If the connection is lost, the `keyUp` cannot be sent.
- `--real-click CSS` and `--hover CSS` send real (trusted) mouse input to the first match.
  `--click` is still a scripted click. The tab is brought to the front. The element is
  scrolled into view, and the mouse moves to the middle of its visible part. A hover moves it
  once and leaves it there. Both then wait for rendering, as after a click.
  - Before the mouse moves, the element must be at the same place in two checks about 50 ms
    apart, and the topmost element at that point must be the element or something inside it.
    This looks into open shadow roots, each inside the one before, so it always ends. It
    cannot look into closed ones: whatever is inside counts as their host. That also applies
    to disabled controls, native lists and file inputs in there. Form fields and other
    elements that are named like DOM properties, such as `parentNode` or `matches`, do not
    affect these checks. All of this also applies to `--drag`, except for the checks of
    controls.
  - A click waits for the reply to the move and another 50 ms, then checks that the mouse
    still reaches the element, as handlers of the move can cover or move it. If the element
    has moved away, the mouse follows it, with the same two checks before each move, until
    `--timeout`. If it is covered, nothing is pressed. Something can still change between
    the last check and the press.
  - The button is pressed once. It is released once, after the page has answered the press
    and open dialogs have closed, or when the time for that is up. After the deadline, the
    dialogs and the reply to the release can each take up to 0.5 s more. If a dialog is still
    open then, the release waits for the last step for dialogs, which sends it once the dialog
    has closed, or else at its end. Neither is ever sent again, and if no press was sent, no
    release is. While a dialog is known to be open, the mouse is not moved or pressed. If the
    page may have ignored the move of a click, the mouse is moved again, as nothing was
    pressed yet. A hover is not repeated. See "JavaScript dialogs" for the error.
  - For a click, a label and its control can stand in for each other, but not if the click
    would go to other interactive content inside the label: `a[href]`, `audio[controls]`,
    `button`, `details`, `embed`, `iframe`, `img[usemap]`, `input`, `label`, `select`,
    `textarea` or `video[controls]`. This also applies to a label named by CSS: if such
    content is at its middle, the label counts as covered by it.
  - A click that would open a native list or a file dialog is refused, also if it would do so
    through a label. These are not part of the page, so bykit cannot use them. This means a
    `<input type=file>`, and a `<select>` without `multiple`, with a `size` of at most 1 and
    without `appearance: base-select`. It is checked before the mouse moves and again before
    the press. If it still applies after one second: `a click would open a native list, which
    bykit cannot use (use --select)` or `a click would open a file dialog, which bykit cannot
    use` (exit 1). Nothing is pressed. Disabled controls are not refused for this reason, and
    hovers never are. If the page's own code opens a list or a file dialog, bykit cannot know
    that before the click.
  - Elements that are missing, hidden (`display: none` or `visibility`), without a size, out
    of view or moving have until `--timeout`: `no element matched within Ns`, `the element did
    not become visible within Ns`, `… did not get a size …`, `… did not come into view …` and
    `… did not stop moving …`. Covered or disabled elements have one second: `covered by
    div#id` and `the element is disabled` (all exit 1). What covers an element is named by its
    tag and its id, or else its first class, in at most 60 characters, never by its text.
  - Disabled means `:disabled`, a `:disabled` button around the element, or a label whose
    control is disabled. `aria-disabled` and `opacity` do not count. Contents of iframes
    cannot be selected.
  - These checks and the script of `--select` run in an isolated world of the main frame. It
    shares the page's elements, but page code cannot replace its functions. If the page is
    replaced while bykit waits, the checks go on in the new page. The first script in a new
    world is always a check, which changes nothing but the scroll position. Its result counts
    only if the main frame's `loaderId` is the same before the world is made and after the
    check. Otherwise the world's id could already belong to another one. If no check can run
    for one second: `the page could not be checked: …`.
  - If the tab cannot be brought to the front, the error names the action and says `before
    the click was sent` or `before its input was sent`.
  - `--real-click X,Y` (whole CSS pixels of the viewport, such as `12,12`) clicks whatever is
    at that point, for example the backdrop of a dialog. The checks of an element do not
    apply. A point outside the viewport is invalid input (exit 2), and nothing is pressed.
- If the deadline passes before `--real-click`, `--hover` or `--select` has sent its input or
  change, the error names the last known problem, as above, whenever the last check ran. If
  checks were answered but found no problem, it is `timed out after Ns before it could be checked again (raise
  --timeout)`. `the page did not answer` means that no check was answered, or that a step was
  sent and its outcome is unknown. A dialog that is still open is named instead. The text
  after `timed out after Ns` or `failed` says how far the action got: `before the click was
  sent` (the mouse may have moved), `before its input was sent`, `before the change was
  sent`, `after its input was sent, which can still take effect` or `after its script was
  sent, which can still take effect` (all exit 1).
- `--select CSS=VALUE` is split like `--fill`. It chooses the first option whose value is
  exactly VALUE. If there is none, it chooses the option whose label is exactly VALUE, if
  there is only one. That option becomes the only selected one, also in a `<select
  multiple>`. The element is scrolled into view but not focused, as a focus handler could
  change the options or replace the element. If the selection changes, `input` and `change`
  (bubbling) are dispatched once each, and the page's handlers get them. The last check, the
  choice and the events are one script, and no page code runs between the check and the
  choice. The script is sent again only if its check failed, as then it changed nothing. If
  it was sent but not answered in time, the change can still take effect, and the error says
  so. This is scripted, so the element need not be visible. A missing element has until
  `--timeout`: `no element matched within Ns`. A matching element that cannot be used, or
  has no such option, has one second. Then this fails without changing the selection (exit
  1): `not a select element`, `the element is disabled`, `the option is disabled` (also
  through its `optgroup`), `no option has this value or label`, or `no option has this value,
  and several have this label`. Errors never show VALUE or the page's options.
- `--drag FROM TO` waits for both elements, scrolls both into view and drags from center to
  center with real mouse input. A native HTML5 drag is intercepted and gets dragEnter,
  dragOver and drop; otherwise the mouse moves in steps with the button down. The target is
  measured again after the drag starts. Events of an earlier native drag that were not used
  are dropped before the button is pressed, after the page has answered the first move. A
  refused drop is not an error. If the deadline passes during the search for the elements,
  the error is what the last answered check found. If no check was answered, it is `--drag
  FROM TO: timed out after Ns: the page did not answer (raise --timeout)`, or `… before the
  drag was sent (raise --timeout)` if none was sent. Errors (exit 1): no
  match within `--timeout`, no size, covered by another element, both cannot be in the
  viewport at once (the message suggests a larger `--size`), or the page opened a dialog
  (also with `--dialog accept`, as the page ignores input while it is open). An invalid
  selector exits 2. Cleanup always runs, with up to 2 s extra: it answers dialogs as
  `--dialog` says, cancels an unfinished native drag (also one that a dialog or a slow
  `dragstart` handler hid from bykit), releases the mouse and turns interception off. The
  mouse is released only once. Before that, the page gets time to handle the earlier input,
  and bykit checks that no dialog is open. If one is, cleanup closes it first and then
  releases the mouse. If it does not close in time, the release waits, as for
  `--real-click`. If a release was sent but not answered, it is not sent again, as it can
  still arrive. After a native drop, the page can also get a `mouseup`, which a user's
  own drag would not send. Long-press drags are not supported.
- After the deadline, bykit sends the browser nothing but cleanup, such as the release of
  `--real-click`, the `keyUp` of `--press` (which then does not wait for a reply), the cleanup
  of `--drag` and the last step for dialogs (see below). Each has its own time limit. Limits
  can be exceeded by about 50 ms, or by more while a large message arrives.
- Errors name the step: `--fill #q: no element matched within Ns`.

#### JavaScript dialogs: `page --dialog accept|dismiss`
- A JavaScript dialog (`alert`, `confirm`, `prompt`, `beforeunload`) blocks the page. `page`
  answers the ones that open during the call, also while it waits for a script or for input.
  They are dismissed, or accepted with `--dialog accept`. The answer to a prompt never has a
  `promptText`. If it is accepted, the page gets a string, but bykit does not choose which.
- `--- dialogs: N ---`, right below the header line, lists the first 20 in order, such as
  `confirm: dismissed`, then `(+N more)`. The outcome is the one the browser reports. `not
  answered` means that it reported none. After an error, the section follows the message. A
  dialog's text is never kept or printed.
- Dismissing a `beforeunload` dialog keeps the page, and with it any unsaved changes. This
  shows as `beforeunload: dismissed, so the page stayed open`, and `(+N more…)` says so, too,
  if that dialog is not among the first 20. If it stopped the URL of this call from loading,
  the call fails (exit 1): `cannot load URL: the open page asked to stay (beforeunload) and
  its dialog was dismissed, so it is still open (page --dialog accept leaves it)`. If the page was
  leaving on its own, for example after a click on a link, the section is the only sign.
  Accepting allows the navigation, which can discard unsaved changes. `--close-tab` and
  `--close` do not use `--dialog`. `--close` kills a browser that has not closed within its
  grace period.
- Dialogs do not extend the timeout. A page that keeps opening them runs into it. The last
  step of every call looks for open dialogs and answers them, for at most about 1 s in total,
  even after the deadline. This includes calls that failed after they attached to the tab,
  for example because a session's tab has no page yet. Without a dialog, it only waits for
  one reply from the browser. A browser that has crashed, closed or stopped answering adds no
  more than this 1 s, and the first line of the error stays the same.
- If the last step runs out of time, the page can stay blocked. Unless it crashed or the
  connection is broken, the dialogs section then ends with one of these lines: `the page
  keeps opening dialogs, and the last one (KIND) blocks it`, `the last dialog (KIND) is still
  open and blocks the page`, or `the page keeps opening dialogs, so another one can block
  it`. The last one is used if none is known to be open. In a session, the line goes on with
  what to do: `; --close ends the session`, or `; --close-tab NAME closes the tab` for a
  named tab. The exit code does not change.
- If a dialog could not be answered, errors name its kind. They end with `: a dialog (alert)
  blocks the page`, such as `--click #go: timed out after Ns after its script was sent, which
  can still take effect: a dialog (alert) blocks the page`. This applies to all actions
  except `--drag`, to `--wait-for`, and otherwise to `timed out after Ns while waiting for
  the browser` (or `while loading URL`). If dialogs were answered but an action other than
  `--drag` still got no reply, its error ends with `: the page did not answer (raise --timeout)`.
- Limits: this covers the selected tab with the frames whose dialogs the browser reports for
  it, but not popups or other tabs. In a session, a dialog that opens between two calls stays
  open, also one from a page that never stops opening them. Later calls to that tab time out,
  as a new connection can neither see nor answer it. If nothing in the page of a tab from an
  earlier call answered by the deadline, and no dialog was reported, the error gets this
  line: `the page did not answer: the cause can be a dialog from before this call, which
  bykit cannot see or close; --close ends the session` (`--close-tab NAME closes the tab` for
  a named tab). A slow page can cause this, too. The DevTools protocol has no call that lists
  open dialogs. A script that keeps opening dialogs is not stopped, as that could leave the
  page's work half done.
- The browser drops input while a dialog is open, and replies to it at once. If the input
  itself opens the dialog, the reply comes only after the dialog has closed. So if the reply
  to an input of `--real-click`, `--hover` or `--press` comes while a dialog is open, the page
  may have ignored it, and the action fails (exit 1): `--real-click #go: a dialog (alert) was
  open, so the page may have ignored the input`. The exception is the mouse move before a
  click, which is repeated (see above). If this was the release, the error
  ends with `, and the mouse button can still be down` (`the key` for `--press`). The page can
  also have handled the input, if it opened the dialog just afterwards, for example with a
  timer. bykit cannot tell these apart, so it sends no press, key or release again, also not
  a release that may have been ignored. This covers only dialogs that the browser reports for
  the tab. `--drag` fails if any dialog opens.
- `shot URL` and `shot --session` also answer dialogs. They have no `--dialog` option and
  always dismiss. Everything else in this part applies to them, too. The dialogs section is
  below the lines for the files.

#### `page --a11y[=CSS]`
Prints Chrome's accessibility tree after the actions and waits: the whole page, or the first
match's subtree. CSS needs the `=`. Each line is an indented `role "name"`, with
`value="…"` and useful states: focused, disabled, required, readonly, multiselectable,
selected, modal, busy, checked, pressed, expanded, invalid, hasPopup, level. Ignored nodes,
nameless generic nodes and repeated text are flattened. Rich-text fields print no value.
Names and values are clipped to 120 characters and indentation stops at 40 spaces. After
5,000 nodes: `(+N more nodes: narrow with --a11y=CSS)`. A reply over 128 MiB
(roughly 100,000 nodes) is an error that suggests `--a11y=CSS`. Only the fields that are
printed are kept, so reading a reply takes about two to three times its size in memory.
If CSS matches an element that is not exposed, its exposed descendants are printed, else
`0 nodes` and `(nothing here is exposed to assistive technology)`. Iframes are listed as
`(content not shown)`: their contents are not covered.

Password values are never printed: the field shows `value hidden` and its children are left
out. This covers `type=password`, `autocomplete=current-password` or `new-password`, fields
whose child text is only mask characters, and fields whose DOM node cannot be read. Runs of
two or more mask characters (`•`, `◦` and `■`, the `-webkit-text-security` characters) in
names and values become `•••`. A password field the page changed to a
plain text input is recognised only by that `autocomplete`.

The browser masks `type=password` itself, but not the values of fields that only CSS masks,
or that are a password only by their `autocomplete`. The name of another element, such as
the label's checkbox, can repeat such a value, and so can the text in a field that is not in
the tree itself (`role=none` and disabled). So these values become `•••` in all names, texts
and values. A value of fewer than 4 characters is replaced only as a whole word. Other text
stays. The values come from the tree and from a read-only script in an isolated world, which
also finds fields outside the tree or the part of it that was asked for. They are only
compared in memory. `--click-role` uses the same rules for names. If the script does not
run, for example because the page keeps being replaced, the command fails and prints no
tree. Limits: the script cannot see fields in closed shadow roots. Those are covered only if
they are in the part of the tree that was read and have a text or numeric value, up to 5,000 nodes for
the ones known only by `autocomplete`. A value that changes between the two reads, that a
name repeats only in part or in another form, or that is fewer than 4 characters long and
joined to other letters or digits, can still be shown. Ordinary text that is the same as
such a value is hidden, too, so `--click-role` cannot match it (use `--click`).

#### `page --network`
Reports the main page's requests during this call; in a session, only this call's. The
section is printed after the console but collected last, so requests started by `--eval` are
listed. Failures and statuses of 400 or more come first, then start order: `METHOD
STATUS|ERROR URL · TYPE · SIZE · TIME`. Each redirect hop has its own row. `pending`: no
response seen. Time `open`: a response but no end seen. Time `-`: unknown. Size is `cached`,
`service worker`, a byte size or `-`. Errors are `net::ERR_…`, `canceled`, a known CORS or
blocked reason, or `failed`. Unusual methods print `(custom)`. WebSocket rows show only the
handshake, never frames. The browser's own favicon request is left out. Workers' own
requests and the insides of cross-site iframes are not covered. A worker script can stay
`pending`, such an iframe's document can stay `open`, and images reused from memory may have
no row. At most 2,000 rows are printed, then a count. Memory is bounded: each event is
reduced on arrival and at most 4,000 rows are tracked. The newest finished successful
non-WebSocket row makes room for a new request; if none can, the new request is not tracked.
The last line reports this.

Secrets: headers, cookies, post data and bodies are never printed or kept, and bodies are
never requested. URLs lose userinfo and fragment; query values and path parameter values
become `…`, and a query part without a plain name of at most 40 characters becomes `…`
entirely. `data:` URLs print only type and size. `blob:`, `javascript:` and similar URLs
print only their scheme; unknown schemes print as `(other scheme):…`. URLs are clipped to 200
characters after redaction. If a path contains another URL with a login, or with a port that
is not a number (which can be part of a password), the whole path becomes `/…`. This also
applies if that URL is percent-encoded, up to five times, and to a path that is encoded more
often than that. Decoded text is never printed. If a host is encoded that often, or hides
one of `@ : / \ ? #` behind encoding, the URL becomes `scheme://…`. A path segment, also an
encoded one, becomes `…` if it has a token whose form makes it certain: GitHub (`ghp_…` and
similar, `github_pat_…`), GitLab (`glpat-…`), npm (`npm_…`), Stripe (`sk_live_…` and
similar), AWS key ids (`AKIA…`, `ASIA…`), Slack (`xoxb-…` and similar), Telegram bot tokens,
JWTs with a base64url JSON object as the header, and `sk-…` with at least 32 more
characters that include a digit and an uppercase letter. Telegram tokens have a
decimal bot ID of at least six digits and 35 base64url characters, with an optional
`bot` prefix. Bare tokens and ordinary text of that shape look alike, so both are
hidden. Recognizable tokens in otherwise plain query or path parameter names are
also hidden. Hosts, ordinary parameter names, and path segments and flags without
a recognized secret form are printed. This includes IDs, hashes, and custom or
unrecognized tokens in those positions. In titles, error messages and console messages,
JWTs outside URLs become `…` too, with everything joined to them by letters, digits, `.`,
`_` or `-`. A JWT needs both of its first two dots. The recognizable token formats used
for URL paths are also hidden in plain text. Each URL, title, error message and console
message passed through redaction has a 4 KiB input limit. Larger inputs are replaced
in full by `(N characters, too long to redact)`, where N counts Unicode characters.
Of a larger console message, the start is shown instead, if it can be cut safely within the
first 4 KiB: `START… (+N characters, too long to redact)`. The line is still clipped to 400
characters, so this note is often not visible. A safe cut is before a space, `"`, `<`, `>`
or a backtick, so a URL or token that goes on after the limit is left out as a whole. Line
breaks and tabs are not used, as they can be inside a URL. In the whole message, the next of
`@`, `/`, `\`, `?` and `#` after the cut must not be an `@`, as it could end a login that
began before the cut. So the start is redacted exactly as in the whole message. Without such
a place, the message is still replaced in full.
With `--network`, the header, error messages and `--console` lines use the same
redaction, and HTTP reason phrases are left out of browser log entries. This covers the forms
browsers accept: any number of slashes or backslashes after `http:`, `https:`, `ws:`, `wss:`
and `ftp:` (without one, only if a `@`, `?` or `#` follows), `//user:pw@host`, tabs and line
breaks in the scheme or slashes, and `#name=value` of relative URLs. A URL with
leading slashes or backslashes and userinfo keeps its leading separators and uses
the same path, query and fragment rules as an absolute URL. In other relative URL
text, unmatched forms such as a bare fragment are printed. A URL ends at whitespace
or one of `"<>` and a backtick, but browsers accept these, and `@`, in a user name or
password. Everything from after the scheme and slashes to the last `@` before the next `/`,
`\`, `?` or `#` can therefore be a login, and cannot be told apart from ordinary text. If it
has one of these characters, all of it, with the host and path after it, becomes `scheme://…`
(`(other scheme):…`, or the original leading separators followed by `…` without
a scheme): `server http://h:80 is up; mail a@b.c now`
becomes `server http://… now`. This also applies after `http:` without slashes and after any
`//`. Ordinary text there is lost too, but the login is not shown and a host is never made
up from such text. The same goes for a login in a URL inside another URL or a query value
(`?to=https://u:my pw@h`). The text stays when no such `@` follows: `http://h:80/ is up; mail a@b.c`.
After that, a word of the text (up to whitespace, `"`, `<`, `>` or a backtick) that still
decodes to a URL with a login or to text containing a recognizable token becomes
`…`, with the same five rounds: `GET
/in/http%3A%2F%2Fu%3Apw%40h 404` becomes `GET … 404`. Punctuation around the word stays. If
such a login has one of these characters in it without encoding, it is split into several
words and may not be found. Any word that is encoded more often than that becomes `…`, too.
An exception is redacted before it is cut to its first line. Browsers end the login at a raw
`/`, `\`, `?` or `#`, so what follows is a path, query or fragment and is treated as one.
Content requested with `--text`, `--html` and `--eval` is printed as provided.
`--a11y` uses its own password masking.

#### `bykit shot URL --session NAME` and `bykit shot --session NAME --out a.png`
`shot` accepts `--session NAME` with the same session as `page` (same state dir, lock,
idle clock, ownership checks; it starts the session when none is live) and its default tab.
With URL that tab navigates there first, as `page --session NAME URL` does; without URL the
current page is captured with no reload (a session with no page yet: exit 2, as for
`page`). Each file sets its size and theme on the tab; the last one stays in effect until
the next call sets its own (`page` re-applies `--size`/`--theme` on every call). The
viewport override itself ends with each call. Between calls the page has the size of the
session window, which a new session sets to 1280×900 (`Browser.setContentsSize`; a browser
without it keeps its own size). At that size a call resizes nothing, so a screenshot right
after another does not wait for the page to be resized back. Without `--session`, `shot` is
unchanged.

#### Output of `shot URL` (all modes)
With one file: `path: W×H px` (plus the `· CSS at …` box with `--selector`). With two or
more files written to the same directory: first `N files in DIR`, then one line per file
with the file name only (`card-dark-1280.png: 1280×900 px · CSS at x 24, y 96, 480×320`).
Files in different directories keep full paths. If dialogs opened, their section comes next
(`--- dialogs: N ---`, see "JavaScript dialogs"). With `--session` a last line says
`session NAME` (`session NAME (new)` when this call launched it).
If the capture fails after it wrote some of its files, for whatever reason, the line after the
error names all of them with their paths, in the order in which they were written: `written
before the error: out/a-dark-1280.png, out/a-dark-800.png`. They are kept.

#### `bykit page --session NAME [URL] [same flags]` and `bykit page --session NAME --close`
Opt-in: without `--session`, `page` is unchanged (one browser per call). NAME is 1-32 of
`A-Za-z0-9_-` (else exit 2). A session is one headless browser with a default tab and
optional named tabs, kept running between calls so follow-up calls skip the launch and the reload:
- State: `sessions/NAME/`, in the same directory and with the same checks as the `logs`
  directory of `run`: in `LOCALAPPDATA/bykit` on Windows, elsewhere in `bykit` in an absolute
  `XDG_STATE_HOME`, else in a private `~/.local/state/bykit` or `bykit-UID` in the temp dir.
  A session that an older version opened in another place is not found. It holds `profile/`
  (the browser's `--user-data-dir`, never the user's own profile) and `session.json`
  (`{pid, started, target, tabs?}`: browser pid, its creation time, the default tab's target
  id, and a map of named tabs to target ids), and `lock`, which bykit never deletes. `tabs` is
  left out when empty, so older files load and files without named tabs are unchanged.
  Versions without tab support ignore it; if one rewrites the file, the names are lost and
  those tabs are listed as `(unnamed)`.
  The latest session snapshot also uses `a11y-refs.json` for document and element
  identifiers. Compact snapshots store fingerprints of the selector and rendered
  rows for subsequent comparisons, without storing the original strings.
  macOS uses microsecond creation times and records `precise_start: true`. If a
  pid from an older record still runs, bykit retains the record and reports
  `pid N has an older macOS start record; close the browser manually`. After the
  browser exits, `--close` can clear the old record. On macOS a process can exit
  and its pid can be reused between the last identity check and a signal.
- First call (no live session): launch the browser like `page`, but detached (own process
  group, stdin/stdout/stderr null, no console window), so a caller that captures bykit's
  output is not held open by the browser. Then create the tab and write `session.json`.
  If the start fails anywhere up to starting the watcher, the new browser and its children
  are killed, even if the browser has already exited, and the call fails. `profile/` is
  deleted only if this call made it: an older one holds the session's data, and another
  browser could be using it. Leftovers are reported as for `shot URL`.
- Later calls: the session is live when `session.json`'s pid is running with the same
  creation time, that pid owns the listening TCP port named in `profile/DevToolsActivePort`,
  and the websocket there answers `Browser.getVersion`. Then bykit attaches to the
  selected tab; a missing default tab is recreated.
  A verified browser gets the remaining `--timeout` to answer `Browser.getVersion`.
  If the connection or probe fails, the call fails and the browser and its pages stay,
  because a slow browser cannot be told from a hung one. A hung one can use the whole
  `--timeout` of each call until `--close` ends it, so the error also says `the browser of
  session NAME did not answer: raise --timeout, or end it with --close`.
  If there is no record, the pid is dead or reused, or the recorded browser does not
  own the endpoint, a call with a URL can relaunch within its remaining time. A
  matching browser is stopped first, the profile is kept, and `session.json` is
  rewritten. If the browser may still run after forced cleanup, the call fails
  (exit 1, `session NAME: its browser does not answer and could not be stopped`).
- URL is optional with `--session`: given, the tab navigates there and waits for `load`
  as in `page`; omitted, the tab stays on its current page (no reload) and clicks, waits,
  `--eval`, `--text`, `--html` act on it. Omitted when no session is live (nothing is
  launched) or the tab is still at `about:blank`: `session NAME has no page yet: give a URL`
  (exit 2). `--size`/`--theme` are applied on
  every call (no reload).
- A given URL is always loaded. Browsers only scroll when it is the current URL with a
  fragment (the old page gets `hashchange`), so the tab then goes to `about:blank` and loads
  the URL from there. It is not reloaded, since that could send a form again. The tab's
  history gets entries for this. A `beforeunload` dialog is answered as for any navigation.
- A crashed page is found when the call attaches (`Inspector.enable`). With URL the same tab
  is recovered through `about:blank` and loads it; without URL: `the page crashed: give a URL
  to load it again` (exit 1). If the page crashes during a call, also without `--session`, the
  call ends at once with `the page crashed` (exit 1). On Unix the browser runs with a soft
  core dump limit of 0: a core can hold page content, and writing one can delay the report
  of the crash.
- `--console` reports only the selected tab's messages whose timestamp is at or after the
  start of this call.
- The header line ends with ` · session NAME` (` · session NAME (new)` when this call launched
  the browser), then, with `--tab`, ` · tab T`, followed by ` (new)` or ` (adopted)` if so.
- `--tab NAME` uses a named tab; actions, waits and console belong to it. Names follow the
  session name rules (`invalid tab name`, exit 2), and `default` means the default tab. A new
  name with a URL opens a tab; without one it adopts the only unnamed page, such as a popup.
  None or several: exit 2. Popup blockers may stop popups opened by `--click`, which is a
  scripted click; `--real-click` and `--press` send real input. The selected tab is activated when several
  pages are open or it is new. A relaunch starts without named tabs.
- `--tabs` prints `session NAME: N tabs` and one `TAB · TITLE · URL` row per page: the default
  tab, named tabs by name, then `(unnamed)` ones. URLs and titles are redacted as for
  `--network`; titles are clipped to 120 characters. After 50 rows: `(+N more)`.
- `--close-tab NAME` prints `tab T of session NAME closed` or `tab T of session NAME was
  already closed` (exit 0). The default tab is refused (exit 2, use `--close`), and so is an
  unknown name (exit 2). If the default tab is missing, it is recreated first.
- `--tabs` and `--close-tab` take no URL and no other page flag except `--timeout`. They never
  start or kill a browser: if the session is not live, they print `session NAME: not running`
  (exit 0). A running browser that does not answer exits 1 and points to `--close`. Once the
  recorded process is found alive, the call counts as activity. Named tabs whose page is gone
  are forgotten under the lock.
- One call at a time per session: an exclusive lock on `NAME/lock`; a second call waits
  for it until its own `--timeout`, then `session NAME is busy` (exit 1). A call that gets
  the lock checks that its handle is still the file at `NAME/lock` (Unix: device and inode;
  Windows: volume serial and file index) and otherwise waits on the current file. The lock
  file's modification time is the idle clock; each call refreshes it when it starts and when
  it ends, whether it succeeded or failed.
- Lifetime: until `--close` or 15 minutes without a call. A detached watcher (bykit itself,
  started with the browser) closes an idle browser as `--close` does. If the browser cannot
  be stopped, it tries again after another idle period.
  `BYKIT_SESSION_IDLE` (seconds) overrides 15 minutes, mainly for tests. On Windows the
  browser and watcher break away from the caller's job object; when that job forbids
  breakaway they are started inside it, so the session may not outlive the caller (a job
  closed with kill-on-close ends it) and the next call relaunches.
- `--close` uses one 6 s deadline to connect to the recorded browser's DevTools port,
  send `Browser.close`, wait for its reply, and let the browser finish saving its profile
  and exit. The deadline also covers the websocket handshake. If a
  connection cannot be made, or the browser is still running at the end of the grace
  period, bykit falls back to a kill guarded by the recorded pid and creation time.
  After graceful exit, bykit also stops helpers in the browser's verified Unix
  process group or Windows descendants verified by process handles. Helpers that
  leave the Unix group and Windows helpers whose ancestry cannot be established
  may survive. Unix group signaling has a residual race if the entire old group
  exits and its ID is reused between the check and the signal.
  On Windows, forced cleanup can wait up to 2 s per process snapshot, with at most
  10 snapshots and one final root wait of up to 2 s (22 s of process waits).
  `session.json` and `profile/` are removed while the lock is held. The lock file stays.
  Output is `session NAME closed`, or `session NAME: not running` (exit 0) when nothing
  was live. If some processes may still be running, exit 1 with `session NAME was not
  closed completely: browser processes may still be running` on the first line and
  the relevant pids and reason on the next line. If the recorded browser may still be
  running, its state is kept so `--close` can be repeated. `--close` takes no URL and no
  other `page` flag (exit 2). It waits up to 30 s for the lock.
- Errors from the page itself (load failure, script error, selector not found) leave the
  session running; `--timeout` on a session call stops the call, not the browser.

### `bykit port PORT [--kill]`
Listening TCP sockets on PORT, any local address: one line per process, `port P: pid N
NAME` plus ` · COMMAND` (control characters such as line breaks shown as spaces, clipped to
200 characters) when it is known and differs from the name; `port P: free` when none.
Windows: IP Helper listener tables for IPv4 and IPv6,
falling back to `netstat -ano` TCP rows whose foreign address ends in `:0` if a table query
fails; image names from one ToolHelp process snapshot
(the names `tasklist` prints), no command line. Linux: `/proc/net/tcp{,6}` rows in state `0A`, the socket inode found under
`/proc/*/fd`, `comm` and `cmdline`; a socket whose process cannot be seen is an error. macOS:
libproc, without starting a program: the socket descriptors of every process this user may
inspect (`proc_pidfdinfo`, as lsof reads them; other users' processes are not seen), the name
from `proc_name` and the arguments from `KERN_PROCARGS2`; if libproc fails or a socket's info
has an unexpected size, lsof as on other Unix. Other Unix: `lsof -nP -iTCP:P -sTCP:LISTEN -Fpc`
(exit 1 means free) and `ps -o command=`. Each helper runs with a 15 s deadline. `--kill`
refuses bykit's own pid and pids up to 4, then
kills each listener's tree (Windows: descendants from ToolHelp snapshots are held by
process handles and terminated children first. A process counts as a child only if it
was created at or after its parent and before the snapshot. When a process cannot be
opened for termination, bykit tries to open it to verify its creation time and wait
for its exit. The processes in each snapshot get up to 10 s to end once terminated
(termination finishes only when every thread has left the kernel, which can be slow on a
busy machine), or 2 s when they could not be terminated. The search repeats
until it finds nothing new, up to 10 snapshots, because a process can start children
until it exits. If the process list cannot be read, the root does not end, or the search
limit is reached, `taskkill /T /F` runs only with an open root handle. If the handle
cannot be opened, exit 1 with `pid N could not be opened: REASON`. The handle keeps its pid from being
reused while taskkill runs. Bykit then tries to terminate the held root and waits up
to 2 s for its exit. Both must work, else exit 1 (`killed pid N, but its children may
still be running: …` when only taskkill failed). If a child's exit cannot be confirmed,
exit 1 with `killed pid N, but could not kill its children:
pid A, B still running`. Unix: SIGKILL to the descendants, children first, from the parent
pids in `/proc/*/stat` (Linux) or libproc (macOS), else from `ps -A -o pid=,ppid=`, with the
same error for those that refuse the signal, or `could not kill pid N` when the root does),
then looks again every 10 ms for up to 5 s until the port is free, else exit 1. macOS first
waits up to 500 ms of that time for the listeners to end (kqueue `NOTE_EXIT`, registered
before the signal), then looks after pauses that grow from 1 ms to 10 ms. On success it
prints one line: `port P: killed pid N NAME and its children, now free` (several listeners:
`pid N NAME, pid M NAME and their children`). Port 0 exits 2.

### `bykit serve DIR [--port 0] [--for SECONDS] [--spa]`
Binds 127.0.0.1:PORT (0 picks a free port) and flushes `http://127.0.0.1:PORT/`
and `serving DIR until stopped` (or `for Ns`) before serving. At most 32
connections have workers at once. Until one is free, the system keeps new
connections waiting, as far as its queue allows. Temporary
accept errors retry after 20 ms. Permanent accept errors exit 1.

Each connection handles one request and closes. The complete request head must
arrive within 10 s of acceptance. Reaching 16 KiB without the final blank line
gives 431. HTTP/1.0 and HTTP/1.1 both require exactly one `Host`. Allowed hosts
are `localhost`, names ending in `.localhost`, IPv4 addresses in 127.0.0.0/8,
`[::1]` and the bound address. Case is ignored and an optional numeric port
may be given. Absolute URLs, invalid or repeated Host headers and malformed
request lines give 400 before file lookup. Request line fields are separated
by ASCII spaces. `GET` and `HEAD` are supported (else 405).

The path, without query and fragment, is percent-decoded: each escape must have
exactly two hex digits, and the result must be UTF-8 (else 400). The query is not
decoded. DIR can be deleted or moved and created again while `serve` runs.
A `..` segment or one with `\`, `:` or NUL gives 404. Files must stay inside
the canonical DIR when opened. Windows checks the open file. Linux resolves the
canonical target beneath a fresh root descriptor with `openat2` when available.
On older kernels or when a sandbox denies the call, Linux walks the canonical
path without following links and checks the open directory. Linux uses `/proc`
for directory checks. macOS checks the open directory and compares the opened
file with its directory entry. It also accepts alternate directory spellings when
the device and inode identify an ancestor with the same identity as DIR. The
directory and entry checks can still race with concurrent local renames.
Other systems have no such check, so every path gives 404 there.
A directory without a trailing slash
redirects (301, query kept). With one it serves `index.html` or gives 404.
Redirects stay on the same server. The `Location` is one `/`, the path's names
(with empty names and `.` removed), each followed by `/` and with every byte
except `A-Z a-z 0-9 - . _ ~` percent-encoded, and the query, where only bytes
outside visible ASCII are encoded (invalid UTF-8 in it first becomes `�`).

Responses carry `Content-Type` by extension (text types with `charset=utf-8`,
unknown types use `application/octet-stream`), `Content-Length`,
`Cache-Control: no-store`, `Cross-Origin-Resource-Policy: same-site` and
`Connection: close`, and files also `X-Content-Type-Options: nosniff`. With these and the
`Host` check, current browsers do not let pages of other sites read the files or load
them as scripts. Local pages on another port of the same host can still load them, but
there are no CORS headers. This protection depends on browser enforcement.
Other local programs can make the same requests as curl. Navigation from
another site remains allowed, and requests without Fetch Metadata are accepted.

Headers and each body chunk of at most 64 KiB have 10 s each to write to the
socket. While all 32 connections are in use, a file body also has a budget of 5 minutes
plus 1 second for each full 16 KiB written to the socket. This is checked before
each write, and only then can it end a download; otherwise there is no total limit.
Blocking file system operations can hold a worker past a deadline because
they cannot be interrupted portably. A file is streamed up to its size when
opened. Growth adds no bytes to that response. Early EOF closes the connection.
`HEAD` sends the headers only. After writing a 4xx response, the server shuts
down its write side and drains up to 64 KiB of input for at most 100 ms.

Runs until killed. With `--for`, stops after SECONDS and prints
`stopped after Ns: R requests`. Output is unpaged. A missing or non-directory
DIR or an unrepresentable `--for` duration exits 2.

`--spa` (off by default) is for single-page apps: a page navigation that finds nothing gets
DIR's own `index.html` with status 200. A page navigation is a `GET` or `HEAD` whose last
path name has no dot (so no extension, and not `.env`) and whose `Accept` header lists
`text/html` (any case, `q` above 0). `*/*` alone is not enough, so missing assets and API
calls still get 404; so do routes with a dot in the last name (`/users/a.b`) or a `:`
anywhere. Existing files always win. A directory with its own `index.html` works as without `--spa`. One without it
counts as nothing found, so a page navigation gets the fallback without a redirect, with or
without the trailing slash. Paths refused as above never get the fallback, and neither
does one with a part that leads out of DIR, or with a link to nothing, so the answer does not
show what exists outside. `index.html` must be a file inside DIR (symlinks followed), else
exit 2 before serving; if it disappears later, 404. The `serving` line ends with
` · SPA fallback index.html`.

## Wave 5 commands

### `bykit wait TARGET... [--match REGEX] [--timeout SECONDS]`

For file targets, `--match REGEX --tail N` (1–100 lines) adds recent log context
to both ready and timed-out results. Context reads at most the final 64 KiB and
shows at most 200 characters per line.

Waits until every target is ready. A round of checks starts every 25 ms during the first
second, then the pause grows to 100 ms at 4 s (a round that takes longer is followed by the
next at once). The deadline defaults to 30 seconds; fractions are allowed. A timeout of 0 or
less, or no target, exits 2. Targets:
- `5173` or `:5173`: a TCP connect to 127.0.0.1 or [::1] succeeds (both are tried at once).
- `http://…`: an HTTP/1.1 GET (Host header, `Connection: close`) gets a status below 500.
  Path and query bytes outside the URL-safe set (unreserved, sub-delims, `:@/?`) are
  percent-encoded (spaces, non-ASCII); existing `%XX` escapes are kept, a lone `%` becomes
  `%25`, and `#fragment` is not sent. An `http(s)://` target containing a control character
  (CR, LF, tab, …) exits 2 (`invalid URL`).
- `https://…`: a TCP connect to host:port (default 443) succeeds; no TLS, no status check.
- `pid:N`: process N has ended. A process not running when waiting starts is ready at once
  (`ready: pid N (not running)`); a pid reused by another process (other creation time)
  counts as ended (`(exited)`). `pid:0`, a non-number, or bykit's own pid exits 2.
- Anything else: the path exists. With `--match REGEX`, every such path must also hold a line
  matching REGEX; the ready line shows it: `ready: server.log (line 3: Listening on :5173)
  after 0.4s`. The file is read on from where the previous check stopped (from its start
  again if it got shorter); a last line without a line break is matched too. Not ready
  reasons: `missing`, `empty`, `no matching line yet`. `--match` without a path target, or an
  invalid or empty REGEX, exits 2.

A name lookup, a connection attempt, and each read or write get at most 1 s, or the time left
until the deadline if that is less (but at least 50 ms). On Windows, which answers a refused
loopback connect only after ~2 s of retries, a connect to loopback addresses gets 50 ms at
first, growing to 250 ms at 2.5 s, and one cut short counts as `connection refused`. A
lookup that takes longer keeps
running, and later checks wait for it instead of starting another, so each target has at
most one lookup thread; until it answers, the error is `still resolving HOST`. A lookup never
keeps bykit from exiting. A status line that stops halfway, or is still arriving at the
deadline, is not ready (`no complete response`). A target that is ready stays ready. On
success (exit 0) it prints one line per target in the given order: `ready:
http://127.0.0.1:5173/ (200) after 1.2s`, `ready: port 5173 after 0.1s`, `ready:
dist/index.html after 0.0s`. On timeout (exit 1, stderr) it prints one line per target that
is not ready, with the last error: `not ready after 30s: port 5173 (connection refused)`.
Not paged.

### `bykit http [METHOD] URL [--json-body JSON | --body TEXT] [--header KEY:VALUE]… [--all-headers] [--timeout 10]`

Sends one HTTP/1.1 request to a server on this machine and prints a short answer. Only
`http://` to a loopback host (`127.0.0.1` and the rest of 127.0.0.0/8, `localhost`, `[::1]`)
is allowed; any other host, `https://` or another scheme exits 2 before connecting, so a
request and its secrets never leave the machine. `localhost` is not looked up: 127.0.0.1 and
[::1] are tried at once. `:5173/api` is short for `http://127.0.0.1:5173/api`; a URL without a
scheme gets `http://`. Path and query are encoded as for `wait`; `#fragment` is not sent.

METHOD defaults to GET, or POST with a body. `--json-body` must be valid JSON (else exit 2)
and sets `Content-Type: application/json`; `--body` sends text (`text/plain; charset=utf-8`).
(The output flag `--json` is global, hence `--json-body`.) `--header`/`-H` is repeatable and
replaces a default of the same name (Host, User-Agent, `Accept: */*`,
`Accept-Encoding: identity`, Content-Type); Content-Length, Transfer-Encoding and Connection
are set by bykit (`Connection: close`) and refused as `--header`. `user:password@` in the URL
is sent as Basic authorization. `--timeout` (seconds, fractions allowed, > 0) covers connect,
send and the whole answer.

Output: `HTTP 200 OK · 12 ms · 148 bytes` (body bytes after chunked decoding), then the key
response headers in their order (`content-type`, `location`, `content-encoding`,
`set-cookie`, `www-authenticate`, `retry-after`, `allow`; every header with
`--all-headers`), `note:` lines, a blank line and the body. A JSON body (`application/json`,
`+json`, or text starting with `{`/`[` that parses) is pretty-printed; other UTF-8 text is
printed as is; anything else is `[binary body: N bytes, TYPE]`. HEAD, 1xx, 204 and 304 have
no body; interim 1xx answers are skipped. The body is framed by `Transfer-Encoding: chunked`,
else `Content-Length`, else connection close. A body that ends early, is still arriving at
the deadline, or exceeds 8 MiB is marked partial. Malformed JSON is withheld from both
output and storage. For a stream of JSON objects or arrays, only complete redacted records
before the first parsing error are retained. Output is paged like
other commands (footer summary `HTTP CODE`); `--page N` sends the request again, so it is
refused (exit 2) for methods other than GET, HEAD and OPTIONS.

A JSON body longer than 4 KiB is shown as its shape: the type of each top-level key (at most
16), or of the elements with two samples. Numbers and flags show their value, and in an answer
of 400 or above short texts do too, also those one level down (`error: {"message": ...}`), as
they say what went wrong. A text that may hold a secret (`key=...`, a long mix of letters and
digits) is shown as `string`. `--all` prints the whole body
instead, and `--budget N` pages it.

A text body longer than 4 KiB as shown (pretty-printed and redacted) is also saved to
bykit's log folder as `http-kept-XXXXXX.json` (JSON) or `http-kept-XXXXXX.log` (other text),
so it can be read with `bykit read`, `bykit json` or `bykit log --query` without sending the
request again. The path is printed as `note: full body saved: PATH` above the body and in
the footer summary (`HTTP 200 · full body: PATH`). Incomplete captures use `partial body saved` and
`partial body` instead. Saving fails open: if the folder is not
writable, the answer is printed without the note. These files are pruned with run logs
(`BYKIT_RUN_LOG_MAX_AGE_DAYS`).

Redaction: `Authorization` and `Proxy-Authorization` keep only the scheme
(`Bearer [redacted]`); `Cookie` and `Set-Cookie` keep cookie names and attributes; headers
whose names contain token, secret, password, apikey, session, cookie, credential, signature
or auth(orization) are `[redacted]`; URLs in `location`, `content-location`, `link` and
`refresh` lose `user:pass@` and secret-looking query values; JSON values under such keys,
`Bearer`/`Basic`/`Token` credentials and JWTs in text are replaced by `[redacted]`, and so are
the login and the secret query or fragment values of an address inside a text.

Exit 0 for any complete status line and headers, whatever the status. Exit 1: connection
refused (`cannot connect to 127.0.0.1:5173: connection refused`), no answer before the
deadline (`timed out after 10s waiting for the response headers`), or not HTTP. Exit 2: bad
input as above.

### `bykit mv SRC DST [--refs]`

Moves one file or directory, creates missing parent folders and prints `moved SRC -> DST`.
If the move fails, the folders this call created are removed if empty. It never overwrites
or moves into a directory: an existing DST (also a directory, broken link or other hard
link, however SRC's letters are typed) exits 1 (`refused`). The final rename itself refuses
to replace anything: `MoveFileExW` without flags, `renameat2(RENAME_NOREPLACE)` or `renamex_np(RENAME_EXCL)`.
Where that is unsupported, a regular file is hard-linked and its old name removed; anything
else, or a file that cannot be hard-linked, is refused. If the old name cannot be removed,
the error says both names exist. A rename that changes only letter case is allowed; if the
direct rename is blocked, it takes two such steps through a temporary name, and the error
names that file if it cannot be renamed back. Links are moved themselves. It does not touch
Git's index.

Exit 2: SRC missing (`not_found`); same path or DST inside SRC, with links, `..` and letter
case resolved (`usage`); a filesystem root, the current directory or one of its parents
(`refused`); a parent that is a file or broken link (`io`); on Windows, a DST name with a
forbidden character, a trailing dot or space, or a device name (`path_syntax`). A trailing
slash means a directory: it is refused on a SRC that is a file or link, and on a new DST
when SRC is not a directory (`usage`).

Across drives or file systems only regular files move: copied to a temporary file beside
DST, synced, compared byte by byte and placed without overwriting; SRC is deleted last.
Modification time and permissions (without set-ID and sticky bits) are kept where possible;
failing to set them is not an error. Ownership, ACLs, extended attributes and alternate data
streams are not kept. If SRC is seen to have changed or cannot be deleted, exit 1 says both
copies exist. Directories, links and special files are refused.

`--refs` then lists, with line numbers, lines under the current directory that mention the
old path (with `/` or `\`), or a quoted path ending in the file's name without its extension
(its own or a `.js`, `.jsx`, `.cjs`, `.cjsx`, `.mjs` or `.mjsx` extension may follow; after a
directory's name, more path may follow). A SRC outside the current directory is searched for
by its path below their shared folder. It uses `find`'s ignore rules and deadline, is a text
search that can miss or over-report, and says when it stopped early. SRC's last name must be
spelled as stored (`usage`). A search error after the move exits 0 and reports both.
`--page N` above 1 never moves: SRC must be gone (after a case-only rename, its old spelling
may still open DST) and DST must exist; then it only lists. Page 0 exits 2 before moving
(`page_range`). As with `find`, pages can shift when the deadline cuts the search short, so
the `next:` page may then be out of range. Plain `mv` rejects `--page`.

### `bykit ask [--file REQ.json] [--timeout SECONDS]`

Sends a request (a file or stdin, UTF-8, at most 1 MB = 1,048,576 bytes without a BOM) to
the program in `ask.command` and prints its answer. bykit opens no network connection; what
the program does is up to the user. The request is `{"state": {…}, "questions": {"NAME":
{"type", "instructions", "criteria"}}}` with at least one question and non-empty
`instructions`. `choice` criteria are an object of at least two options with string
descriptions, `noul` exactly `"true"` and `"false"` with string values, and `score` an array
of at least two strings. Other keys, such as `model`, are allowed; a repeated key anywhere is
refused. Invalid requests exit 2 (`data`) before the program starts; errors inside a question
name it, and up to 10 problems are listed. The bytes are passed on unchanged except for a
UTF-8 BOM. Terminal stdin without `--file` exits 2 (`usage`), as does `--timeout 0`; an
unreadable file exits 2 (`io`).

The program must be an absolute path or a bare name on PATH; relative PATH entries and the
current directory itself are skipped. An invalid or missing program exits 2 (`config`). It
starts without a shell, in the user config file's folder, so relative arguments resolve
there. `--timeout` (default 120 s) applies separately to reading the request and to the
program. On timeout, or when the answer exceeds 1 MB, the process tree is killed as in
`run`; if the limit is found only after the program exits, nothing is killed. Processes left
after an exit are not killed, and bykit waits at most 2 s for the output pipes to close.
Unix: a SIGINT, SIGTERM or SIGHUP to bykit while the program runs kills the process tree in
the same way; the call prints `error: the ask command was interrupted by SIGTERM and was
killed` (or the other name) and exits with 128 + the signal number (`interrupted`).

The answer must be exactly one UTF-8 JSON object (a BOM is ignored); only whitespace between
tokens is removed. It is printed whole, whatever the budget, and it is all that plain output
puts on stdout: a config warning goes to stderr and `--all` adds no size line. Failures exit
1: `command_failed` (cannot start, or non-zero exit), `timeout`, or `data` (invalid, missing
or oversized answer). Only failures show program output: up to 300 characters from the end
of stderr, or from the start of stdout when a non-zero exit left stderr empty, with control
characters removed. `--page` is rejected; nothing from the request or answer is logged.

### `bykit env [FILE] [--compare OTHER]`

Checks a dotenv file (default `.env`) without showing any value: output holds key names,
statuses, lengths, file names and line numbers only. No text after a key's `=` and no text
of a line that does not parse is ever printed, also not in warnings, `--json` or errors.
- Parsing: blank lines and `#` comments are skipped; `export ` is allowed; a value may be
  `"…"` (with `\` escapes, may span lines), `'…'` or `` `…` ``; an unquoted value ends at
  ` #` and is trimmed. A repeated key keeps its first position; its last value counts.
- Output: `FILE: N keys, S set, E empty, W warnings`, then the warnings as `FILE:LINE:
  message`, then one row per key in file order: `KEY  SET (N chars)` or `KEY  EMPTY`.
- Warnings: ``missing `=` ``, ``no key before `=` ``, `invalid key name` (the key is not shown),
  `KEY: duplicate key, first on line N; the last value counts`, ``KEY: spaces around `=` ``,
  `KEY: unquoted value contains spaces`, `KEY: unclosed " quote` (the value is then the
  rest of its line), `KEY: text after the closing quote`, and `FILE: not valid UTF-8`.
- `--compare OTHER` (such as `.env.example`): `FILE vs OTHER: M matched, E empty, X
  missing, Y extra, W warnings`, the warnings of both files, then `KEY  MISSING` (in OTHER
  only, OTHER's order), `KEY  EMPTY` (in both, empty in FILE), `KEY  EXTRA` (in FILE only)
  and `KEY  SET (N chars)` (matched).
- Exit 0 with any keys or warnings; a missing file or a directory exits 2 (`FILE: path
  does not exist`). Pages like every command; `--json` reports `total` = rows listed.

### `bykit map [DIR] [--depth N]`

`--sizes` lists file sizes in bytes up to the selected depth, with counts for
deeper directories.

A compact overview of a repository in one call (DIR defaults to `.`, N to 3). It walks like
`find`: `.gitignore` and other ignore files apply (also outside Git), dot directories are
included and `.git` is skipped. Unreadable paths are left out and noted in the last line.
Output, all paths relative to DIR:
- `map: DIR · N files, M dirs`
- `types:` file counts by lowercase extension (`no ext` for none), top 8, then `K other`;
  `languages:` the same counts grouped by known language, top 8.
- `manifests:` one line each (up to 20, then `… +K more`) for `Cargo.toml` (name version,
  bins from `[[bin]]`, `src/main.rs` and `src/bin/*.rs`, `lib`, workspace members),
  `package.json` (name version, main, bin, script names, workspaces), `pyproject.toml`
  (`[project]` or `[tool.poetry]` name, version and scripts, build backend), `go.mod`
  (module, go version) and `Makefile` (explicit targets, no pattern rules or special targets).
  Other known build files (`Dockerfile`, `requirements.txt`, `pom.xml`, compose files, …)
  are listed by path only. A manifest that cannot be parsed or is over 1 MB shows
  `(unreadable)`. Up to 12 names per field, then `+K`.
- `entrypoints:` conventional entry files (`src/main.rs`, `src/lib.rs`, `src/bin/*.rs`,
  `main.go`, `__main__.py`, `index.ts`, …), up to 15.
- `tree (depth N):` each directory as `name/ N files` with its total below it. Down to N
  levels a directory also lists its own files by name when there are at most 8 (15 at the
  root), else their top 3 extensions (`; K here: .rs 20, …` when it also has
  subdirectories). At level N it shows only `, M dirs` below it. More than 12
  subdirectories keep the 12 largest; the rest fold into `… +K dirs, F files`.

Manifests and entry points count only up to N directories below DIR. A missing DIR or one
that is not a directory exits 2. Paged like other output (`--budget`, `--page`, `--all`,
`--json`).

## Task workflows and persistent reads

### `bykit daemon --stdio [--ready] [--idle-seconds N] [--memory-mib N]`

Release binaries include the `daemon` feature by default. Build with `--no-default-features`
to omit it. A worker runs only when requested. It opens no listener and serves
one client in its starting directory with its inherited environment.

With `--ready` the worker first writes one line, `{"ready":1}`. Without this
option it waits for the first request as before. The PowerShell client checks
this line before sending a request. A startup failure can use the CLI. If a
reply is lost after sending, the client reports failure and never replays it.

Send one UTF-8 JSON object per line, up to 64 KiB before the newline.
Wait for the full response line before sending the next request.

```json
{"args":["read","README.md","--lines","1:5"]}
```

The first argument must be `read`, `find`, `symbol`, `json`, `diff`, `sql`, `page` or `shot`.
`page` and `shot` need `--session`, and `page --flow` is not available. They work as in the
CLI, also on files (`shot --out`). The browser of a session stays when the worker ends.
SQL supports table listing, `--schema`, `--discover`, `--profile`, `--inspect` and read-only statements starting
with `SELECT`, `WITH` or `VALUES`. Each request opens a fresh connection and
passes the ordinary read-only checks. Use the CLI for `PRAGMA` and batch plans.
Use the ordinary CLI for writes, stdin data and stateful `read --changes`.
Each request reads files afresh. CLI governance and statistics settings apply.
Each reply carries the CLI exit `code`, `stdout` and `stderr`. Protocol errors
and unsupported variants return code 2 and `"rejected":true`.

The worker exits on EOF or after 600 idle seconds (range 1–3600). On Windows,
Linux and macOS it samples resident memory after releasing the response data.
If the sample exceeds 32 MiB (range 1–65536), it ends the reply with
`"recycle":true`, flushes it and exits successfully. Deliver that reply exactly
once. Start a fresh process for the next request. A request can temporarily
use more memory. A failed or unavailable sample skips this check.

The [PowerShell client](experiments/daemon/README.md) manages this lifecycle.
Managed PowerShell installs bind the worker to an absolute CLI path in the module's
`worker.json`. An explicit `BYKIT_DAEMON_BIN` takes precedence. Changed file stamps
on the executable or binding trigger a restart before the next eligible request.
The optional direct Git path applies only to the worker and respects `BYKIT_GIT`.

### `bykit context <TASK> [PATH ...] [-g GLOB] [--max-files N] [--max-tokens N] [--tokens] [--no-deps]`

Gathers compact, deterministically ranked code context for a non-empty task description in
one call, honoring `.gitignore`/`.ignore` and skipping binary files and files larger than
1 MiB. Ranks files using lexical signals, identifier splitting (`camelCase`, `PascalCase`,
`snake_case`, qualified `Owner::member`/`Owner.member`), path hints, rare-term weighting,
and Bykit's multi-language declaration scanner (not embeddings or LSP). Groups hits into
compact local snippets with explicit `path:line` / `path:start-end` locations and, unless
`--no-deps` is set, discovers direct local `imports` and in-scope `imported by` links for
top-ranked files (JS/TS with `tsconfig.json`/`jsconfig.json` aliases, Rust, Python, Go,
C/C++ local includes). `--max-files` is bounded `1..=200` (default 8; up to 200 with `--all`).
`--tokens` and `--max-tokens` (`1..=100000`, conflicts with `--all`) use an offline local
heuristic and are approximate. Standard `--budget`, `--page`, `--all`, and `--json` apply.
See `docs/context.md`.

### `bykit diagnose LOG [--root DIR]`

Connects failures in a saved test or build log (`LOG`, a regular file) to short local source
excerpts resolved against `--root DIR` (default `.`). Check `bykit diagnose --help` and
`docs/diagnose.md`.

### `bykit impact PATH [SCOPE ...]`, `bykit impact --symbol NAME [SCOPE ...]`, and `bykit check --affected`

`bykit impact` has two separate modes:
- Path mode (`bykit impact PATH [SCOPE ...] [--depth N] [--max-files N] [--imports] [-g GLOB]`):
  traces conservative transitive reverse dependencies (static local imports/`mod`/`use`/`#include`
  for JS/TS, Rust, Python, Go, and C/C++), Go same-package `*_test.go`, and conservative
  name-matched tests.
- Symbol mode (`bykit impact --symbol NAME [SCOPE ...] [-g GLOB] [--max-files N]`): a separate
  lexical mode (not a modifier on path-based dependency tracing) that reports declarations,
  likely call sites, and references for `NAME` within optional scope paths (not type-checked).

`bykit check --affected` (conflicts with `--changed`) expands git-changed files through
reverse dependencies and related tests before matching configured `paths` globs, whereas
`bykit check --changed` matches changed file paths directly against configured `paths` globs.
Check `bykit impact --help`, `bykit check --help`, and `docs/impact.md`.

### `bykit diff --semantic` and `bykit read FILE --changes`

`bykit diff --semantic` reports declarations added (`+`), removed (`-`), signature-changed
(`~`), or body-edited (`*`) across Git's diff using Bykit's outline rules plus a line diff
(conflicts with `--file`, `--conflicts`, `--status`, `--name-only`). `bykit read FILE --changes`
requires an initial `--changes` baseline read (which prints the whole file and saves a local
per-file, per-scope line-hash baseline), then prints only changed line hunks on subsequent
`--changes` reads (optional `--changes-scope NAME` and `--changes-reset`; plain `bykit read`
never reads or updates this state). Check `bykit diff --help`, `bykit read --help`, and
`docs/code-changes.md`.

### Additional `bykit page` tools (`--session NAME --annotate`, `--extract`, `--back` / `--forward`)

`bykit page --session NAME --annotate FILE.png` always requires `--session` and saves a
viewport PNG labeled with the session's compact control references (conflicts with `--a11y`,
`--changes`, `--evidence`, `--flow`). `bykit page URL --extract CSS` (or with `--session NAME`)
extracts one matched HTML `table`, `ul`, `ol`, or `dl` as structured JSON. `bykit page
--session NAME --back` and `--forward` step through tab history in action order (repeatable;
require `--session` and no URL; conflict with `--flow`). Check `bykit page --help` and
`docs/page-tools.md`.

## Agent instruction block (written by `bykit init`, used by hosts)

```
Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`. See `bykit edit -h` for patch examples.
Bykit first. Search with `bykit find -e PAT -- PATH` (-c counts matching lines). Read with `bykit read FILE`, `--outline` or `bykit read a.ts:40-90 b.ts:10-30`.
Orient with `map`, `symbol NAME`, `refs NAME`, `deps FILE`, `history FILE` or `diff`.
Start tests and builds with `bykit run -- CMD`. `bykit log` finds diagnostics in its saved `log:`.
Use `json` (`--has` for locale keys), `sql`, `http :PORT/path`, `env`, `shot`, `mv` (`--refs`) or `wait`.
Use `ask` only when the user says it is set up. See `bykit --help` for `batch`, `mcp` and other commands.
Narrow output or use `--page N`; pipes into `tail`, `head` or `grep` can hide the exit code. Use `--all` for complete output.
Read-only scripts only when no bykit command fits; name the gap.
```
