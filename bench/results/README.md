# Benchmark results

Current:

- [runners-0.2.5.md](runners-0.2.5.md) (bykit 0.2.5): `run` against RTK and the plain tools for
  pytest, cargo test, tsc, ESLint and Vitest. Tokens and correctness only; times were left out
  because the machine was under load.
- [compare-rivals-0.2.4.md](compare-rivals-0.2.4.md) (bykit 0.2.4): bykit against RTK and
  agent-browser, real `pytest` / `cargo test` suites with the runner summaries, and
  `page --session` against agent-browser's daemon.
- [compare-final.md](compare-final.md) (bykit 0.2.3): bykit against the usual tools and scripts,
  speed and tokens (raw rows in `compare-final.json`). Not rerun for 0.2.4; only `run` (pytest,
  cargo), `port` on Windows and `page --session` changed, and those are measured in the file
  above or in README.
- [compare-rivals.md](compare-rivals.md) (bykit 0.2.3): the previous rivals run, before the
  runner summaries and sessions.

History, kept for the record. These describe problems that 0.2.3 fixes, so do not quote them as
current:

- [compare-baseline.md](compare-baseline.md), [compare.md](compare.md) (`compare.json`): bykit 0.2.2
  before the speed work. `replace`, `port` and `diff` were slow, and `run` hid failing test names.
- [compare-after.md](compare-after.md) (`compare-after.json`): after the first round of speed fixes,
  when `run` still dropped pytest's `E   TypeError:` lines.

All runs: one Windows 11 machine with 32 logical CPUs. Absolute times move between runs with
machine load, so compare rows within one file.
