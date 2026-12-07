---
name: bykit
description: Compact CLI for code search, symbol/range reads, exact patches, test runs, JSON/YAML/TOML, Git diff/history, SQLite, local HTTP, and browser checks.
---

# bykit

Compact, paged CLI for coding agents. Quick card: `bykit CMD -h`. Full flags: `bykit CMD --help`.

## Commands
- **Map & search:** `bykit map [--depth 2]` · `bykit find PAT [PATH] [-F] [-C 3] [-g '*.ts'] [--files|--count|--max N]`
- **Symbols & deps:** `bykit symbol NAME [PATH] [--body]` · `bykit refs NAME [PATH] [-g '!*.test.*']` · `bykit deps FILE [ROOT]`
- **Read:** `bykit read FILE --outline` · `--symbol NAME` (prefers type over `impl`; use `NAME#2` for `impl`) · `--at LINE` · `--lines A:B` · multi-range `bykit read a.ts:40-90 b.ts:10-30`
- **Edit & move:** `bykit edit <<'EOF'` (patch below) · `bykit replace OLD NEW PATH [--regex] [--apply]` (use `--` before `-flags`) · `bykit mv OLD NEW --refs`
- **Run & logs:** `bykit run -- CMD` (errors first + `log:` path + real exit code; supports `--grep`, `--head N`, `--tail N`, `--detach --name NAME`, `--ps`, `--logs NAME`, `--stop NAME`) · `bykit log FILE [--match PAT]` · `bykit check [NAME...] [--changed] [--keep-going]`
- **Git:** `bykit diff [--file PATH]` · `bykit history [FILE] [--lines A:B] [--blame] [--limit N]`
- **Data & env:** `bykit json FILE [KEY] [--keys|--has KEY|--set k=v|--delete KEY|--expect k=v|--missing-in F]` (JSON/YAML/TOML) · `bykit sql DB ['SELECT ...']` (SQLite/CSV/JSONL) · `bykit env [FILE] [--compare .env.example]`
- **Web & local:** `bykit page URL [--console|--a11y|--session S]` · `bykit shot URL --out a.png` · `bykit http [METHOD] :5173/path [--json-body '{}']` · `bykit serve DIR` · `bykit wait 5173|URL|FILE|pid:N` · `bykit port 5173 [--kill]`
- **Batch & MCP:** `bykit batch --file plan.json --json` (`read`, `symbol`, `json`, `find`) · `bykit mcp`

## Rules
- Never pipe into `| head`, `| tail`, or `| grep`: output is already budgeted and pipes hide exit codes. Narrow the query or use `--page N` (use `--all` only when full output is required).
- When `bykit run` or `bykit check` truncates, inspect the printed `log:` path with `bykit log`, `bykit find PAT LOG -C 3`, or `bykit read LOG --lines A:B`.
- `bykit init --skill` installs this skill; `bykit hook install [--codex|--gemini|--opencode|--grok|--antigravity|--all]` enables Bash rewrites.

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
