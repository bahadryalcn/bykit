# Bykit page tools

## Annotated screenshots

```sh
bykit page https://example.test/catalog --session demo
bykit page --session demo --interactive
bykit page --session demo --annotate catalog.png --all
bykit page --session demo --click-ref @3 --wait-for '#product'
```

Use the actual `@N` from the annotation output. The screenshot and printed control lines use the session's compact reference mapping. Existing compact references are retained for controls in the same document and scope. `--interactive=CSS` scopes the controls. Use the same `--tab NAME` for the annotation and subsequent actions if working in a named tab.

The PNG covers the current viewport at `--size WIDTHxHEIGHT`. Labels mark controls with visible, hit-testable bounds in the main document. Controls below the viewport, covered controls and controls inside other documents may be absent. When adjacent controls leave no room for all badges, the output counts the labels that could not be placed. The screenshot reflects the currently rendered page, including any text already visible in it.

Labels are drawn in the saved image. The annotation itself leaves scroll, focus and page content alone. The output must have a `.png` extension in an existing directory. An existing file is preserved, including when it appears during capture. The path follows Bykit's read-only and protected-path rules. `--annotate` requires `--session` and conflicts with `--a11y`, `--changes`, `--evidence` and `--flow`.

## Extracting tables and lists

```sh
bykit page https://example.test/catalog --extract '#products' --json --all
bykit page --session demo --wait-for '#tasks' --extract '#tasks' --json
```

Select exactly one HTML `table`, `ul`, `ol` or `dl` with CSS in the main document. Extraction happens after ordered actions and the final wait. With `--json`, the Bykit JSON envelope has a native `extract` object. Without `--json`, the JSON payload appears on the line after `--- extract ---`.

- Tables have `kind` equal to `"table"` and contain `caption`, `headers` and `rows`. Headers come from `thead`, or from leading rows made entirely of column headers when there is no visible `thead`. Both row arrays hold cells with `text`, `header`, `colSpan` and `rowSpan`. Spans retain their HTML values.
- Lists have `kind` equal to `"ul"` or `"ol"` and contain `items` with `text` and nested lists in `children`. Ordered lists include `start` and `reversed`. Items with an explicit number include `value`.
- Description lists have `kind` equal to `"dl"` and an `entries` array with `kind` equal to `"dt"` or `"dd"` and a `text` field.

Extraction reads text and structural metadata. It skips form fields, editable subtrees and hidden content. Text copied into ordinary page content can still appear. Nested tables, CSS-generated content, frames and shadow roots are outside the extraction scope. If the complete payload exceeds the output budget, use `--all`. A separate traversal and text limit applies even with `--all`.

## Session history

```sh
bykit page --session demo --tab work --back --wait-for '#catalog'
bykit page --session demo --tab work --forward --wait-for '#product'
bykit page --session demo --tab work --back --expect 'selector=#catalog' --click '#featured'
```

Each flag moves one entry in the selected tab's Chromium history. Flags can repeat and run in the order written alongside click and check actions. They require an existing session and conflict with a positional URL or `--flow`. A missing entry produces an error. A dismissed beforeunload dialog leaves the tab where it was and reports the refusal. Same-document traversal and restored documents are supported.

A history traversal attempt retires the saved reference snapshot. Take a new `--interactive`, `--a11y` or `--annotate` snapshot before using references on the destination. A request with no entry in that direction keeps the current references.

## Navigation readiness

Confirmed navigation waits for the new document's DOM. Same-page actions keep a bounded render wait. With an explicit `--wait-for`, Bykit skips creating the render world when the action has already started navigating. The final selector still gates output.

The browser integration tests use local fixtures and an isolated session. Run `bykit run -- cargo test --test page_tools` with `BYKIT_REQUIRE_BROWSER=1` to require Chromium. To measure warm two-link navigation, open a local three-page fixture into a session, then run two calls with `--click-ref`, a destination-specific `--wait-for` and `--interactive`. Count all three calls, including the initial snapshot, when comparing runs.
