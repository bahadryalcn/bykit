# Bykit 0.4.35 candidate, 24 December 2026

The [stable preflight](preflight.json) failed against v0.4.34. Of 391 cases, 296
exceeded a limit between the two reports, in 703 measurements. Side-by-side runs
cleared 523 of them. 180 stay open in 95 cases: 58 median times, 58 p90 and 3 p95
times, 48 CPU times, 10 token counts and 3 peak memory values. No case lost
correctness, coverage or samples. The Windows executable has SHA-256
`c40f967f0d4d26616a6bad4d9eca715b7c1c9b6ca8c55bd0d6544da352918c39`. The
[Linux and macOS jobs](https://github.com/bahadryalcn/bykit/actions/runs/51582892367)
measured commit `39cd9e3`, which has the same runtime sources as `174af13`.

The Linux runner was slow that day. 103 of 105 Bykit medians and 177 of 183
medians of other tools rose more than 10% against the 0.4.34 report. On Windows
it was 53 of 107 and 91 of 183, on macOS 3 of 99 and 4 of 171.

## Side-by-side runs

Each run holds the 0.4.35 build and the published 0.4.32, 0.4.33 and 0.4.34
executables, which set the targets. The [files](../../../paired/v0.4.35) keep every
observation. Command suites changed the executable at every call. Fixtures, the
log summary and sessions changed it between blocks.

| Platform | Measured twice | Not measured |
| --- | --- | --- |
| Windows x64 | all suites | single steps of a warm browser session, process startup |
| Linux x64 | usual tools, bgrep and tokf suites | agent tools, memory of usual tools |
| macOS arm64 | bgrep suite | usual tools, agent tools |

The GitHub run was stopped before its other parts finished. A slow command ended
before the 100 calls per executable that a p90 needs, so 25 p90 values stay open
although the medians did not exceed the limit. 2 p95 values of slow fixtures had
60 calls.

## Over the limit in both Windows runs

Eight measurements exceeded a limit twice. No slowdown was found behind them.

- **CPU time of six commands** (`find --all`, `read --symbol`, `read --outline` and
  three `diff` calls). Elapsed time was equal. Windows counts CPU time in steps of
  about 16 ms, so a short command gets 0, 16 or 31 ms. A control run of 250
  rounds in random order on a generated project added identical copies of two
  executables:

  | Executable | `diff -f` CPU | `diff -f` cycles | `read -s` CPU | `read -s` cycles |
  | --- | ---: | ---: | ---: | ---: |
  | 0.4.32 | 35.5 ± 2.8 ms | 45.3 M | 5.9 ± 0.6 ms | 29.7 M |
  | 0.4.33 | 39.7 ± 3.1 ms | 45.1 M | 5.8 ± 0.5 ms | 30.6 M |
  | 0.4.34 | 37.5 ± 2.9 ms | 45.2 M | 6.8 ± 0.6 ms | 30.0 M |
  | 0.4.34, copy | 39.6 ± 2.9 ms | 45.1 M | 5.8 ± 0.5 ms | 30.5 M |
  | 0.4.35 | 35.7 ± 2.6 ms | 45.1 M | 6.9 ± 0.6 ms | 30.8 M |
  | 0.4.35, copy | 41.9 ± 3.5 ms | 45.2 M | 6.4 ± 0.6 ms | 30.7 M |

  CPU is the mean with its standard error and includes child processes. Cycles are
  the median of the Bykit process alone. `find` was not in the control run. On
  Linux all six commands used no more CPU time than in the earlier versions.
- **p95 of a multi-file `read`.** About one fixture call in twenty stalled for 280 ms
  with every version, so the p95 falls on either side of the stall. The medians were
  8.4 to 9.4 ms.
- **Peak memory of a network trace.** Chrome's process tree sets it. Its peaks sit
  around 43, 78 and 100 MB with every version. The page code did not change after
  0.4.34, and 0.4.32 and 0.4.33 had the higher median in both runs.

## Peak memory of `diff` and `find` on Linux

0.4.35 used 0.1 to 0.6 MB more than the earlier executables in both runs, 3 to 9%
against 0.4.32. The measured build was linked on the runner, and the published
ones are linked for glibc 2.28 with zig. How much of the difference comes from that
is not known. The workflow now measures the same kind of build that is published.

```sh
python bench/release_data.py --check
python bench/release_guard.py --preflight --tag v0.4.35 --previous-tag v0.4.34 --previous target/bykit-v0.4.34-benchmarks.json --output target/preflight.json
```
