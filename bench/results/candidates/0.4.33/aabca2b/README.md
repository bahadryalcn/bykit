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
