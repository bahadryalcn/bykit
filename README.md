# Bykit

**A local CLI for coding agents, from failing test to verified fix — bundled by default in [Bycoda](https://bycoda.codes/en/) and standalone everywhere.**

Start with the failed test and a path to its full log. Read one function, patch the affected files, then check the running app with browser output and screenshots. Use the CLI directly or install the bundled skill in your project.

[Website](https://bykit.bycoda.codes/) · [Download for Windows, macOS, or Linux](https://github.com/bahadryalcn/bykit/releases/latest) · [Compare tools](https://bykit.bycoda.codes/benchmarks.html) · [Command reference](SPEC.md)

## What you can do

| Job | What Bykit gives you | Example |
| --- | --- | --- |
| Map and find code | Compact repo maps (`map`), import graphs with tsconfig aliases (`deps`), paged search (`--max`), multi-file ranges (`read a.ts:1-40 b.ts:10-30`), symbols and grouped references (`refs`) across 15+ languages. | `bykit refs registerRoutes src` |
| Change several files | Exact, prevalidated patches with closest-line miss hints, plus summary-first bulk replacements. | `bykit edit --file change.patch` |
| Review changes & history | Range diffs (`diff A..B`), merge-conflict hunks (`--conflicts`), Git revision reads (`read --rev`), repo-wide history and pickaxe (`history -S`). | `bykit diff main..HEAD` |
| Diagnose tests & background jobs | Failure summaries (`--grep`, `--tail`), tracked background processes (`run --detach`/`--ps`/`--logs`/`--stop`), fast SIMD `log` scans, and changed-file `check --changed`. | `bykit run --detach --name dev -- npm run dev` |
| Inspect config, data & `.env` | Edit JSON, YAML or TOML keys, query SQLite/CSV/JSONL read-only, and audit `.env` files without printing secret values. | `bykit env .env --compare .env.example` |
| Verify a local app & API | Wait for ports, log patterns (`wait app.log --match`) or PIDs (`pid:N`), probe local loopback HTTP APIs (`bykit http`), capture browser evidence and theme PNGs. | `bykit http POST :5173/api/items --json-body '{"name":"a"}'` |
| Batch, MCP & host governance | Multi-query `batch`, stdio `mcp`, hooks for 6 agents (`claude`, `codex`, `gemini`, `opencode`, `grok`, `antigravity`), `doctor`, `capabilities`, and `BYKIT_READ_ONLY` / `BYKIT_EVENTS`. | `bykit hook install --all` |

Try a test command you already use. If the summary needs more context, use the printed `log:` path with `bykit find` or `bykit read --lines`. Use `bykit log LOG` to list diagnostic line numbers in a saved log. A running app can be inspected in a named browser session. Replace `@e1` with the button reference from your snapshot.

### Review Git changes and history

- `bykit read src/main.rs --rev HEAD~1 --lines 1:40` reads lines from the committed file. Use `--outline` or `--symbol NAME` to navigate that revision.
- `bykit diff main..HEAD` summarizes changes between two commits. `bykit diff main...HEAD --file src/main.rs` shows the patch from the merge base to `HEAD`.
- `bykit diff --conflicts` lists unmerged files and the inclusive line ranges of their conflict markers. It also lists unmerged files without markers.
- `bykit history` shows recent repository commits with total lines added and removed. `bykit history -S 'registerRoutes'` finds commits that changed the number of occurrences of that text. Supply a file path to narrow the search.

```sh
bykit run -- npm test
bykit wait 5173
bykit page --session app http://127.0.0.1:5173 --a11y
bykit page --session app --click-ref '@e1' --evidence review.png
```

## Compare tools

| When the job is… | Bykit | Other tools to use |
| --- | --- | --- |
| Extract useful failures from a noisy command | `run` summarizes output and saves the full log. `check` runs project-defined checks. | [RTK](https://github.com/rtk-ai/rtk) filters common development commands. [tokf](https://tokf.net/docs/writing-filters/) supports project-specific output filters. |
| Search large output later | `find` and `read` inspect saved logs by match or line range. | [Context Mode](https://github.com/mksglu/context-mode) indexes tool output for searchable retrieval in an agent session. |
| Find and edit source code | `find`, symbol and line reads, exact patches, and previewable text replacements. | [ripgrep](https://github.com/BurntSushi/ripgrep) for text search, [ast-grep](https://ast-grep.github.io/) for syntax patterns and rewrites, [Serena](https://github.com/oraios/serena) for semantic lookup and editing. |
| Inspect config or local data | Targeted key reads and edits across four config formats, locale key comparisons, and read-only SQLite. | [jq](https://jqlang.org/) and [yq](https://mikefarah.gitbook.io/yq/) for transformations, [SQLite CLI](https://sqlite.org/cli.html) for interactive database work. |
| Inspect a browser or capture UI evidence | `page` reads text, accessibility, console and network output. `shot` captures sizes and themes and compares PNGs. | [agent-browser](https://agent-browser.dev/) for browser automation with agent-friendly refs, [Playwright CLI](https://playwright.dev/agent-cli/installation) for browser sessions and debugging workflows. |
| See what changed in Git | `diff` gives a compact overview and a file-scoped patch. | [Git](https://git-scm.com/docs/git-diff) for the full diff and revision options. |

### Measured examples

Each row compares the same workload on Windows 11 x64. Tokens include the command and captured output. Time is median wall-clock time. All rows below passed the fixture's result checks on both sides.

<!--bench:readme-examples-->

| Workload | Comparison tool | Bykit tokens | Other tokens | Bykit time | Other time |
| --- | --- | ---: | ---: | ---: | ---: |
| Identify three failures in 5,000 log lines | Raw output | 161 | 108,044 | 55.69 ms | 36.30 ms |
| Diagnose three failing Vitest files | Raw `vitest` | 161 | 724 | 749.69 ms | 726.40 ms |
| List 205 declarations in 5,498 lines | RTK `read` | 4,073 | 72,301 | 19.19 ms | 30.10 ms |
| Read one complete TypeScript method | `ast-grep scan` | 470 | 1,567 | 17.46 ms | 29.48 ms |
| Trace successful and failed requests | Playwright CLI (4 calls) | 168 | 376 | 814.29 ms | 2,316.49 ms |
| Update one nested TOML value | Python with tomlkit | 21 | 69 | 15.91 ms | 87.54 ms |
| Capture four screenshots across two sizes and themes | agent-browser batch | 185 | 303 | 1,098.99 ms | 1,300.33 ms |
| List eight changed files | `git diff --stat` | 92 | 144 | 63.24 ms | 44.72 ms |

<!--/bench-->

The test wrapper trades some local time for smaller output. Plain Git is quicker for a small change summary. See p90 timing, CPU time, peak memory, result coverage and all <!--bench:rows-->693<!--/bench--> rows on Windows, macOS and Linux, including skipped and partial results. [Full comparison matrix](docs/benchmark-tables.md) · [Method and coverage](docs/benchmarks.md) · [Benchmark data (JSON)](site/assets/benchmark-data.json)

<img src="site/assets/bykit-workflows.webp" width="620" alt="Three failures spread across a long terminal log and grouped together in Bykit’s summary.">

[Usual tools](docs/benchmark-tables.md#usual-tools--single-fixtures) · [RTK and agent-browser](docs/benchmark-tables.md#agent-tools--single-fixtures) · [yq and ast-grep](docs/benchmark-tables.md#specialized-cli-tools-windows--single-fixtures) · [Playwright CLI](docs/benchmark-tables.md#playwright-cli-windows--single-fixtures) · [tokf on WSL2](docs/benchmark-tables.md#tokf-wsl2--large-fixtures)

## Install

macOS and Linux:

```sh
curl -fsSL https://bykit.bycoda.codes/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://bykit.bycoda.codes/install.ps1 | iex
```

Homebrew (macOS and Linux):

```sh
brew install bahadryalcn/bykit/bykit
```

The scripts download the release archive for your system, check it against `SHA256SUMS`, and replace the `bykit` already on your `PATH`; without one they install to `~/.local/bin` (`%LOCALAPPDATA%\Programs\bykit` on Windows, which is added to the user `PATH`). Set `BYKIT_VERSION` for another version and `BYKIT_INSTALL_DIR` for another folder. Run the command again to update. Browser commands use installed Chrome, Edge, or Chromium.

```sh
bykit --version
bykit init --skill
```

Run `init --skill` in your project to add the agent skill and starter checks configuration. Usage statistics are stored locally. [Skill guide](skills/bykit/SKILL.md) · [Optional Claude Code hook](SPEC.md#bykit-hook-install-and-bykit-hook-uninstall) · [Local statistics](SPEC.md#bykit-stats---since-7d---json)

<details>
<summary>Install by hand</summary>

Download the archive for your system from the [release downloads](https://github.com/bahadryalcn/bykit/releases/latest), verify it against `SHA256SUMS`, and put `bykit` (`bykit.exe` on Windows) on your `PATH`. Builds: macOS on Apple Silicon and Intel, Linux on x86-64 and ARM64 (glibc 2.28 or newer), Windows on x86-64.

The macOS binary is not notarized. A browser marks its downloads as quarantined, and macOS then refuses to open the binary; remove the mark once with `xattr -d com.apple.quarantine bykit`. The install script and Homebrew download without that mark.

</details>

<details>
<summary>Install with Cargo</summary>

```sh
cargo install --git https://github.com/bahadryalcn/bykit --locked
```

</details>

[Command reference](SPEC.md) · [License (MIT)](LICENSE) · [Report an issue](https://github.com/bahadryalcn/bykit/issues)
