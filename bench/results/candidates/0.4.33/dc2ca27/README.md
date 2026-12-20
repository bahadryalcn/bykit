# Bykit 0.4.33 candidate, 21 December 2026

**Publication blocked.** The comparison uses the v0.4.32 release as its
reference. No regression exceptions were applied. These diagnostic reports
are ineligible as release assets.

## Release checks

[Machine preflight](preflight.json) covers 391 scenarios. 191 exceeded a
limit, with 344 individual measurements above threshold. The counts include
153 median times, 97 CPU times, 57 p90 times, 20 p95 times, 5 peak memory
measurements and 12 token counts. No correctness, coverage or sample-count
checks regressed. The Windows MCP handshake including the tools list used
1,254 o200k_base tokens, compared with 1,256 in the reference.

The token overruns were 1–4 tokens each. Eleven occurred in run or log
summaries and one in a screenshot task. Generated file names can affect
tokenization. The measurements retain the original text costs.

Reproduce the comparison from commit `dc2ca27` with the v0.4.32 tag available.

```sh
python bench/release_guard.py --preflight --previous-tag v0.4.32 --tag v0.4.33 --output target/preflight.json
```

The [full Linux and macOS reports](https://github.com/bahadryalcn/bykit/actions/runs/50680828523)
used `72bbac9`. The Windows binary came from the same sources. The only
subsequent Rust change was a test assertion for the estimated cost of a log
path. The Windows digest matches the one in the [Terra sample](../../../../../site/ui/src/terra-trials.json).
Those six trials check three tasks once per condition. The full four-model
gate was deferred because the machine checks already blocked publication.

## Same-host diagnostics

Each runner compared the official previous release with the candidate in
three alternating pairs using the same 34 CLI/MCP fixtures. The reports
contain both executable digests and all six measurement sets. See the
[Linux and macOS run](https://github.com/bahadryalcn/bykit/actions/runs/50683451234)
and the [procedure](../../../../release-guard.md).

| Platform | Scenarios over limit | Median time | p95 time |
| --- | ---: | ---: | ---: |
| [Windows x64](paired-windows.json) | 7 | 1 | 6 |
| [macOS arm64](paired-macos.json) | 23 | 22 | 12 |
| [Linux x64](paired-linux.json) | 0 | 0 | 0 |

All 102 paired fixture comparisons met token and correctness requirements.
The paired diagnostics cover fewer workloads than the release check.
Prioritize macOS latency across commands, Windows process-start outliers,
CSV query time and the variable output token counts before another release attempt.
