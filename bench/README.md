# bykit token benchmark

```
python bench/run.py                       # fixtures only, prints markdown tables
python bench/run.py --bykit target/release/bykit.exe
python bench/run.py --corpus DIR --corpus-repo GIT_DIR   # optional real edits, read from outside the repo
python bench/usage.py --roots DIR [DIR ...] [--since YYYY-MM-DD]   # bykit vs inline python/node per ISO week
python bench/gen_fixtures.py              # regenerate bench/fixtures (synthetic only)
```

- Tokens: tiktoken `o200k_base` if installed, else chars/4 (labelled in the output).
- Edit arms: python heredoc, `bykit edit` plan, native Edit calls (simulated, exact-match; the real tool
  may normalise line endings), raw patch (`arms_patch.py`: per change the cheaper of minimal whole-line hunks and an `@@ old`/`@@ new`/`@@ end` fragment, run through `bykit edit`).
  Results are compared byte-for-byte with a reference result; CRLF/LF-only differences are the
  "EOL damage" column. The python arm's CRLF task uses the common text-mode read pattern.
- Read arms: grep (emulated, sorted), cat, python scripts vs `bykit find / json / sql`; coverage is the
  share of required facts present in the output.
- bykit runs use a temp `LOCALAPPDATA`/`XDG_STATE_HOME`.
- `--corpus DIR` expects `DIR/good.pkl` (list of dicts: `rev`, `rel`, `path`, `reps`, `body`) and blobs
  from `--corpus-repo` (or `BENCH_CORPUS_REPO`). The pickle is loaded with `pickle`: use only your own files.
  Python-script results on a corpus depend on the OS (default text-mode writes use CRLF on Windows).

## Speed and tokens against other tools

```
python bench/compare.py [--scale small|large|both] [--runs N] [--skip-browser] [--out FILE.md] [--json FILE.json]
python bench/compare_rivals.py --rtk PATH/rtk.exe --agent-browser PATH/agent-browser.exe \
    [--browser PATH/chrome.exe] [--scale small|large|both] [--runs N] [--out FILE.md]
```

- `compare.py`: bykit against `rg`, `grep`, `git grep`, `cat`, `sed`, `sqlite3`, `git diff`,
  PowerShell/netstat (Windows) or `lsof` (Unix), `python -` / `node -e` scripts and a Python
  Playwright script (`pip install playwright`; it drives the installed Edge, nothing is downloaded).
  `--skip-browser` leaves out `shot` and `page`.
- `compare_rivals.py`: bykit against RTK (Rust Token Killer) and Vercel agent-browser, plus real
  `pytest`, `cargo test`, `tsc`, ESLint and Vitest runs (each only when installed; Vitest from
  `PATH` or `$BENCH_VITEST`). RTK state goes to a temp dir (`RTK_DB_PATH` and friends), so a
  local RTK history is not touched; agent-browser gets a fresh session and temp profile per run.
  Both browser tools drive `--browser` (bykit through `BYKIT_BROWSER`).
- Every row has a correctness column (share of required facts, or byte-identical files). Token and
  time ratios compare with the first bykit arm whose answer is complete (marked `base`).
- Inputs are generated in a temp dir and removed afterwards. Port arms kill only listeners the
  script started. rg is taken from `PATH`, `$BENCH_RG`, or the newest rg bundled with VS Code or
  Cursor.
- Both scripts have only been run on Windows so far.
- Current results: [results/README.md](results/README.md).
