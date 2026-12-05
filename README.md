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

[Full comparison matrix](docs/benchmark-tables.md) · [Methodology](docs/benchmarks.md) · [Benchmark data (JSON)](site/assets/benchmark-data.json)

Selected Windows 11 x64 results. Tokens count the command and terminal output with `o200k_base`. Time is the median wall-clock duration.

| Task | Compared with | Baseline tokens · time | Bykit 0.3.5 tokens · time |
| --- | --- | ---: | ---: |
| Find all 1,600 repository matches | ripgrep | 41,737 · 54.2 ms | 31,557 · 55.8 ms |
| Query the latest eight sessions | SQLite CLI | 140 · 12.8 ms | 143 · 10.6 ms |
| List eight changed files | `git diff --stat` | 144 · 28.9 ms | 144 · 47.2 ms |
| Capture four screenshots | Playwright (Python) | 144 · 2,099 ms | 186 · 1,131 ms |

![Token counts and median time for repository search and a SQLite query](site/assets/benchmark-comparison.webp)

## Reference

Run `bykit COMMAND --help` for options. Usage statistics stay on your machine. See [the stats documentation](SPEC.md#bykit-stats---since-7d---json) for fields and settings.

[License (MIT)](LICENSE) · [Report an issue](https://github.com/bahadryalcn/bykit/issues)
