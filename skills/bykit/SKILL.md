---
name: bykit
description: Use when bykit is installed and a task needs code search, parts of large files, edits in several places, test or build runs, JSON or locale keys, long diffs, SQLite, web page checks, local HTTP API calls, screenshots, or waiting for a server, or when a bykit command fails.
---

# bykit

A CLI with short, exact output for coding agents. Examples and all options: `bykit COMMAND --help`.

| Task | Command |
|---|---|
| Overview of an unfamiliar repository | `bykit map` (`--depth 2`, or a subdirectory) |
| Search code | `bykit find PATTERN src --glob '!*.test.*'` (`-C 3`, `--files`, `--count`, `--max N` instead of a pipe into head) |
| Find an exact declaration | `bykit symbol NAME src --body` |
| Find a symbol's declarations and every use | `bykit refs NAME src` (`--glob '!*.test.*'`) |
| Run several read queries together | `bykit batch --file plan.json --json` |
| Trace direct imports and importers | `bykit deps FILE [ROOT]` (TS/JS with tsconfig aliases and `import()`, Rust, Python, Go) |
| Read a large file | `bykit read FILE --outline` (`--match PAT`, also accepts a directory), then `--symbol NAME`, `--at LINE` or `--lines 40:90` (rules for TS/JS, Rust, Python, Go, Java, C#, Kotlin, Swift, SQL, CSS/SCSS, Markdown) |
| Read several ranges at once | `bykit read a.ts:40-90 b.ts:10-30` (several files also with `--outline`) |
| Replace text everywhere | `bykit replace OLD NEW src` (preview), then add `--apply` (lists 10 files; `--apply --all` lists every one) |
| Replace text like `--name` | Options first, then `--`: `bykit replace --apply -- --old --new src` |
| Edit several places | `bykit edit` with a patch (below) |
| Run tests or builds | `bykit run -- npm test`; only some lines: `bykit run --grep 'error' --tail 20 -- npm test` (keeps the exit code) |
| Find saved diagnostics | `bykit log FILE` or `bykit log DIRECTORY --match PATTERN` |
| Run project checks | `bykit check lint test --keep-going` (names from `bykit.json`); only those touched by changed files: `bykit check --changed` |
| Review changes | `bykit diff` (by folder: `src/app/ main.rs +2 -1, new.rs A +3 -0`; no letter means modified), then `bykit diff --file src/app/main.rs` |
| Who changed a file or lines | `bykit history FILE` (`--lines 40:90`, `--blame`, `--limit 30`) |
| JSON, YAML, TOML | `bykit json FILE a.b`, `--set a.b=1`, `--delete 'Copy link' --delete 'It ends.'`, `--has KEY` |
| Change a value only if it is unchanged | `bykit json de.json --expect Save=Sichern --set Save=Speichern`; many files: `--set-each PLAN --expect-each OLD` |
| SQLite, CSV, JSONL (read-only) | `bykit sql app.db 'select …'`, `bykit sql events.jsonl 'select * from data limit 5'` |
| Page or screenshot | `bykit page URL --console` (`--a11y`, `--a11y-changes`, `--axe FILE`), `bykit shot URL --out a.png` |
| Capture UI evidence | `bykit page --session NAME --evidence evidence.png` |
| Call a local API | `bykit http :5173/api/items`, `bykit http POST :5173/api/items --json-body '{"a":1}' -H 'X-Key: v'` (loopback only; secrets redacted) |
| Serve read-only tools to an MCP client | `bykit mcp` (stdio) |
| Wait for a server, log or process | `bykit wait 5173`, `bykit wait app.log --match 'Listening on'`, `bykit wait pid:1234` (not `sleep`) |
| Move a file | `bykit mv OLD NEW --refs` |
| Check a `.env` file (never prints values) | `bykit env`, `bykit env .env --compare .env.example` |
| Reuse a page element | `bykit page URL --session NAME --a11y`, then `bykit page --session NAME --click-ref '@e1'` using a reference from the latest snapshot |

`bykit init --skill` installs this skill in a repository. Claude Code users can
opt into simple Bash rewrites with `bykit hook install` and undo them with
`bykit hook uninstall`. Add `--codex`, `--gemini`, `--opencode`, `--grok`, `--antigravity`
or `--all` for other agents; `bykit hook status` shows where the hook is installed.

PATTERN is a regular expression: `'a|b'` finds either, and `-F` searches for the exact text.

Run these commands without `| head`, `| tail` or `| grep`. The output is already short, and a
pipe hides the exit code. When `find` has more pages, page 1 starts with where the matches
are: narrow to one of those paths, or use `--page N` or `--all`.

For builds and tests, start with `bykit run -- CMD` or `bykit check NAME`.
A summary that leaves something out ends with a `log:` path. If you need more context, use
`bykit find PATTERN LOG -C 3` or `bykit read LOG --lines A:B` on that saved file.

For a server or other background command, use `bykit run --detach --name dev -- CMD`.
Omit `--name` for an automatic name. Check status with `bykit run --ps`, read saved
output with `bykit run --logs dev --tail 20`, and stop it with `bykit run --stop dev`
or the listed PID. Log reads support `--grep REGEX`, `--budget`, `--page`, and `--all`.

`batch` takes a JSON array or JSONL from stdin or `--file`. Example plan:
`[{"cmd":"read","path":"src/main.rs","outline":true},{"cmd":"find","pattern":"TODO","paths":["src"],"fixed":true}]`.
Supported commands are `read`, `symbol`, `json` and `find`. Invalid plans exit
2 before execution. Individual failures appear in order and yield exit 1.
Use `run --all` or `check --all` only when the task needs the complete output.

## MCP

MCP clients can launch `bykit mcp` from the project directory. Call
`tools/list` for the argument schemas of the read-only find, read, symbol,
JSON, SQL, diff, and log tools. Use focused paths or queries to keep results
within the character budget.

## Patches

```bash
bykit edit <<'EOF'
*** src/a.ts
 a whole unchanged line
-old line
+new line
*** src/b.ts
@@ old
text inside a line
@@ new
replacement
@@ end
*** create src/c.ts
the whole file
EOF
```

- Lines need a leading space, `-` or `+`, and must be complete. A line that is cut off does not match.
- For a part of a line, use `@@ old`, `@@ new` and `@@ end`. Put `@@ end` before the next `*** PATH`.
- The old text must occur exactly once. Add lines around it, or use `@@ old all` for every match.
- Nothing is written unless every edit applies. The error lists all the edits that failed: fix
  those and send the whole patch again.

## Common errors

| Error | Fix |
|---|---|
| `looked in DIR` | Wrong directory: use `cd`, or an absolute path |
| `goes on with "…"` | Copy the whole line from the file |
| `unexpected option "--x"` | For text: `bykit replace --apply -- --x --y src` |
| `path does not exist, not searched` | Only the other paths were searched: correct the path |
| `no root key has exactly this name` | Check the key: `bykit json FILE --keys` |
| `expected values differ; nothing written` | The file changed since you read it: read the listed keys again, then decide |
