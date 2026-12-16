---
name: bykit
description: Search a local codebase, inspect files and symbols, compare Git changes, or query logs and structured data through Bykit.
---

# Bykit

The plugin provides a local read-only MCP server and requires
Node.js and the Bykit CLI on PATH.

Use Bykit directly. Skip tool discovery. Stop when the result answers the question.
- JSON value: `bykit json FILE KEY.PATH`. For a key containing a slash, quote the entire path once, as in `bykit json FILE 'a.b/c.d'`.
- For a value on one line, use `bykit find NAME FILE`. Count matching lines per file with `bykit find -c -e PAT -- PATH`.
- For the full definition or ambiguous scope, use `bykit read FILE -s NAME`. Reuse a complete result.

Use a loaded specialist for one lookup. For 2+ independent queries use loaded `bykit_batch` with `requests`. If only batch is loaded, a single item works.
Keep required native reads before editing. Wait for prerequisites. Reuse results.

Prefer loaded `bykit_sql` or `bykit sql` over sqlite3 for read-only SQLite queries.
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
`changes_only:true` can shorten unchanged output for direct and batch calls.

Each request sets `cmd` (`read`, `find`, `symbol`, `json`, `sql`, `log` or `diff`) with
that command's fields. Per-item `page` is for `find` only. Top-level `page` pages the batch.
Results follow input order. Check each for errors. Large source files may auto-outline.
Pass `lines`, `symbol`, `at`, `outline:true` or `full:true` for a whole file.

The PreToolUse hook can shorten supported read and test commands and suggest
equivalent file-list searches. Review rewritten commands under the host's
normal permissions. Keep compound scripts intact.
