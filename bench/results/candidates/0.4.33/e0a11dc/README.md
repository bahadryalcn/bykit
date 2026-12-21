# Bykit 0.4.33 candidate, 21 December 2026

The [stable preflight](preflight.json) failed against v0.4.32. Of 391 cases,
190 exceeded at least one limit. The 327 blocked measurements include 153
median times, 82 CPU times, 43 p90 times, 26 p95 times, 14 peak memory values
and 9 token counts. Token increases were one or two tokens each. No failures
affected correctness, coverage or sample counts. There were no exceptions.
The 128 live model trials for stable publication were skipped after preflight.
Preview releases carry a separate, paired CLI/MCP report.

The [first preview attempt](preview.55.json) failed one limit on Linux.
The MCP handshake including the preview version and all eight tool schemas
used 1,257 tokens in all three runs. The published reference used 1,256.
The next build shortens two description strings and retains all schema fields.

The [Linux and macOS jobs](https://github.com/bahadryalcn/bykit/actions/runs/50766444550)
measured commit `e0a11dc`. The Windows release executable had SHA-256
`522a5b5c728b69e962b65c0969a93aa62647374058be8314d7455c2595a4d20b`.
The preflight ran at `62b3bc7`, which only changed preview packaging and its tests.

The [first Windows configuration run](windows-config-missing-deps.json)
skipped two Python TOML controls. With tomlkit 0.15.3 and tomli-w 1.2.0 on
the module path, the [full configuration group](windows-config.json) ran
again using the same executable, two warmups and seven measured runs per
arm. The entire second group replaces the incomplete YAML and TOML group
in the Windows report, including all Bykit measurements.

Reproduce from the commit containing these reports with the v0.4.32 tag available.

```sh
python bench/release_data.py --check
python bench/release_guard.py --preflight --tag v0.4.33 --previous-tag v0.4.32 --output target/preflight.json
```
