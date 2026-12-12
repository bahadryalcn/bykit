---
name: bykit
description: Search a local codebase, inspect files and symbols, compare Git changes, or query logs and structured data through Bykit.
---

# Bykit

Use the local read-only MCP server for repository inspection. The plugin requires
Node.js and the Bykit CLI on PATH. If tools are deferred, search for `bykit_batch`.

Group independent requests into one call. For example, to inspect a project and
locate its entry point, send these arguments to `bykit_batch`.

```json
{"requests":[{"cmd":"read","path":"README.md","lines":"1:30"},{"cmd":"find","pattern":"fn main","paths":["src"]}]}
```

Each request uses one of `read`, `find`, `symbol`, `json`, `sql`, `log` or `diff`.
Results follow input order. Check individual results for errors and request
another page when an excerpt is incomplete. For CSV and JSONL, use the table
named `data`. Keep edits in the host's native tools.

The PreToolUse hook can shorten supported read and test commands and suggest
equivalent file-list searches. Review rewritten commands under the host's
normal permissions. Keep compound scripts intact.
