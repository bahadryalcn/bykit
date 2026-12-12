# Bykit page flows

Put ordered actions in a JSON file and run them on one browser tab.

```json
[
  {"fill": "#query=maps"},
  {"select": "#sort=Newest"},
  {"hover": "#preview"},
  {"click": "#submit"},
  {"wait_for": "#results.ready"},
  {"wait_text": "Results ready"},
  {"expect": "text=Results ready"},
  {"expect": "selector=#results article"}
]
```

```sh
bykit page https://example.test/search --flow search.json --summary
bykit page --session demo --tab search --flow search.json --summary --interactive --changes
```

Use a URL for navigation, or omit it with `--session` to keep the selected tab on its current page. A flow uses a single invocation and shares its timeout across setup, actions, waits, and output. Use `--timeout` to change that budget.

## Step format

The file must contain a JSON array of 1 to 256 objects and fit within 1 MiB. Each object has exactly one action key and one string value. Duplicate keys, extra fields, unsupported actions, invalid value formats, and malformed CSS are rejected before action dispatch. A flow file cannot execute JavaScript.

- `click`, `real_click`, `hover`, and `wait_for` take CSS selectors. `wait_for` waits for a match in the main document.
- `fill` and `select` take `CSS=VALUE`. A blank value after `=` is valid. `select` matches the option value first, then its label.
- `click_role` takes `ROLE=NAME`. `press` takes a key such as `Enter` or `ArrowDown`.
- `click_ref` and `hover_ref` take a reference, such as `@3`. `fill_ref` and `select_ref` take `REF=VALUE`. Take an `--interactive` or `--a11y` snapshot in the same session and tab first. Run reference steps with `--session` and omit the URL. A stale reference fails at its step.
- `wait_text` waits for a case-sensitive substring of the main document body's `innerText`.
- `expect` checks once at its position. Use `text=TEXT` for the same substring test, `url=URL` for exact equality with the browser's `location.href`, or `selector=CSS` for an element match. Insert an explicit wait before an assertion when the page updates asynchronously.

Use `--expect` and `--wait-text` with ordinary command-line actions in argument order. They are repeatable. Put all ordered steps in the file when using `--flow`. The existing `--wait-for` flag still runs after the ordered steps.

```sh
bykit page https://example.test/search --click '#submit' --wait-text 'Results ready' --expect 'selector=#results' --summary
```

## Output and failure

`--summary` prints the page header and completed count, plus the main heading or form purpose when available, up to eight visible fields, four visible errors, and six important actions. It shows field labels and states without field values. Explicit sections such as `--text`, `--a11y`, `--a11y-changes`, and `--interactive --changes` still print. The MCP `summary` output uses the same page summary.

Flow output is capped at 32,768 characters before normal CLI paging. Entered fill and select values and their common escaped forms are masked in page content. Generated references and counts stay intact. A page can transform or display data in other ways.

A failed flow stops at the first failed step and reports its 1-based number, action type, and completed count when any steps finished. Error messages omit step values and raw browser errors. Already dispatched actions can still take effect. Bykit never replays a submitted action or runs later steps after failure.

Add `--evidence failure.png` to request a viewport PNG after a flow step fails. The file must be a new `.png` path. Bykit skips capture if the flow contains a fill, select, or printable key, or if the viewport check finds a password field, masked field, or embedded document. Capture is best effort and can fail if the browser is unavailable or a dialog blocks the tab. The result is reported alongside the original step error. Successful flows and invalid input produce no PNG. The PNG contains the page's rendered pixels, so use it on pages safe to capture.

The same capture rules apply when an inline `--expect` or `--wait-text` fails outside a flow. A successful ordinary `page --evidence` call still writes its screenshot and prints diagnostics.
