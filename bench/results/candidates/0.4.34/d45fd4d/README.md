# Bykit 0.4.34 candidate, 23 December 2026

The [stable preflight](preflight.json) failed against v0.4.33. Of 391 cases,
253 exceeded at least one limit, in 493 measurements: 206 median times, 124 CPU
times, 114 p90 or p95 times, 30 peak memory values and 19 token counts. The
token counts rose by one to four. No case lost correctness, coverage or samples.
The Windows executable has SHA-256
`2ade8d72d7637e792b7850c7bd5c38f6860cf40ecdf230934ead83674efbd08d`. The
[Linux and macOS jobs](https://github.com/bahadryalcn/bykit/actions/runs/51190365931)
measured commit `d45fd4d`.

## Side-by-side runs

Each host ran the published 0.4.33 executable and the 0.4.34 build in three
alternating pairs over 34 CLI/MCP fixtures. Every platform ran twice.

| Platform | Run | Cases over limit | Median time over limit | p95 time over limit |
| --- | --- | ---: | ---: | ---: |
| Linux x64 | [1](paired-linux-1.json) | 0 | 0 | 0 |
| Linux x64 | [2](paired-linux-2.json) | 0 | 0 | 0 |
| macOS arm64 | [1](paired-macos-1.json) | 8 | 5 | 5 |
| macOS arm64 | [2](paired-macos-2.json) | 2 | 0 | 2 |
| Windows x64 | [1](paired-windows-1.json) | 14 | 8 | 9 |
| Windows x64 | [2](paired-windows-2.json) | 10 | 3 | 7 |

The disk of the Windows PC was full during its first run. The second run
followed after space was freed. All fixtures met the token and correctness limits.

Three measurements exceeded a limit in both runs of a platform:

- Windows, median time of the MCP handshake, and p95 time of a SQL query over a
  CSV file. 200 and 120 further alternating repeats, with copies of both
  executables as controls, showed equal times for the two versions.
- macOS, p95 time of `find --include '*.ts' --max 15`: 20.9 to 32.2 ms, then
  22.0 to 28.7 ms. The median was lower on 0.4.34 in the second run, and single
  0.4.33 samples reached 50 ms. The cause is open.

See the GitHub jobs for [run 1](https://github.com/bahadryalcn/bykit/actions/runs/51197778311)
and [run 2](https://github.com/bahadryalcn/bykit/actions/runs/51200852697).

## Peak memory of `diff` on Linux

The report shows 36 MB for three `bykit diff` commands that used 8 MB before.
Plain `git diff` in the same report also rose from 6 to 36 MB, so the value
belongs to the git process that Bykit starts.

```sh
python bench/release_data.py --check
python bench/release_guard.py --preflight --tag v0.4.34 --previous-tag v0.4.33 --previous target/bykit-v0.4.33-benchmarks.json --output target/preflight.json
```
