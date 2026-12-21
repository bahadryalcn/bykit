# Bykit 0.4.33 release candidate, 21 December 2026

Each host ran the published 0.4.32 executable and the 0.4.33 build of
`aabca2b` in three alternating pairs. Each sample covers 34 CLI/MCP
fixtures, with two warmups and nine timed runs. The JSON files include
both executable digests and all six samples per host.

| Platform | Cases over limit | Median time over limit | p95 time over limit |
| --- | ---: | ---: | ---: |
| [Linux x64](paired-linux.json) | 0 | 0 | 0 |
| [macOS arm64](paired-macos.json) | 7 | 5 | 2 |
| [Windows x64](paired-windows.json) | 13 | 1 | 13 |

One Windows case crossed both time limits. All 102 fixture comparisons
met token and correctness requirements. The MCP handshake with eight
tools used 1,251 tokens compared with 1,256 for the reference. The self-hook
fixture grew by two tokens on Linux and macOS, within its noise allowance.

See the [Linux and macOS jobs](https://github.com/bahadryalcn/bykit/actions/runs/50782301229)
and the [paired measurement procedure](../../../../release-guard.md#check-a-suspected-machine-effect).
Windows used the same procedure locally. The [full preflight](../e0a11dc/preflight.json)
for the earlier build remains separate. Its results cover 391 cases, with
190 over a limit. The only application changes since that build shortened
two MCP descriptions.

## Windows browser follow-up

The [paired browser measurements](paired-browser-windows.json) use the
published Windows 0.4.32 executable and [the 0.4.33 Windows package](https://github.com/bahadryalcn/bykit/actions/runs/50783602556)
on the same PC with Chrome 159.0.8154.108. The three page tasks use the
fixtures and checks from `bench/compare_extra.py`. Each binary ran twice
to warm up, then eight times per task in alternating order. All 60 calls
passed their content checks. Windows Job Objects measured the process tree.

Both versions reached roughly 100 MiB on individual page probes. The
median of the measured peaks was 47.03 MiB on 0.4.32 and 43.38 MiB on
0.4.33. This run did not reproduce the earlier doubling in median peak
memory. The candidate exceeded the p90 time threshold on all three tasks
and the median time threshold on the accessibility tree. With eight samples
the p90 is the second slowest result. These diagnostics do not replace
the full preflight or measure live model usage.
