# Browser sessions, persistent reads and task benchmarks

The [Sessions view](https://bykit.bycoda.codes/benchmarks.html#sessions) uses
[Windows release samples](../bench/results/current/windows/sessions.json).
`bench/refresh-windows.ps1` runs `session_results.py` on the same binary as the
search suite. It checks the version and binary digest and exports only named
timing samples. These comparisons stay outside the cross-tool token rankings.

- The browser task uses two blocks of six runs. Each standalone probe runs five times.
- The stdio fixture compares starting a new CLI process with starting a worker for
  one request (10 pairs), then compares new CLI processes with a running worker
  (20 pairs per task). The two phases have independent CLI measurements. The
  runner alternates order and compares stdout, stderr and exit codes byte for byte.
  It checks rewrites, deletion, rejection and forced recycling outside the timings.
  These numbers exclude the PowerShell client and its module import.

## Run locally

Run from the repository root with Python 3.9+, Git, and a Chromium-family browser. Use a release build for timing. The report identifies the executable by version and SHA-256, including when a development build shares its version with the published release.

```powershell
bykit run -- cargo build --release
bykit run -- python bench/feature_suite.py --bykit target/release/bykit.exe --out "$env:TEMP/bykit-feature-benchmarks.json"
bykit run -- python -m unittest discover -s bench -p test_feature_suite.py
```

On macOS and Linux, use `target/release/bykit` and give `--out` a local path. You can set `BYKIT_BROWSER` to an absolute browser executable path. Keep the machine idle when collecting timings. Use `--blocks 2` for 12 browser rounds, `--probe-repeats 5` for five samples per independent command, or `--only browser` and `--only probes` to run a single group.

Open the benchmark page from the local Astro site and choose the JSON under **Local feature benchmarks**. The tab reads only the selected file. Selecting another file replaces the report. A run with verification or cleanup failures still writes its report and exits with status 1. The CLI prints the report path.

## Browser comparison

Each arm advances the same locally served invoice through three ordered clicks. Every click is followed by a visible text assertion and a selector assertion for the selected control. The fixture only advances in sequence.

- **CLI** uses three calls against one retained browser. Each call returns the current heading after its two assertions.
- **Flow** submits the nine operations in one JSON file to a separate retained browser. It must report all nine completed steps and the same final heading.
- **Browser MCP** sends the same nine operations in one request to a persistent `bykit mcp --browser` process with its own retained browser. It must report the same completed steps and final heading.

Each arm runs one unmeasured warm-up. A fresh navigation resets the fixture before each measured task. Each six-round block runs all six arm orders once. Timings include command or request overhead and output generation. They exclude the loopback server setup, browser startup, navigation reset, file creation, MCP discovery, validation, and cleanup. The CLI duration sums the three calls, including their intermediate replies. The report includes individual sample outcomes and displays a browser comparison only when all rounds verify and browser sessions close cleanly.

## Command fixtures

Each probe has its own result check and reports its median only if every sample passes. No cross-command speed comparison is calculated.

- `context` ranks the TypeScript declaration first and returns its source.
- `diagnose fixture.log --root .` locates the JavaScript stack frame and shows its source line beside the failure.
- `impact src/billing.ts --json` identifies `tests/invoicing.test.ts` as the direct importing test and excludes the unrelated shipping test.
- `impact --symbol validateInvoiceTotal --json` identifies the declaration, exact test call, and separate import reference at their expected source lines.
- `diff --semantic` identifies an updated function signature and an added function.
- `diff --semantic --all` (`diff --semantic (24 files)`) runs in an isolated temporary Git repository with 24 modified TypeScript files (12 body-only edits, 12 signature edits, each containing an unchanged neighbor function) plus 4 unchanged neighbor files. Verification checks exact per-file classification, summary totals, and full non-truncated output, catching dropped, misassigned, or leaked neighbor entries.
- `read src/notes.ts --changes` primes an opt-in baseline, then returns the edited line while omitting distant unchanged lines. Only the second call is timed.
- `check --affected` writes a witness proving only the importing invoicing check ran. The test's filename differs from the changed billing source, so a same-name match cannot satisfy the probe.
- `page --extract '#items'` returns the exact ordered table structure, including headers, cell metadata, and caption. Timing includes a one-shot browser startup.
- `page --annotate annotation.png` uses a warm session. Verification checks the fresh viewport PNG and numbered control legend.
- `page --back` and `page --forward` use a warm session with known history. Only those calls are timed, with the destination verified after each.

The command probes target the development CLI contracts. An unrecognized command or flag is reported as unavailable. An unexpected output shape, failed assertion, timeout, or wrong side effect is a failure. Git work, browser profiles, the flow file, and generated evidence live in a temporary fixture directory.
