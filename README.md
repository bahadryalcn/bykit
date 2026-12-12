# Bykit

**Keep long logs and large files out of your coding agent’s context.**

Bykit runs locally. It shows your agent which tests failed, reads individual functions and checks the fix in a browser. The full test log stays on disk.

[Install](#install) · [Agent setup](#agent-setup-global-or-project-only) · [Website](https://bykit.bycoda.codes/) · [Commands](SPEC.md) · [Benchmarks](https://bykit.bycoda.codes/benchmarks.html)

![Bykit extracts three failures from 5,000 synthetic tests and saves the full log locally.](site/assets/test-log.svg)

In this [Windows example](bench/results/log-0.4.21-windows.json), the summary used <!--bench:log.reduction-->99.85%<!--/bench--> fewer tokens than the full log. It kept all three errors, test names, totals and the exit code.

## Try it

Already using [Bycoda](https://bycoda.codes/en/)? Bykit comes bundled. Otherwise, [install it](#install) or try it once with Node.js 18+ in a project that uses `npm test`.

```sh
npx -y bykit run -- npm test
```

Replace `npm test` with your usual command. Need the lines before a failure? Search the printed `log:` path with `bykit find`.

| What you need | Command |
| --- | --- |
| Read one function in a large file | `bykit read src/routes.ts --symbol registerRoutes` |
| Find its callers | `bykit refs registerRoutes src` |
| Review one file in a large diff | `bykit diff main...HEAD --file src/routes.ts` |
| Spot missing environment keys without printing values | `bykit env .env --compare .env.example` |
| Check the running app for console errors | `bykit page http://localhost:3000 --console` |

## Install

Install the [npm package](https://www.npmjs.com/package/bykit) with Node.js 18 or newer:

```sh
npm install -g bykit
bykit --version
```

For one-off use, run `npx -y bykit --help`. The package includes the CLI and `bykit mcp` for Windows x64, macOS x64 and ARM64, and Linux x64 and ARM64.

<details>
<summary>Install scripts, Homebrew and release checksum</summary>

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

The scripts download the release archive for your system, check it against `SHA256SUMS`, replace any `bykit` already on your `PATH` (or install to `~/.local/bin` / `%LOCALAPPDATA%\Programs\bykit`), and run `bykit setup --global` for coding agents already detected on your machine. Set `BYKIT_NO_SETUP=1` to install the binary only, `BYKIT_VERSION` for another version, or `BYKIT_INSTALL_DIR` for another folder. Run the command again to update. Browser commands use installed Chrome, Edge, or Chromium.

The [v0.4.21 release archive](https://github.com/bahadryalcn/bykit/releases/download/v0.4.21/bykit-0.4.21.tgz) was added after the release checksums were generated. Its SHA-256 is `d98f5873359afd98355dcb23a1840448bcce324b400db7566913cf89f1e8f84f`.

</details>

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

## Agent setup (global or project-only)

Run `bykit setup --dry-run` inside a repo to preview changes. Run `bykit setup` to connect detected agents in that repo, then `bykit doctor` to check the connection. The shell and PowerShell installers already configure detected agents globally.

<details>
<summary>Project and global setup, backups and uninstall</summary>

`bykit setup` configures MCP server registration, Bash hooks, and a short marked instruction block (`<!-- bykit:start --> ... <!-- bykit:end -->`) so agents actually discover and call `bykit_batch`, `bykit_json`, `bykit_sql`, `bykit_diff`, and `bykit run` automatically. Pre-existing files are backed up to Bykit's local state directory before any change, and every created or updated path is printed.

**Global setup** (all projects, run automatically by the install scripts unless `BYKIT_NO_SETUP=1`):

```sh
bykit setup --global                  # auto-detect installed agents under ~
bykit setup --global --dry-run        # preview every file that would be touched
bykit setup --global --uninstall      # cleanly remove MCP, hooks, and the marked block
```

Global files touched per detected agent (existing user content is preserved):
- **MCP & hooks:** `~/.claude.json` + `~/.claude/settings.json` (Claude Code), `~/.codex/config.toml` + `~/.codex/hooks.json` (Codex), `~/.gemini/settings.json` (Gemini CLI), `~/.config/opencode/opencode.json` + `~/.config/opencode/plugins/bykit.js` (OpenCode), `~/.grok/config.toml` (Grok, TOML MCP + hooks), `~/.gemini/config/mcp_config.json` + `~/.antigravity/hooks.json` (Antigravity 2.0), `~/.hermes/config.yaml` (Hermes), plus Cursor (`~/.cursor/mcp.json`) and Windsurf (`~/.codeium/windsurf/mcp_config.json`).
- **Marked 3-line instruction block (`<!-- bykit:start -->`):** `~/.claude/CLAUDE.md` (Claude Code), `~/.codex/AGENTS.md` (Codex), `~/.gemini/GEMINI.md` (Gemini CLI / Antigravity), `~/.config/opencode/AGENTS.md` (OpenCode), `~/.grok/AGENTS.md` (Grok), `~/.pi/agent/AGENTS.md` (Pi), and `~/.omp/agent/AGENTS.md` (Oh My Pi).

**Project-only setup** (keep your home directory untouched and opt in per repo):

```sh
# 1) Install without global setup (or undo global setup with `bykit setup --global --uninstall`)
curl -fsSL https://bykit.bycoda.codes/install.sh | BYKIT_NO_SETUP=1 sh

# 2) Inside any Git repo:
bykit setup --agent claude --agent codex
bykit setup --dry-run                 # preview project files only
bykit setup --uninstall               # remove project MCP, hooks, and marked block
```

Project-only `bykit setup` writes only inside the repo (`.mcp.json`, `.codex/config.toml`, `.gemini/settings.json`, `.cursor/mcp.json`, `opencode.json`, `.grok/config.toml`, `.agents/mcp_config.json`, agent hooks, `bykit.json`, skills, and the same marked `<!-- bykit:start -->` block in `CLAUDE.md` / `AGENTS.md` / `GEMINI.md`).

Opt-out flags work in both modes: `--no-instructions`, `--no-hooks`, `--no-mcp`, `--no-skill` (project-only). Usage statistics are stored locally. [Skill guide](skills/bykit/SKILL.md) · [Setup reference](SPEC.md#bykit-setup) · [Local statistics](SPEC.md#bykit-stats---since-7d---json)

</details>

<details>
<summary>Plugins, MCP server and pinned npx configuration</summary>

The Cursor plugin provides the MCP server and skill. Both Cursor and Claude Code
require the `bykit` executable on PATH.

With Bykit installed on your PATH, Claude Code can also load the skill, MCP server and hooks from this checkout using `claude --plugin-dir .`. Choose one setup method to avoid duplicate hooks. The marketplace installs the [standalone plugin](plugins/bykit) and requires Node.js on PATH. For a native setup without a launcher, use `bykit setup --agent claude`.

```text
/plugin install bykit --marketplace bahadryalcn/bykit
```

For MCPB releases, download the `.mcpb` asset and check its SHA-256 against `SHA256SUMS` before opening it in a compatible client. It includes native binaries for Windows x64 and macOS and Linux on x64 and ARM64. The release workflow verifies the published bundle against `server.json` before submitting the metadata to the MCP Registry.

For hosts with Node.js and npx, use this pinned MCP configuration without a separate Bykit installation.

```json
{
  "mcpServers": {
    "bykit": {
      "command": "npx",
      "args": ["-y", "https://github.com/bahadryalcn/bykit/releases/download/v0.4.21/bykit-mcp-0.4.21.tgz"]
    }
  }
}
```

The launcher starts only the read-only MCP server in the host's working directory. A cloud host sees its own workspace. Connect the project there or run the host locally to inspect local files. The archive uses the same platforms as the MCPB and contains no install scripts. For another release, update both version numbers in the URL.

The first npx archive was added to v0.4.21 after the tag. Its SHA-256 is
`2663c24cdfe8dc641b64959232d28f3dcd62014cd1928ac1dcd9d27120b3a8df`.
The [launcher](.github/scripts/bykit-mcp.cjs) runs the matching native binary
from the original MCPB with the single argument `mcp`. The [builder](.github/scripts/build-npx.py)
checks the MCPB against the release checksums before copying the binaries.
To reproduce the archive from the repository root with Python 3.12:

```sh
gh release download v0.4.21 -p 'bykit-v0.4.21.mcpb' -p SHA256SUMS -D target/grok-0421
python3 .github/scripts/build-npx.py target/grok-0421/bykit-v0.4.21.mcpb
python3 .github/scripts/test-npx.py target/grok-0421/bykit-mcp-0.4.21.tgz
```

By default `bykit mcp` exposes eight read-only tools. Use `bykit mcp --batch-only` to expose only `bykit_batch` with all seven request types. In 0.4.20 the compact JSON results of `initialize` and `tools/list` together measured 1,450 tokens by default and 539 in batch-only mode (tiktoken o200k_base). Host formatting and deferred loading affect actual prompt cost. Reproduce with `python bench/mcp_startup.py bykit`.

</details>

Use `bykit stats --since 7d` or `bykit stats --ui` for hook outcomes and measured
output savings by agent. A pass-through can be intentional. Set `BYKIT_STATS=off`
to disable local recording.

## What you can do

<details>
<summary>More commands by task</summary>

| Job | What Bykit gives you | Example |
| --- | --- | --- |
| Map and find code | Compact repo maps (`map`), import graphs with tsconfig aliases (`deps`), paged search (`--max`), multi-file ranges (`read a.ts:1-40 b.ts:10-30`), symbols and grouped references (`refs`) across 15+ languages. | `bykit refs registerRoutes src` |
| Change several files | Exact, prevalidated patches with closest-line miss hints, plus summary-first bulk replacements. | `bykit edit --file change.patch` |
| Review changes & history | Range diffs (`diff A..B`), merge-conflict hunks (`--conflicts`), Git revision reads (`read --rev`), repo-wide history and pickaxe (`history -S`). | `bykit diff main..HEAD` |
| Diagnose tests & background jobs | Failure summaries (`--grep`, `--tail`), tracked background processes (`run --detach`/`--ps`/`--logs`/`--stop`), fast SIMD `log` scans, and changed-file `check --changed`. | `bykit run --detach --name dev -- npm run dev` |
| Inspect config, data & `.env` | Edit JSON, YAML or TOML keys, query SQLite/CSV/JSONL read-only, and audit `.env` files without printing secret values. | `bykit env .env --compare .env.example` |
| Verify a local app & API | Wait for ports, log patterns (`wait app.log --match`) or PIDs (`pid:N`), probe local loopback HTTP APIs (`bykit http`), capture browser evidence and theme PNGs. | `bykit http POST :5173/api/items --json-body '{"name":"a"}'` |
| Batch, MCP & host governance | Multi-query `batch`, stdio `mcp`, hooks for 6 agents (`claude`, `codex`, `gemini`, `opencode`, `grok`, `antigravity`), `doctor`, `capabilities`, and `BYKIT_READ_ONLY` / `BYKIT_EVENTS`. | `bykit hook install --all` |

</details>

<details>
<summary>Git history and revision examples</summary>

### Review Git changes and history

- `bykit read src/main.rs --rev HEAD~1 --lines 1:40` reads lines from the committed file. Use `--outline` or `--symbol NAME` to navigate that revision.
- `bykit read src/main.rs --line-numbers` shows source positions. Use `bykit read src/main.rs:1-40 --no-line-numbers` for plain source. Both flags work across read modes. MCP and batch reads accept `"line_numbers": true` or `false`.
- `bykit diff main..HEAD` summarizes changes between two commits. `bykit diff main...HEAD --file src/main.rs` shows the patch from the merge base to `HEAD`.
- `bykit diff --conflicts` lists unmerged files and the inclusive line ranges of their conflict markers. It also lists unmerged files without markers.
- `bykit history` shows recent repository commits with total lines added and removed. `bykit history -S 'registerRoutes'` finds commits that changed the number of occurrences of that text. Supply a file path to narrow the search.

</details>

<details>
<summary>Check a button in a running app</summary>

Replace `@e1` with the button reference from your snapshot.

```sh
bykit run -- npm test
bykit wait 5173
bykit page --session app http://127.0.0.1:5173 --a11y
bykit page --session app --click-ref '@e1' --evidence review.png
```

</details>

## Compare tools

Across <!--bench:matched.count-->193<!--/bench--> pairs with equivalent output, median token savings were <!--bench:matched.median-->15.5%<!--/bench-->. Summaries are excluded. Use `bykit stats --ui` to compare your own logged and printed bytes.

<details>
<summary>Which tool fits which task?</summary>

| When the job is… | Bykit | Other tools to use |
| --- | --- | --- |
| Extract useful failures from a noisy command | `run` summarizes output and saves the full log. `check` runs project-defined checks. | [RTK](https://github.com/rtk-ai/rtk) filters common development commands. [tokf](https://tokf.net/docs/writing-filters/) supports project-specific output filters. |
| Search large output later | `find` and `read` inspect saved logs by match or line range. | [Context Mode](https://github.com/mksglu/context-mode) indexes tool output for searchable retrieval in an agent session. |
| Find and edit source code | `find`, symbol and line reads, exact patches, and previewable text replacements. | [ripgrep](https://github.com/BurntSushi/ripgrep) for text search, [ast-grep](https://ast-grep.github.io/) for syntax patterns and rewrites, [Serena](https://github.com/oraios/serena) for semantic lookup and editing. |
| Inspect config or local data | Targeted key reads and edits across four config formats, locale key comparisons, and read-only SQLite. | [jq](https://jqlang.org/) and [yq](https://mikefarah.gitbook.io/yq/) for transformations, [SQLite CLI](https://sqlite.org/cli.html) for interactive database work. |
| Inspect a browser or capture UI evidence | `page` reads text, accessibility, console and network output. `shot` captures sizes and themes and compares PNGs. | [agent-browser](https://agent-browser.dev/) for browser automation with agent-friendly refs, [Playwright CLI](https://playwright.dev/agent-cli/installation) for browser sessions and debugging workflows. |
| See what changed in Git | `diff` gives a compact overview and a file-scoped patch. | [Git](https://git-scm.com/docs/git-diff) for the full diff and revision options. |

</details>

<details>
<summary>Benchmark results and methodology</summary>

### Archived CLI and MCP checks on Windows (0.4.20)

The [updated CLI and MCP run](bench/results/checked-perf-0.4.20-windows.json) passed 34 fixture checks on Windows. Three workloads also verified matching output. The mixed batch checked every response against its corresponding CLI result. [Method and sample sizes](bench/results/README.md)

### Matched CLI results (local preview)

The [Windows run](bench/results/checked-candidate-windows.json) compares the preview with 0.4.21 and other tools. For bulk edits, both Bykit modes flush writes, check for concurrent changes and keep rollback copies. Python writes in place or flushes a temporary file per destination. Neither script reports changes or rolls back earlier writes.

Each row compares the same workload on Windows 11 x64. Tokens include the command and captured output. Times are medians of 21 trials, or 7 for writes. Both sides passed the same fixture check. Optional output modes are shown separately and do not replace defaults in the overall figures. The local preview includes unreleased flags.

<!--bench:readme-examples-->

| Workload | Comparison tool | Bykit tokens | Other tokens | Bykit time | Other time |
| --- | --- | ---: | ---: | ---: | ---: |
| Find 1,600 matches in 800 files | ripgrep | 28,357 | 41,738 | 47.38 ms | 47.52 ms |
| Read the scripts in package.json | Node.js | 65 | 78 | 8.98 ms | 43.73 ms |
| Read a method with line numbers | Python | 526 | 485 | 19.14 ms | 36.56 ms |
| Read a method with --no-line-numbers | Python | 441 | 485 | 19.22 ms | 36.56 ms |
| Count rows in each SQLite table | SQLite CLI | 23 | 46 | 25.85 ms | 47.34 ms |
| Count added and removed lines in 60 files | Git | 696 | 824 | 83.96 ms | 62.62 ms |
| Read one unified patch | Git | 242 | 234 | 42.24 ms | 30.02 ms |
| Replace text in 800 files with a report | Python in place | 239 | 66 | 775.10 ms | 568.73 ms |
| Replace text in 800 files with a report | Python temp + fsync | 239 | 93 | 775.10 ms | 2,464.65 ms |
| Replace text in 800 files with --quiet | Python in place | 23 | 66 | 826.29 ms | 568.73 ms |

<!--/bench-->

The 60-file comparison checks paths and exact line counts. The patch comparison checks one entire unified diff. Reference rows, including raw logs and summaries, stay out of rankings. See p90 timing, CPU time, peak memory, result coverage and all <!--bench:rows-->1,078<!--/bench--> rows on Windows, macOS and Linux, including skipped and partial results. [Full comparison matrix](docs/benchmark-tables.md) · [Method and coverage](docs/benchmarks.md) · [Benchmark data (JSON)](site/assets/benchmark-data.json)

<img src="site/assets/bykit-workflows.webp" width="620" alt="Three failures spread across a long terminal log and grouped together in Bykit’s summary.">

[Usual tools](docs/benchmark-tables.md#usual-tools--single-fixtures) · [RTK and agent-browser](docs/benchmark-tables.md#agent-tools--single-fixtures) · [yq and ast-grep](docs/benchmark-tables.md#specialized-cli-tools-windows--single-fixtures) · [Playwright CLI](docs/benchmark-tables.md#playwright-cli-windows--single-fixtures) · [tokf on WSL2](docs/benchmark-tables.md#tokf-wsl2--large-fixtures)

</details>

[Command reference](SPEC.md) · [License (MIT)](LICENSE) · [Report an issue](https://github.com/bahadryalcn/bykit/issues)
