---
name: bykit
description: Compact CLI for code search, symbol/range reads, exact patches, test runs, JSON/YAML/TOML, Git diff/history, SQLite, local HTTP, and browser checks.
---

# bykit

Compact, paged CLI for coding agents. Quick card: `bykit CMD -h`. Full flags: `bykit CMD --help`.

## Start here
- For one lookup use the matching already-available Bykit tool (`bykit_read`, `bykit_find`, `bykit_symbol`, `bykit_json`, `bykit_sql`, `bykit_log` or `bykit_diff`). If only `bykit_batch` is loaded or exposed (including `--batch-only`), use a 1-item batch without an extra `ToolSearch` for a dedicated tool. If both are deferred, discover the matching tool and `bykit_batch` together in one search.
- Group 2+ independent lookups (including already-known paths) in one `bykit_batch`. Wait for prerequisite results before dependent calls (if a search determines which files to read, search first and then group the relevant reads). Batch items set `cmd` plus that command's fields (per-item `page` is for `find` only; top-level `page` pages the batch).
- Pass explicit `lines`, `symbol`, `at` (or `outline:true`), or `full:true` when a file is needed whole, to avoid a retry after auto-outline on large source files. Keep native reads required for edits. If MCP is unavailable, use the CLI or native tools.
- Use `bykit run -- <command>` for test/build output compression: `npm test`, `pnpm test`, `yarn test`, `vitest run`, `playwright test`, `cargo test`, `pytest`, or your build command. Known formats get compact summaries; unknown output uses generic error selection. Real exit code and full saved log remain available.
- Use `map`, `find`, `symbol`, `refs`, `json`, `sql` and `diff` for focused structural reads and searches.
- When the harness has native Edit/Write/checkpoint tools, keep using them. `bykit edit` is optional regardless of file count.
- `bykit mcp` stays read-only by default (opt in with `bykit mcp --browser` for `bykit_page`). Shell-first harnesses can use CLI commands directly.

## Commands
- **Map & search:** `bykit map [--depth 2]` · `bykit find PAT [PATH] [-F] [-C 3] [-g '*.ts'] [--files|--count|--max N]`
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
