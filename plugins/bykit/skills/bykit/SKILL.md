---
name: bykit
description: Search a local codebase, inspect files and symbols, compare Git changes, or query logs and structured data through Bykit.
---

# Bykit

Use the local read-only MCP server for repository inspection. The plugin requires
Node.js and the Bykit CLI on PATH.

For one lookup use the matching already-available tool (`bykit_read`, `bykit_find`,
`bykit_symbol`, `bykit_json`, `bykit_sql`, `bykit_log` or `bykit_diff`). If only
`bykit_batch` is loaded or exposed (`--batch-only`), use a 1-item batch without an
extra `ToolSearch` for a dedicated tool. If tools are deferred and neither is loaded
yet, search for both together in one `ToolSearch`. Group 2+ independent lookups (including known paths)
in one `bykit_batch`. Wait for prerequisite results before dependent calls (if a search
determines which files to read, search first and then group the relevant reads).
Pass explicit `lines`, `symbol`, `at` (or `outline:true`), or `full:true` when the whole
file is required, to avoid a retry after auto-outline on large source files.
To inspect a project and locate its entry point, send these arguments to `bykit_batch`.

```json
{"requests":[{"cmd":"read","path":"README.md","lines":"1:30"},{"cmd":"find","pattern":"fn main","paths":["src"]}]}
```

Each request sets `cmd` (`read`, `find`, `symbol`, `json`, `sql`, `log` or `diff`) with
that command's fields (per-item `page` is for `find` only; top-level `page` pages the batch).
Results follow input order. Check individual results for errors and request
another page when an excerpt is incomplete. For CSV and JSONL, use the table
named `data`. Keep native reads required for edits and keep edits in the host's native tools.

The PreToolUse hook can shorten supported read and test commands and suggest
equivalent file-list searches. Review rewritten commands under the host's
normal permissions. Keep compound scripts intact.
