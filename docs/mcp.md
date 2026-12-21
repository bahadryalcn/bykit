# Bykit MCP guide

Start with the [eight tools and client configuration](../README.md#tools). Bykit runs locally over stdio with the file access of the account that launched it. A remote client running its own server sees the remote workspace. The examples below show tool arguments after connection.

## Try a lookup in this repository

Ask `bykit_symbol` for the entry point.

```json
{"name":"main","paths":["src/main.rs"],"body":true}
```

To check the project version and search for the entry point independently, call `bykit_batch` once.

```json
{
  "requests": [
    {"cmd":"json","file":"Cargo.toml","query":"package.version"},
    {"cmd":"find","pattern":"fn main","paths":["src/main.rs"],"literal":true}
  ]
}
```

The first item returns the crate version. The second returns the matching source line. A file read takes a single `path`. A search takes an array of `paths`.

## Choose a tool

Use native file tools for simple reads and edits. For a structured lookup, use
the matching tool if it is already loaded. For example,
`bykit_read` accepts `{"path":"src/main.rs","lines":"1:20"}` and `bykit_find` accepts
`count:true`. If only `bykit_batch` is loaded, send one item and skip the
extra tool discovery step. When tools are deferred, use the CLI directly.

Group independent lookups in one loaded `bykit_batch` to reduce round trips.
For example, read a known file and inspect the database schema in one call.
Without a loaded batch tool, issue independent reads and `bykit sql DB --schema`
in the same model turn. Wait for the schema before writing a dependent query.

```json
{"requests":[{"cmd":"read","path":"settings.json"},{"cmd":"sql","database":"ledger.db","schema":true}]}
```

## Inspect a dataset

If the query depends on unfamiliar SQLite status values, the CLI command
`bykit sql ledger.db --discover sales` shows columns and short labels from
up to 512 rows. Labels may be sensitive. A sample can miss rare values.
Keep the existing schema or profile request for value-free inspection.
When possible, compute related totals in one SELECT.

If you need column names, storage types or date formats, group the file
reads with `bykit sql ledger.db --profile sales` or replace the schema
request above with `{"cmd":"sql","database":"ledger.db","profile":true,"query":"sales"}`.
The report shows column names, nulls and observed types without cell values.
It marks a sample when the table exceeds 512 rows or 1 MiB of text and blobs.
A date shape such as `text(YYYY-MM-DD)` describes formatting only.
Check assumptions that affect the result in the aggregate query itself.

For exact type, null and distinct counts across the entire table, use
`bykit sql ledger.db --inspect sales` or pass
`{"database":"ledger.db","inspect":true,"query":"sales"}` to `bykit_sql`.
This scans one table and reports counts without printing cell values.
If you also need the definitions, use `bykit sql ledger.db --schema --inspect sales`
or set both MCP flags. Definitions can include literal defaults.
For totals, aggregate directly in SQL with `SUM`, `COUNT` and, when needed,
`GROUP BY`. This keeps matching rows out of the model's context. Bykit still
returns individual rows when the query requests them.
For a known schema, include any necessary checks alongside the calculation.
For example, `SELECT sum(amount), count(*) - count(amount) AS missing FROM sales`
returns a total and the number of missing amounts in one pass. Inspect specific
values separately when the answer depends on their meaning.

## Batch follow-ups

If a search determines which files to read, search first and group the reads
once you know their paths. For an entire file set `full:true` on that read.
Check each item for errors, even when the batch succeeds. Retry only the
affected items. To continue a paged batch, put `page` on the batch itself.
Only a `find` item can page its file list independently.

## Compare local calls

Run `python bench/mcp_routing.py target/release/bykit` after a release build
to compare single calls and batches on the same files. On Windows append `.exe`.
The benchmark measures local MCP latency and counts tokens in tool calls and
results. A batch can finish sooner while using more tokens for item headings.
An outline and a full file answer different questions. Compare token counts
only for equivalent results. The benchmark excludes model time, provider
prompts and billing.

## Paging

The default MCP server has no general character cap. Use `bykit mcp --budget 4000` to opt into
paging or set `budget` in your config. Clients can still limit tool output.
For a large source file, an unscoped read can return a declaration outline.
Two results that fit within 16,000 characters keep the same source bodies
as individual reads. Above that size, or above 12,000 characters for three
or more items, medium files can also return outlines. Explicit `full:true`
and line ranges always keep the requested view. List files with
`{"cmd":"find","pattern":"*","files":true,"glob":["*.ts"]}` or filename globs
such as `"*relation*"` with `"files":true`; large file lists page
deterministically (with directory breakdown, `page`, and `full:true`) without
hiding later batch items.
A repeated item in one batch
can refer back to its first result. Reuse a result locally for additional slices.
For a known function, use `bykit_symbol` with `body: true` or a `symbol` request
in `bykit_batch`. When rechecking a result still in context, set
`changes_only: true` on the direct MCP call or at the top level of a non-empty
batch. The server reruns the lookup and shortens unchanged results within
60 seconds on the same connection. A mixed recheck keeps changed items visible.
Omit the flag to get the full response again.

## Working directories

Bykit picks a working directory in this order.

1. An explicit `bykit mcp --cwd /absolute/path/to/project`.
2. The `BYKIT_CWD` environment variable.
3. A single valid workspace root supplied by the MCP client.
4. The launch directory, for clients without MCP roots support.

If the client reports several roots, an empty list or an invalid root, specify an absolute path or restart with `--cwd`. Bykit also stops relative queries while a roots request is pending, if it fails or if a root disappears. Absolute paths remain available. A working directory resolves relative paths and does not restrict access to other files.

## Server updates

Reconnect the MCP client after upgrading Bykit. Default installations keep the
current server running and print a one-time warning on `stderr` if the binary
changes. Set `BYKIT_NO_AUTO_REFRESH=1` to disable watching. For a pinned npx
installation, change the version in the client configuration before reconnecting.

For automatic refresh, pass `--refresh-manifest <ABS_PATH>` or set
`BYKIT_MCP_REFRESH_MANIFEST=<ABS_PATH>` to a trusted SHA-256 manifest outside
the binary directory and workspace. The server checks the binary against the
manifest before running an isolated `initialize` probe. A successful probe
allows a handoff between requests via `exec()` on macOS and Linux or a bounded
stdio relay on Windows. Processes running 0.4.25 or earlier need a reconnect.

### SQL execution time

An explicit query defaults to 30 seconds. Use `bykit sql ledger.db "SELECT count(*) FROM sales" --timeout 300`
or pass `{"database":"ledger.db","query":"SELECT count(*) FROM sales","timeout":300}`
to `bykit_sql`. In a batch, add `"cmd":"sql"` to that object. Each query has its own
clock. Set `timeout` to 0 to disable the execution deadline. SQLite lock waits still
stop after at most five seconds. The MCP client may enforce its own timeout.
