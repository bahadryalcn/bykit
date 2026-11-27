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
