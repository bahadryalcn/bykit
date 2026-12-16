# Bykit

**Keep long logs and large files out of your coding agent’s context.**

Bykit runs locally. It shows your agent which tests failed, reads individual functions and checks the fix in a browser. The full test log stays on disk.

[Install](#install) · [Agent setup](#agent-setup-global-or-project-only) · [Website](https://bykit.bycoda.codes/) · [Commands](SPEC.md) · [Benchmarks](https://bykit.bycoda.codes/benchmarks.html)

![Bykit extracts three failures from 5,000 synthetic tests and saves the full log locally.](site/assets/test-log.svg)

In this [Windows example](bench/results/current/windows/log.json), the summary used <!--bench:log.reduction-->99.85%<!--/bench--> fewer tokens than the full log. It kept all three errors, test names, totals and the exit code.

## Try it

Already using [Bycoda](https://bycoda.codes/en/)? Bykit comes bundled. Otherwise, [install it](#install) or try it once with Node.js 18+ in a project that uses `npm test`.

```sh
npx -y bykit run -- npm test
```

Replace `npm test` with your usual command. Need the lines before a failure? Search the printed `log:` path with `bykit find`.

`bykit rg` is an alias for `bykit find`. Try `bykit rg -n 'parse|render' src` or `bykit rg -c TODO src` for matching lines per file. Both use Bykit's search flags, paging and output format. They work without installing ripgrep and leave the system `rg` command alone.

| What you need | Command |
| --- | --- |
| Read one function in a large file | `bykit read src/routes.ts --symbol registerRoutes` |
| Find its callers | `bykit refs registerRoutes src` |
| Review one file in a large diff | `bykit diff main...HEAD --file src/routes.ts` |
| Spot missing environment keys without printing values | `bykit env .env --compare .env.example` |
| Check the running app for console errors | `bykit page http://localhost:3000 --console` |

## Install

Install [Bykit from npm](https://www.npmjs.com/package/bykit) with Node.js 18 or newer.

```sh
npm install -g bykit --allow-scripts=bykit
bykit --version
```

When npm permits install scripts, a direct global install configures detected agents. Start a new agent session to load the MCP tools, supported hooks and instructions. If scripts were blocked or you added an agent later, run `bykit setup --global`. Local dependencies and `npx` skip setup.

For CLI only, set `BYKIT_NO_SETUP=1` before installation or use `npm install -g --ignore-scripts bykit`. To remove agent settings, run `bykit setup --global --uninstall` before removing Bykit.

To try the latest preview, use `npm install -g bykit@preview --allow-scripts=bykit`.
Run it again to update, or install `bykit@latest` to return to stable.
Each push to the `preview` branch builds a GitHub prerelease and updates the npm
preview tag after package checks. Published benchmarks cover stable builds.

Global setup records the installed executable path. If changing Node versions moves
your global packages, install Bykit under the new version, run `bykit setup --global`
and reconnect your agents.

For one-off use, see [Try it](#try-it). The package includes the CLI and `bykit mcp` for Windows x64, macOS x64 and ARM64, and Linux x64 and ARM64.

<details>
<summary>Install scripts, Homebrew and release checksum</summary>

To install the exact GitHub release directly, use:

```sh
npm install -g https://github.com/bahadryalcn/bykit/releases/download/v0.4.30/bykit-0.4.30.tgz
```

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
brew install bahadryalcn/bykit/bykit && bykit --version
```

Homebrew runs setup on the first interactive CLI use, such as the version check above. Set `BYKIT_NO_SETUP=1` in your shell to skip it. MCP, hooks, CI and piped commands skip automatic setup.

The scripts download the release archive for your system, check it against `SHA256SUMS`, replace any `bykit` already on your `PATH` (or install to `~/.local/bin` / `%LOCALAPPDATA%\Programs\bykit`), and run `bykit setup --global` for coding agents already detected on your machine. Set `BYKIT_NO_SETUP=1` to install the binary only, `BYKIT_VERSION` for another version, or `BYKIT_INSTALL_DIR` for another folder. Run the command again to update. Browser commands use installed Chrome, Edge, or Chromium.

Both launcher archives are listed in the release checksums.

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

`bykit setup` registers MCP tools, installs supported hooks and adds a marked instruction block (`<!-- bykit:start --> ... <!-- bykit:end -->`). It backs up existing files to the local Bykit state directory and prints the paths it creates or updates. The agent chooses which tool to call.

In Codex, open `/hooks` after installation or a hook change. Review the Bykit command under `PreToolUse` (`Bash`) before trusting it. [Codex](https://developers.openai.com/codex/hooks/) sends `exec_command` as `Bash` and skips hooks awaiting review. The CLI and MCP tools work independently of hook approval.

**Global setup** applies across projects. The shell and PowerShell installers run it automatically unless `BYKIT_NO_SETUP=1`. For Cargo and standalone binaries, run it once.

```sh
bykit setup --global                  # auto-detect installed agents under ~
bykit setup --global --dry-run        # preview every file that would be touched
bykit setup --global --uninstall      # cleanly remove MCP, hooks, and the marked block
```

Global files touched per detected agent (existing user content is preserved):
- **MCP & hooks:** `~/.claude.json` + `~/.claude/settings.json` (Claude Code), `~/.codex/config.toml` + `~/.codex/hooks.json` (Codex), `~/.gemini/settings.json` (Gemini CLI), `~/.config/opencode/opencode.json` + `~/.config/opencode/plugins/bykit.js` (OpenCode), `~/.grok/config.toml` (Grok, TOML MCP + hooks), `~/.gemini/config/mcp_config.json` + `~/.gemini/config/hooks.json` (Antigravity 2.0), `~/.hermes/config.yaml` (Hermes), plus Cursor (`~/.cursor/mcp.json`) and Windsurf (`~/.codeium/windsurf/mcp_config.json`).
- **Marked instruction block (`<!-- bykit:start -->`):** `~/.claude/CLAUDE.md` (Claude Code), `~/.codex/AGENTS.md` (Codex), `~/.gemini/GEMINI.md` (Gemini CLI / Antigravity), `~/.config/opencode/AGENTS.md` (OpenCode), `~/.grok/AGENTS.md` (Grok), `~/.pi/agent/AGENTS.md` (Pi), and `~/.omp/agent/AGENTS.md` (Oh My Pi).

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
      "args": ["-y", "https://github.com/bahadryalcn/bykit/releases/download/v0.4.30/bykit-mcp-0.4.30.tgz"]
    }
  }
}
```

The launcher starts only the read-only MCP server in the host's working directory. A cloud host sees its own workspace. Connect the project there or run the host locally to inspect local files. The archive uses the same platforms as the MCPB and contains no install scripts. For another release, update both version numbers in the URL.

The [launcher](.github/scripts/bykit-mcp.cjs) runs the matching native binary
from the original MCPB with the single argument `mcp`. The [builder](.github/scripts/build-npx.py)
checks the MCPB against the release checksums before copying the binaries.
To reproduce the archive from the repository root with Python 3.12:

```sh
gh release download v0.4.30 -p 'bykit-v0.4.30.mcpb' -p SHA256SUMS -D target/grok-release
python3 .github/scripts/build-npx.py target/grok-release/bykit-v0.4.30.mcpb
python3 .github/scripts/test-npx.py target/grok-release/bykit-mcp-0.4.30.tgz
```

By default `bykit mcp` exposes eight read-only tools. Use `bykit mcp --batch-only` to expose only `bykit_batch` with all seven request types. Opt into `bykit mcp --browser` to expose `bykit_page` for isolated headless `http(s)` sessions (see [docs/browser-mcp.md](docs/browser-mcp.md)). Measure startup with `python bench/mcp_startup.py bykit`.

</details>

Use native file tools for simple reads and edits. For a structured lookup, use
the matching tool if it is already loaded. For example,
`bykit_read` accepts `{"path":"src/main.rs","at":40}` and `bykit_find` accepts
`count:true`. If only `bykit_batch` is loaded, send one item and skip the
extra tool discovery step. When tools are deferred, use the CLI directly.

Group independent lookups in one loaded `bykit_batch` to reduce round trips.
For example, read a known file and inspect the database schema in one call.
Without a loaded batch tool, issue independent reads and `bykit sql DB --schema`
in the same model turn. Wait for the schema before writing a dependent query.

```json
{"requests":[{"cmd":"read","path":"settings.json"},{"cmd":"sql","database":"ledger.db","schema":true}]}
```

If you need column names, storage types or date formats, group the file
reads with `bykit sql ledger.db --profile sales` or replace the schema
request above with `{"cmd":"sql","database":"ledger.db","profile":true,"query":"sales"}`.
The report shows column names, nulls and observed types without cell values.
It marks a sample when the table exceeds 512 rows or 1 MiB of text and blobs.
A date shape such as `text(YYYY-MM-DD)` describes formatting only.
Check assumptions that affect the result in the aggregate query itself.

For exact type, null and distinct counts across the entire table, use
`bykit sql ledger.db --inspect sales` or pass
`{"database":"ledger.db","inspect":true,"query":"sales"}` to `bykit_sql`.
This scans one table and reports counts without printing cell values.
If you also need the definitions, use `bykit sql ledger.db --schema --inspect sales`
or set both MCP flags. Definitions can include literal defaults.
For totals, aggregate directly in SQL with `SUM`, `COUNT` and, when needed,
`GROUP BY`. This keeps matching rows out of the model's context. Bykit still
returns individual rows when the query requests them.
For a known schema, include any necessary checks alongside the calculation.
For example, `SELECT sum(amount), count(*) - count(amount) AS missing FROM sales`
returns a total and the number of missing amounts in one pass. Inspect specific
values separately when the answer depends on their meaning.

If a search determines which files to read, search first and group the reads
once you know their paths. For an entire file set `full:true` on that read.
Check each item for errors, even when the batch succeeds. Retry only the
affected items. To continue a paged batch, put `page` on the batch itself.
Only a `find` item can page its file list independently.

Run `python bench/mcp_routing.py target/release/bykit` after a release build
to compare single calls and batches on the same files. On Windows append `.exe`.
The benchmark measures local MCP latency and counts tokens in tool calls and
results. A batch can finish sooner while using more tokens for item headings.
An outline and a full file answer different questions. Compare token counts
only for equivalent results. The benchmark excludes model time, provider
prompts and billing.

MCP has no default general character cap. Use `bykit mcp --budget 4000` to opt into
paging or set `budget` in your config. Clients can still limit tool output.
For a large source file, an unscoped read can return a declaration outline.
Two results that fit within 16,000 characters keep the same source bodies
as individual reads. Above that size, or above 12,000 characters for three
or more items, medium files can also return outlines. Explicit `full:true`
and line ranges always keep the requested view. List files with
`{"cmd":"find","pattern":"*","files":true,"glob":["*.ts"]}` or filename globs
such as `"*relation*"` with `"files":true`; large file lists page
deterministically (with directory breakdown, `page`, and `full:true`) without
hiding later batch items.
A repeated item in one batch
can refer back to its first result. Reuse a result locally for additional slices.
For a known function, use `bykit_symbol` with `body: true` or a `symbol` request
in `bykit_batch`. When rechecking a result still in context, set
`changes_only: true` on the direct MCP call or at the top level of a non-empty
batch. The server reruns the lookup and shortens unchanged results within
60 seconds on the same connection. A mixed recheck keeps changed items visible.
Omit the flag to get the full response again.
Working directories follow `--cwd` > `BYKIT_CWD` > single valid MCP workspace root
(`roots/list`) > launch directory (for clients without MCP roots). Multi-root,
partially invalid, empty, pending, failed, or deleted roots never fall back to a
previous root: relative queries stop with a clear diagnostic while explicit
absolute paths stay allowed.
In default installations, long-lived `bykit mcp` sessions watch their own binary
path passively—never executing an unauthenticated replacement—emit a one-time
warning on `stderr`, and stay alive until you reconnect the MCP client. To opt
into automatic in-session refresh, pass `--refresh-manifest <ABS_PATH>` (or set
`BYKIT_MCP_REFRESH_MANIFEST=<ABS_PATH>`) pointing to a trusted SHA-256 manifest
outside the binary directory and workspace: the server verifies SHA-256 before
running an isolated `initialize` probe and hands off between requests (in-place
`exec()` on macOS/Linux; bounded stdio relay on Windows; set
`BYKIT_NO_AUTO_REFRESH=1` to disable watching altogether). Older processes
(`<= 0.4.25`) and default installs still need a reconnect to pick up upgrades.
The stats dashboard reports MCP clients,
batch item outcomes and repeats.

Use `bykit stats --since 7d` or `bykit stats --ui` for hook outcomes and measured
output savings by agent. A pass-through can be intentional. Set `BYKIT_STATS=off`
to disable local recording.

Set `BYKIT_STATS=routing` when viewing local stats for CLI, individual MCP
and batch counts per agent. Hook events are separate so a rewrite and the
resulting CLI invocation count once. See [offline provider checks](bench/provider-turns.md)
for a reproducible test without model calls.

Session auditing is off by default. On an opted-in test computer, choose
**Check sessions** in the local dashboard to compare the current version’s
last 24 hours of direct and batched MCP calls with local Codex history.
Each batch counts once, regardless of item count. The dashboard separates full and partial
text matches in recorded tool output from unverified results. A transcript cannot
show what the model paid attention to. Expand **Matched Codex turns** to see how
many direct calls and batches each turn used, including follow-up pages. Exclude a folder to check
how a large build affected the total. Output reduction compares saved log bytes
with printed bytes. It does not establish a token bill.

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
- `bykit read src/main.rs -s main` prints the declaration's line range once above its plain source. Use `--at 240` when you know a line inside the declaration. Add `--line-numbers` for a number on every line.
- `bykit diff main..HEAD` summarizes changes between two commits. `bykit diff main...HEAD --file src/main.rs` shows the patch from the merge base to `HEAD`.
- `bykit diff --tree` groups changed paths under shared directories. Add `--staged` for the index, or `--all` for an unpaged tree. Use `bykit diff --name-only` for one full path per line.
- `bykit diff -f src/main.rs` is short for `bykit diff --file src/main.rs`. It uses normal paging. Add `--all` to print a long patch in one response with a size header.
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

Request just the form controls and act on them by reference. Substitute the references from the first call.

```sh
bykit page --session app --interactive=form
bykit page --session app --fill-ref '@3=alice' --select-ref '@4=Pro' --click-ref '@5' --interactive=form --changes
```

The second call lists added, updated and removed controls in the same form.
Use `--wait-for CSS` when a result depends on a later network response, or `--flow FILE.json`, `--wait-text`, `--expect` and `--summary` for multi-step checks (see [docs/page-flow.md](docs/page-flow.md)).

</details>

<details>
<summary>Task context, browser flows and persistent reads</summary>

- **Persistent reads** — `bykit daemon --stdio` handles repeated `read`, `find`, `symbol`, `json`, `diff` and read-only SQL queries in one process. The optional [PowerShell client](experiments/daemon/README.md) starts it on demand and replaces it between requests after a linked CLI upgrade or when resident memory exceeds 32 MiB. It exits after 10 idle minutes. Reuse requires the same shell session.

- **Task context (`bykit context`):** `bykit context 'TASK' [PATH ...] [-g GLOB] [--max-files N] [--max-tokens N] [--tokens] [--no-deps]` gathers deterministically ranked files, local snippets, and direct local imports/importers for a task description ([docs/context.md](docs/context.md)).
- **Browser flows, summaries & compact controls:** `bykit page --session NAME` adds `--interactive[=CSS]`, `--changes`, `--click-ref` / `--hover-ref` / `--fill-ref` / `--select-ref`, repeatable `--wait-text` and `--expect`, JSON action files via `--flow FILE.json`, and `--summary`, plus failure-only `--evidence FILE.png` capture for flows and inline assertions ([docs/page-flow.md](docs/page-flow.md)).
- **Opt-in browser MCP (`bykit mcp --browser`):** Exposes `bykit_page` for isolated `http(s)`-only headless sessions inside `bykit mcp`. Conflicts with `--batch-only`; `bykit setup` keeps writing the read-only entry and `bykit doctor` validates `--browser` arguments ([docs/browser-mcp.md](docs/browser-mcp.md)).
- **Log diagnosis (`bykit diagnose`):** `bykit diagnose LOG --root DIR` connects failures in a saved log to short local source excerpts ([docs/diagnose.md](docs/diagnose.md)).
- **Impact & affected checks:** `bykit impact PATH [SCOPE ...]` traces conservative transitive reverse dependencies and related tests, while `bykit impact --symbol NAME [SCOPE ...]` is a separate lexical mode for declarations, likely call sites, and references; `bykit check --affected` expands git-changed files through reverse dependencies and related tests, whereas `bykit check --changed` matches changed file paths directly against configured `paths` globs ([docs/impact.md](docs/impact.md)).
- **Semantic diffs & baseline change reads:** `bykit diff --semantic` summarizes added, removed, and edited declarations across a Git diff; `bykit read FILE --changes` saves an opt-in line-hash baseline on the first `--changes` read (printing the whole file) and prints only changed line hunks on later `--changes` reads (`--changes-scope`, `--changes-reset`; [docs/code-changes.md](docs/code-changes.md)).
- **Additional page inspection & session history:** `bykit page --session NAME --annotate FILE.png` (requires `--session`), `bykit page URL --extract CSS`, and `bykit page --session NAME --back` / `--forward` ([docs/page-tools.md](docs/page-tools.md)).
- **Session benchmarks** — [Compare browser actions and worker startup](https://bykit.bycoda.codes/benchmarks.html#sessions) or [reproduce the fixtures](docs/feature-benchmarks.md).

</details>

## Compare tools

For end-to-end token use, start with the [model session trial](bench/results/agent-trials/2026-12-15-candidate/README.md). It records which tools the models chose, correct answers, refusals, model calls and cache reads. A shorter tool response can still cost more if the model takes another turn.

Across <!--bench:matched.count-->220<!--/bench--> command pairs with equivalent output, median token savings were <!--bench:matched.median-->15.9%<!--/bench-->. This measures command text and output only. Summaries are excluded. Use `bykit stats --ui` to compare your own logged and printed bytes.

See measured examples for [Bykit vs RTK](https://bykit.bycoda.codes/bykit-vs-rtk.html), [ripgrep](https://bykit.bycoda.codes/bykit-vs-ripgrep.html) and [git diff](https://bykit.bycoda.codes/bykit-vs-git-diff.html).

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

### Matched CLI and MCP results

[Windows fixture checks](bench/results/current/windows/perf.json) include three warm MCP workloads checked against sequential CLI calls. See [timings](https://bykit.bycoda.codes/benchmarks.html#mcp).

The [Windows run](bench/results/current/windows/usual.json) compares the release with other tools. For bulk edits, both Bykit modes flush writes, check for concurrent changes and keep rollback copies. Python writes in place or flushes a temporary file per destination. Neither script reports changes or rolls back earlier writes.

Each row compares the same workload on Windows 11 x64. Tokens include the command and captured output. Times are medians of seven trials. Both sides passed the same fixture check. Optional output modes are shown separately and do not replace defaults in the overall figures.

<!--bench:readme-examples-->

| Workload | Comparison tool | Bykit tokens | Other tokens | Bykit time | Other time |
| --- | --- | ---: | ---: | ---: | ---: |
| Find 1,600 matches in 800 files | ripgrep | 28,357 | 41,738 | 51.72 ms | 53.40 ms |
| Read the scripts in package.json | Node.js | 65 | 78 | 14.43 ms | 52.01 ms |
| Read a method with line numbers | Python | 442 | 485 | 16.65 ms | 37.55 ms |
| Read a method with --no-line-numbers | Python | 441 | 485 | 16.64 ms | 37.55 ms |
| Count rows in each SQLite table | SQLite CLI | 23 | 46 | 35.77 ms | 63.29 ms |
| Count added and removed lines in 60 files | Git | 696 | 824 | 71.80 ms | 65.79 ms |
| Read one unified patch | Git | 242 | 234 | 41.12 ms | 38.44 ms |
| Replace text in 800 files with a report | Python in place | 21 | 66 | 765.07 ms | 574.60 ms |
| Replace text in 800 files with a report | Python temp + fsync | 21 | 93 | 765.07 ms | 3,833.69 ms |
| Replace text in 800 files with --quiet | Python in place | 23 | 66 | 839.39 ms | 574.60 ms |

<!--/bench-->

The 60-file comparison checks paths and exact line counts. The patch comparison checks one entire unified diff. Reference rows, including raw logs and summaries, stay out of rankings. See p90 timing, CPU time, peak memory, result coverage and all <!--bench:rows-->859<!--/bench--> rows on Windows, macOS and Linux, including skipped and partial results. [Full comparison matrix](docs/benchmark-tables.md) · [Method and coverage](docs/benchmarks.md) · [Benchmark data (JSON)](site/assets/benchmark-data.json)

<img src="site/assets/bykit-workflows.webp" width="620" alt="Three failures spread across a long terminal log and grouped together in Bykit’s summary.">

[Full results by platform and tool](docs/benchmark-tables.md) · [Reproduce the measurements](docs/benchmarks.md)

</details>

[Command reference](SPEC.md) · [License (MIT)](LICENSE) · [Report an issue](https://github.com/bahadryalcn/bykit/issues)
