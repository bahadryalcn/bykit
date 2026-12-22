---
name: bykit
description: Compact CLI for code search, symbol/range reads, exact patches, test runs, JSON/YAML/TOML, Git diff/history, SQLite, local HTTP, and browser checks.
---

# bykit

Compact, paged CLI for coding agents. Quick card: `bykit CMD -h`. Full flags: `bykit CMD --help`.

## Start here
Use Bykit directly. Skip tool discovery. Stop when the result answers the question.
- Unknown JSON schema: `bykit json FILE` reads all; omit the key, never use `/` for root. JSON value: `bykit json FILE KEY.PATH`. For a key containing a slash, quote the entire path once, as in `bykit json FILE 'a.b/c.d'`.
- Combine related totals in one `bykit sql DB "SELECT ..."` or loaded `bykit_sql` call. For unknown SQLite columns and labels, `bykit sql DB --discover [TABLE]` includes sampled values. Use `--schema` for definitions only.
- Use `bykit log LOGFILE` for grouped errors, `--all` for individual hits or `--match REGEX` for a pattern.
- Review tracked changes with `bykit diff --tree`. Add `--staged` for the index. Use `--name-only` instead of `--tree` for flat paths.
- For one line, use `bykit find NAME FILE`. Count matching lines per file with `bykit find -c -e PAT -- PATH`. For separate file, line and match totals, combine patterns in one call with `bykit find -c -e P -e Q -- PATH`. Pass directories as paths. Use `-t js` for the JavaScript file type or `-g '*.js'` for that exact suffix. Check the scan summary before repeating a count.
- To list the project files, use `bykit inspect .`.
- When file paths are known, read them together with `bykit read A B`; a quoted pattern takes many: `bykit read 'src/*/api.js'`. For specific lines use `bykit read A:10-28 B:1-12`.
- Use `bykit inspect NAME PATH` for a definition and callers. For JS/TS traces with local helpers and numeric JSON settings, use `bykit inspect NAME -d PATH` with the needed directories in scope. Reuse complete results.
- Use `bykit read FILE -s NAME` only for a known symbol. If the name is unknown, read the file or its outline.

Use a loaded specialist for one lookup. For 2+ independent queries use loaded `bykit_batch` with `requests`. If only batch is loaded, a single item works.
Wait for prerequisites. Reuse results.

When you need a table profile, group it with independent file reads in one `bykit_batch` call.

```json
{"requests":[{"cmd":"read","path":"src/main.rs","lines":"1:20"},{"cmd":"sql","database":"app data.db","profile":true,"query":"orders"}]}
```

If an MCP tool needs a lookup, run independent CLI commands in parallel,
such as `bykit read 'src/main.rs' --lines 1:20` and `bykit sql 'app data.db' --profile orders`.
If the CLI is unavailable, use native tools.

For totals, query known columns directly. Use GROUP BY for per-group totals.
Include needed checks in the same query. For integer amounts and YYYY-MM-DD
dates, this flags unexpected storage types and date lengths alongside the sum.

```sql
SELECT SUM(amount), COUNT(*) FILTER (WHERE typeof(amount) <> 'integer'
  OR booked IS NULL OR length(booked) <> 10) AS anomalies FROM orders
```

Check anomalies before trusting the total. Fetch detail rows only when requested
or needed to resolve ambiguity. Quote paths and SQL separately.
For group and grand totals together, use a window over the grouped sums.
In PowerShell, quote the query once and use SQL single quotes for text values.

```powershell
bykit sql 'app data.db' "SELECT region, SUM(amount), SUM(SUM(amount)) OVER () FROM orders WHERE status = 'open' GROUP BY region"
```

For independent SQL checks that need separate results, pipe one JSON array of
`{"cmd":"sql","database":"app data.db","query":"SELECT ..."}` entries to
`bykit batch`. Keep one read-only statement per entry.

When types or date shapes matter, combine independent reads with
`bykit sql 'app data.db' --profile orders` or
`{"cmd":"sql","database":"app data.db","profile":true,"query":"orders"}` in a batch.
The profile includes column names. A sample covers only a prefix. Put checks
that affect correctness in the aggregate query. Skip profiling known inputs.

For definitions alone, use `--schema` or `schema:true`. Inspection scans the table.
When you need storage types, nulls and distinct counts without sampling raw rows, use
`bykit sql 'app data.db' --inspect orders` or loaded `bykit_sql` with
`{"database":"app data.db","inspect":true,"query":"orders"}`.
Omit the table name for a single table. CSV and JSONL use `data`.
If both are needed, use `--schema --inspect orders` or set both flags in one MCP request.

On an identical MCP request within 60s on the same connection, optional top-level
`changes_only:true` can return unchanged notices or small edits to prior read output.
Use it only if you still have that output. Omit it for a fresh full response.

- Batch items set `cmd` plus that command's fields. Per-item `page` is for `find` only. Top-level `page` pages the batch.
- Large source files may auto-outline. Pass `lines`, `symbol`, `at`, `outline:true` or `full:true` for a whole file.
- Use `bykit run -- <command>` for test/build output compression: `npm test`, `pnpm test`, `yarn test`, `vitest run`, `playwright test`, `cargo test`, `pytest`, or your build command. Known formats get compact summaries; unknown output uses generic error selection. Real exit code and full saved log remain available.
- Use `map`, `find`, `symbol`, `refs`, `json`, `sql` and `diff` for focused structural reads and searches.
- When the harness has native Edit/Write/checkpoint tools, keep using them. `bykit edit` is optional regardless of file count.
- `bykit mcp` stays read-only by default (opt in with `bykit mcp --browser` for `bykit_page`). Shell-first harnesses can use CLI commands directly.

## Commands
- **Map & search:** `bykit map [--depth 2]` · `bykit find PAT [PATH] [-F] [-C 3] [-g '*.ts'] [--files|--count|--max N]`. Alias `bykit rg -c PAT PATH` counts matching lines per file without external ripgrep.
- **Symbols & deps:** `bykit symbol NAME [PATH] [--body]` · `bykit refs NAME [PATH] [-g '!*.test.*']` · `bykit deps FILE [ROOT]`
- **Read:** `bykit read FILE --outline` · `--symbol NAME` (prefers type over `impl`; use `NAME#2` for `impl`) · `--at LINE` · `--lines A:B` · multi-range `bykit read a.ts:40-90 b.ts:10-30`
- **Edit & move:** `bykit edit <<'EOF'` (patch below) · `bykit replace OLD NEW PATH [--regex] [--apply]` (use `--` before `-flags`) · `bykit mv OLD NEW --refs`
- **Run & logs:** `bykit run -- CMD` (errors first + `log:` path + real exit code; supports `--grep`, `--head N`, `--tail N`, `--detach --name NAME`, `--ps`, `--logs NAME`, `--stop NAME`) · `bykit log FILE [--match PAT | --query 'TERMS']` · `bykit check [NAME...] [--changed] [--keep-going]`
- **Git:** `bykit diff [--file PATH]` · `bykit history [FILE] [--lines A:B] [--blame] [--limit N]`
- **Data & env:** `bykit json FILE [KEY] [--keys|--has KEY|--set k=v|--delete KEY|--expect k=v|--missing-in F]` (JSON/YAML/TOML) · `bykit sql DB ['SELECT ...']` (SQLite/CSV/JSONL) · `bykit env [FILE] [--compare .env.example]`
- **Web & local:** `bykit page URL [--console|--a11y|--session S]` · `bykit shot URL --out a.png` · `bykit http [METHOD] :5173/path [--json-body '{}']` · `bykit serve DIR` · `bykit wait 5173|URL|FILE|pid:N` · `bykit port 5173 [--kill]`
- **Batch & MCP:** `bykit batch --file plan.json --json` (`read`, `symbol`, `json`, `find`, `sql`, `log`) · `bykit mcp`

## Task workflows
- **Repeated reads** — `bykit daemon --stdio` handles one JSON line at a time. Use the PowerShell client for automatic process recycling (`experiments/daemon/README.md`).
- **Context & impact:** `bykit context 'TASK' [PATH...] [-g GLOB] [--max-files N] [--max-tokens N] [--tokens] [--no-deps]` (`docs/context.md`) · `bykit impact PATH [SCOPE...]` (reverse deps) · `bykit impact --symbol NAME [SCOPE...]` (separate lexical symbol mode) · `bykit check --affected` (dependency-impacted checks vs `--changed` path globs; `docs/impact.md`)
- **Changes & diagnosis:** `bykit diff --semantic` (declaration-level diff) · `bykit read FILE --changes` (first `--changes` read saves baseline; later reads print changed hunks; optional `--changes-scope`/`--changes-reset`; `docs/code-changes.md`) · `bykit diagnose LOG --root DIR` (`docs/diagnose.md`)
- **Browser flows & tools:** `bykit page --session S`: `--interactive[=CSS]`, `--changes`, `--click-ref`/`--hover-ref`/`--fill-ref`/`--select-ref`, `--flow FILE.json`, `--wait-text TEXT`, `--expect CONDITION`, `--summary` (`docs/page-flow.md`), plus `bykit page --session S --annotate FILE.png`, `bykit page URL --extract CSS`, `bykit page --session S --back` / `--forward` (`docs/page-tools.md`)
- **Browser MCP (opt-in):** `bykit mcp --browser` exposes `bykit_page` (isolated `http(s)`-only headless sessions; conflicts with `--batch-only`; `docs/browser-mcp.md`)

## Rules
- Never pipe into `| head`, `| tail`, or `| grep`: output is already budgeted and pipes hide exit codes. Narrow the query or use `--page N` (use `--all` only when full output is required).
- When `bykit run` or `bykit check` truncates, inspect the printed `log:` path with `bykit log`, `bykit find PAT LOG -C 3`, or `bykit read LOG --lines A:B`.
- `bykit init --skill` installs this skill; `bykit hook install [--codex|--gemini|--opencode|--grok|--antigravity|--all]` enables Bash rewrites.
- Hosts can capture `bykit hook print --agent codex` (or `claude`, `gemini`, `grok`, `antigravity`) as settings JSON and merge it into supported launch-time settings. `--agent opencode` emits JavaScript plugin source for the host to load. This prints the same fragment as install, writes no files, and does not itself enable a harness hook API.

## Patch format (`bykit edit`)
```bash
bykit edit <<'EOF'
*** src/a.ts
 unchanged whole line
-old whole line
+new whole line
*** src/b.ts
@@ old
mid-line text
@@ new
replacement
@@ end
*** create src/c.ts
file content
EOF
```
Context/`-`/`+` lines must be complete whole lines; old text must match once (or `@@ old all`). Atomic: nothing writes unless every hunk matches.
