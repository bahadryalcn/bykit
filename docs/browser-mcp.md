# Browser MCP tool (`bykit mcp --browser`)

`bykit mcp` serves read-only tools. `bykit mcp --browser` adds one more, `bykit_page`,
which drives a headless Chromium-family browser in the server process, the same code as
`bykit page --session`, but without starting a `bykit` subprocess per call. The
browser stays open between calls, so a call after the first one does not load the page
again.

It is opt-in. Without `--browser` the tool list is unchanged. `--browser` cannot be
combined with `--batch-only`, which stays the strict read-only setup.

## Client setup

Claude Code, Cursor and other clients with an `mcpServers` file:

```json
{
  "mcpServers": {
    "bykit-browser": {
      "command": "bykit",
      "args": ["mcp", "--browser", "--cwd", "."]
    }
  }
}
```

Codex (`~/.codex/config.toml`):

```toml
[mcp_servers.bykit-browser]
command = "bykit"
args = ["mcp", "--browser"]
```

A separate server entry keeps the read-only `bykit` entry as it is. `bykit setup` writes
only the read-only entry. `bykit doctor` checks the entry named `bykit`. It accepts
`--browser` there, but reports `invalid_args` for `--browser` with `--batch-only`, or for
any flag given twice.

Check it by hand:

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bykit_page","arguments":{"url":"http://127.0.0.1:5173/","output":"summary"}}}' \
  | bykit mcp --browser
```

The same browser path as `bykit page` is used; set `BYKIT_BROWSER` to choose one.

## Arguments

| Field | Meaning |
| --- | --- |
| `session` | Name, 1-16 of `A-Z a-z 0-9 _ -`. Default `default`. At most 4 open at once. |
| `url` | An `http://` or `https://` page to open. Leave it out to stay on the current page. |
| `actions` | Ordered steps, each an object with one string, at most 32. |
| `output` | `changes` (default), `interactive`, `summary` or `text`. |
| `scope` | A CSS selector that limits `changes`, `interactive` and `text` output. |
| `wait_for` | A CSS selector to wait for after the actions. |
| `wait_ms` | Extra milliseconds to wait before reading, 0 to 10000. |
| `console` | Add console messages, exceptions and failed loads. |
| `timeout` | Seconds for the whole call, 1 to 60. Default 20. |
| `close` | End the session. Takes only `session` and `timeout`. |

Steps use the same names as `bykit page --flow`: `click`, `fill` (`CSS=TEXT`), `select`
(`CSS=VALUE`), `press`, `hover`, `real_click`, `click_role` (`role=Name`), `click_ref`,
`fill_ref` (`@N=TEXT`), `select_ref`, `hover_ref`, `wait_for` (CSS), `wait_text` and
`expect` (`text=TEXT`, `url=URL` or `selector=CSS`). Action steps wait for their element. A failing
`expect` ends the call with an error that says which step failed. The `*_ref` steps act
on refs of the page that is open, so they cannot be combined with `url`.

Outputs:

- `changes`: the first call lists the interactive controls with `@N` refs
  (`(full snapshot)`). Later calls in the same session list only the controls that were
  added (`+`), changed (`~`) or removed (`-`). Loading a new page starts over.
- `interactive`: always the full list with refs.
- `summary`: the header line and how many steps completed.
- `text`: the visible text of the page or of `scope`.

## Examples

Open a page, scoped to the form:

```json
{"url": "http://127.0.0.1:5173/login", "scope": "form"}
```

Fill and send it in the same browser, then check the result:

```json
{
  "actions": [
    {"fill": "#email=dev@example.test"},
    {"fill_ref": "@3=correct horse"},
    {"click": "button[type=submit]"},
    {"wait_text": "Welcome"},
    {"expect": "url=http://127.0.0.1:5173/home"}
  ],
  "output": "summary"
}
```

Read one region as text:

```json
{"output": "text", "scope": "#orders"}
```

A second, independent browser, then closing both:

```json
{"session": "admin", "url": "http://127.0.0.1:5173/admin"}
{"session": "admin", "close": true}
{"close": true}
```

## Failure paths

Each failure is a tool result with `isError: true`. The server keeps running.

| Call | Result |
| --- | --- |
| `{"url": "file:///etc/hosts"}` | `url: expected an http(s) URL` |
| `{"actions": [{"eval": "…"}]}` | `actions[0]: eval is not available in bykit_page` |
| `{"actions": [{"click": "#a", "fill": "#b=c"}]}` | `Invalid argument: actions` |
| `{"url": "…", "actions": [{"click_ref": "@4"}]}` | `*_ref steps use @refs of the current page: leave out url, or use CSS steps`; nothing is loaded |
| `{"actions": [{"click": "#a"}]}` on a new session | `session default has no page yet: give a url` |
| `{"page": 2}` | `Unknown argument: page` |
| `{"session": "a", …}` with 4 others open | `at most 4 browser sessions: close one first` |
| `{"actions": [{"expect": "text=Paid"}]}` when the text never appears | the step, `assertion failed`, and how many steps completed |
| A step that runs past `timeout` | `timed out …` |
| No browser installed | `no Chromium-family browser found …` |

Steps that completed before a failure are not undone. Check the page with `output`
before you repeat them.

## Isolation and lifetime

- Sessions are stored as `page --session mcp-<RANDOM>-<NAME>`. Each server picks 11
  random characters, about 55 bits, at start, and a different prefix if a session in
  the state directory already starts with it. So a server never uses a session that was
  started on the command line, by another server or by an earlier server that had the
  same process id. Output and errors show only `NAME`.
- When the client closes the server's stdin, the server closes every session it opened.
  If the server is killed, each browser closes after 15 idle minutes
  (`BYKIT_SESSION_IDLE`), like any `page --session`.
- Calls run one at a time. A call holds its session lock for at most `timeout` seconds.

## Limits

- No script evaluation, `--eval`, `--axe`, `--evidence`, `--html` or network log. No
  `file:`, `data:`, `javascript:` or other non-web URLs, also not in navigation steps.
- The URL in the header line loses its login, query values and fragment. Errors pass
  through the `--network` redaction, and the flow output leaves out entered values. Page text and console messages are shown as the page has them.
- Results have no default character cap. Set `--budget` or configure `budget` to limit them. Output is never
  paged, because a second page would run the actions again. A longer result keeps whole
  lines and ends with `(+N more lines; narrow with scope or output)`.
- One tab per session, viewport 1280×900, the browser's default theme, dialogs dismissed.
- No file uploads, downloads or screenshots.
