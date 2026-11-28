# Benchmark results

Current (bykit 0.2.3):

- [compare-final.md](compare-final.md): bykit against the usual tools and scripts, speed and tokens
  (raw rows in `compare-final.json`).
- [compare-rivals.md](compare-rivals.md): bykit against RTK and agent-browser, and real `pytest` /
  `cargo test` suites.

History, kept for the record. These describe problems that 0.2.3 fixes, so do not quote them as
current:

- [compare-baseline.md](compare-baseline.md), [compare.md](compare.md) (`compare.json`): bykit 0.2.2
  before the speed work. `replace`, `port` and `diff` were slow, and `run` hid failing test names.
- [compare-after.md](compare-after.md) (`compare-after.json`): after the first round of speed fixes,
  when `run` still dropped pytest's `E   TypeError:` lines.

All runs: one Windows 11 machine with 32 logical CPUs. Absolute times move between runs with
machine load, so compare rows within one file.
