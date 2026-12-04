# Bykit

**Keep terminal output useful for coding agents.**

Find the code you need, edit files, run tests, and inspect local pages with one CLI. Bykit runs on macOS, Linux, and Windows.

[Download](https://github.com/bahadryalcn/bykit/releases/latest) · [Command reference](SPEC.md)

## Install

Download the archive for your platform, verify it against `SHA256SUMS`, then place `bykit` (`bykit.exe` on Windows) on your `PATH`. The browser commands use installed Chrome, Edge, or Chromium.

<details>
<summary>Install with Cargo</summary>

```sh
cargo install --git https://github.com/bahadryalcn/bykit --locked
```

</details>

From your project directory, install the agent skill and starter configuration.

```sh
bykit --version
bykit init --skill
```

[Skill guide](skills/bykit/SKILL.md) · [Optional Claude Code hook](SPEC.md#bykit-hook-install-and-bykit-hook-uninstall)

## Everyday commands

| Task | Command |
| --- | --- |
| Outline a large file | `bykit read src/main.rs --outline` |
| Find a string | `bykit find -F TODO src` |
| Apply an exact patch | `bykit edit --file change.patch` |
| Check a change | `bykit diff --file src/main.rs` |
| Inspect structured data | `bykit json package.json scripts.test` |
| Inspect a local SQLite database | `bykit sql app.db --schema` |
| Run tests and keep the full log | `bykit run -- npm test` |

For a local page, open a session and inspect its accessibility tree. Click an element using a reference from that snapshot.

```sh
bykit page --session app http://127.0.0.1:5173/ --a11y
bykit page --session app --click-ref '@e1'
```

## Benchmarks

![Bykit token comparisons for search, source outlines, and test logs](site/assets/benchmark-comparison.webp)

Token counts include the command and terminal output, measured on Windows 11 x64 with `o200k_base`.

| Task | Baseline tokens | Bykit 0.3.5 | Fewer tokens |
| --- | ---: | ---: | ---: |
| Summarize a failing test log | 108,044 (raw log) | 760 | 99.3% |
| Find declarations in a source file | 72,301 (RTK) | 4,446 | 94% |
| Read package scripts | 703 (RTK) | 65 | 91% |
| Find all 1,600 matches | 41,738 (ripgrep) | 31,557 | 24% |
| Capture four screenshots in two themes and sizes | 311 (agent-browser) | 187 | 40% |

[Benchmark method and results](docs/benchmarks.md)

## Reference

Run `bykit COMMAND --help` for options. Usage statistics stay on your machine. See [the stats documentation](SPEC.md#bykit-stats---since-7d---json) for fields and settings.

[License (MIT)](LICENSE) · [Report an issue](https://github.com/bahadryalcn/bykit/issues)
