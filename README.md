<h1 align="center">
  <a href="https://bykit.bycoda.codes/">
    <picture>
      <source media="(max-width: 600px)" srcset="assets/bykit-mobile.png">
      <img src="assets/bykit.png" width="100%" alt="Bykit by Bycoda — Local CLI and read-only MCP for coding agents">
    </picture>
  </a>
</h1>

**Bykit is an open-source command-line tool and MCP server for AI coding agents.** It runs locally, summarizes long test logs and extracts specific functions, Git changes or database rows. That leaves more room in the context window for Claude Code, Codex and Cursor to work on your code.

The token percentages in this README measure command output unless they say otherwise. What a [whole AI session](#what-about-a-whole-session) uses is a different number.

<p align="center">
  <a href="https://bykit.bycoda.codes/"><strong>Website</strong></a> ·
  <a href="#install"><strong>Install</strong></a> ·
  <a href="#benchmarks"><strong>Benchmarks</strong></a> ·
  <a href="#cli-and-mcp-examples"><strong>Examples</strong></a> ·
  <a href="#mcp-setup"><strong>MCP setup</strong></a> ·
  <a href="https://github.com/bahadryalcn/bykit/releases/latest"><strong>Releases</strong></a>
</p>

## What does Bykit do?

Say three tests fail in a suite of 5,000. Here's how you and your agent can investigate without filling the conversation with thousands of passing tests.

1. **Run the tests.** The Bykit CLI summarizes the failures and saves the full log locally.
2. **Find the cause.** Your agent can search the log and read a single function by name, even in a large file.
3. **Review the fix.** Ask for the Git patch for that file or a summary of changes across the repository.

The CLI works on its own. Connect the [MCP server](#mcp-setup) to give your agent [eight read-only tools](#tools) for code, logs, Git, configuration files and local databases.

## Try it

```sh
npx -y bykit run -- npm test
```

Use Node.js 18+ in a project with a test script, or replace `npm test` with your test command. Bykit prints a summary and the path to the full log. No global install or agent setup required.

## Benchmarks

**<!--bench:matched.median-->15.9%<!--/bench--> fewer tokens of command output at the median** across <!--bench:matched.count-->220<!--/bench--> verified command pairs on Windows, macOS and Linux. Both commands in each pair passed the same result check. Counts include the command and its output.

This is not what you save in an AI session. Prompts, tool schemas, model replies, cache reads and retries are not in these counts.

### What about a whole session?

<!--bench:readme-session-->

In the Bykit 0.4.37 session check, Terra 6.1 at low effort ran eight short tasks once with Bykit and once without.

| Eight tasks | Without Bykit | With Bykit |
| --- | ---: | ---: |
| Total tokens, cache reads included | 310,409 | 281,373 |
| Uncached input plus output | 52,417 | 37,366 |
| Tool calls | 12 | 11 |
| Wall time | 106.6 s | 114.9 s |
| Correct answers | 8/8 | 8/8 |

Total tokens came out 9.35% fewer with Bykit. The log task went from 43,067 to 29,239, because the summary of the log is short. The count task used 14,662 fewer, because the model made a second call without Bykit. The other six tasks differed by 987 tokens or less. The log task accounts for 92% of the uncached saving.

This was the second round. The first, on an earlier build of this version, came out 12.34% more: its short guide had lost the lines for counting and SQL, and the model made extra calls. Those lines are back. The same check on Bykit 0.4.36 came out 4.67% fewer. One run per task varies that much, so none of these figures predicts your sessions.

[All eight tasks](https://bykit.bycoda.codes/benchmarks.html#agent-trials) · [Numeric record](bench/results/ai/0.4.37.quick.json) · [How it was run](bench/release-guard.md#v0437)

<!--/bench-->

<!--bench:readme-long-->

Claude ran a longer check on Bykit 0.4.34: six tasks in a generated project with sixteen modules, at low effort. Each ran once with Bykit as `bykit setup --global` installs it and once without.

| Six long tasks | Without Bykit | With Bykit | Change |
| --- | ---: | ---: | ---: |
| Haiku 5.5 | 1,055,933 | 836,528 | 20.8% fewer |
| Sonnet 5.6 | 602,483 | 633,467 | 5.1% more |
| Opus 5.6 | 552,904 | 498,982 | 9.8% fewer |
| All three | 2,211,320 | 1,968,977 | 11.0% fewer |

These are total tokens, cache reads included. Both sides answered all 18 correctly. Sonnet 5.6 used more tokens with Bykit. Single tasks ranged from 49.0% fewer to 44.7% more, and the largest saving came from a run in which the model never called Bykit itself. One run per task cannot prove a saving.

[Numeric record](bench/results/ai/0.4.34.claude-long.json) · [Tasks and scoring](docs/ai-compare.md#long-sessions)

<!--/bench-->

### When Bykit helps, and when it does not

Bykit helps when the plain command would print far more than the agent needs: a large log or test run, tracing a symbol to its definition and callers, or a wide search across many files. It gains nothing when the agent would finish with one short command anyway, such as reading a small config file. Extra calls can cost more than they save. In the repair task above, the agent made more tool calls with Bykit, and one of them failed. General savings across whole sessions are not yet demonstrated.

### Command output by task

[![Windows token counts for search, package scripts, SQLite, diff stats and one patch. See the data table below.](assets/readme-benchmarks.svg)](https://bykit.bycoda.codes/benchmarks.html#by-command)

For 1,600 matches in 800 files, Bykit <!--bench:version-->0.4.37<!--/bench--> used **<!--bench:search.bykit.tokens-->28,357<!--/bench--> tokens** and ripgrep used **<!--bench:search.other.tokens-->41,738<!--/bench-->**. Git used fewer tokens for one complete patch. Each row has its own scale.

[All <!--bench:rows-->865<!--/bench--> rows](https://bykit.bycoda.codes/benchmarks.html#matrix) · [CLI vs MCP](https://bykit.bycoda.codes/benchmarks.html#mcp) · [Methodology](docs/benchmarks.md) · [Download JSON](site/assets/benchmark-data.json)

<details>
<summary>Windows data table · token counts and median timings</summary>

Each row compares the same workload on Windows Server 2025 x64, on a GitHub-hosted runner. Its disk is slow to sync, which `bykit replace` and the fsync script wait for in every file. Tokens include the command and captured output. Times are medians of seven trials. Both sides passed the same fixture check. Optional output modes are shown separately and do not replace defaults in the overall figures.

<!--bench:readme-examples-->

| Workload | Comparison tool | Bykit tokens | Other tokens | Bykit time | Other time |
| --- | --- | ---: | ---: | ---: | ---: |
| Find 1,600 matches in 800 files | ripgrep | 28,357 | 41,738 | 37.16 ms | 42.15 ms |
| Read the scripts in package.json | Node.js | 65 | 78 | 5.85 ms | 35.61 ms |
| Read a method with line numbers | Python | 442 | 485 | 7.68 ms | 20.29 ms |
| Read a method with --no-line-numbers | Python | 441 | 485 | 7.55 ms | 20.29 ms |
| Count rows in each SQLite table | SQLite CLI | 23 | 46 | 17.07 ms | 24.35 ms |
| Count added and removed lines in 60 files | Git | 696 | 824 | 43.22 ms | 31.04 ms |
| Read one unified patch | Git | 242 | 234 | 22.79 ms | 16.93 ms |
| Replace text in 800 files with a report | Python in place | 21 | 66 | 5,803.32 ms | 324.17 ms |
| Replace text in 800 files with a report | Python temp + fsync | 21 | 93 | 5,803.32 ms | 5,516.41 ms |
| Replace text in 800 files with --quiet | Python in place | 23 | 66 | 6,436.04 ms | 324.17 ms |

<!--/bench-->

The [Windows run](bench/results/current/windows/usual.json) compares the release with other tools. For bulk edits, both Bykit modes flush writes, check for concurrent changes and keep rollback copies. Python writes in place or flushes a temporary file per destination. Neither script reports changes or rolls back earlier writes.

[Full comparison matrix](docs/benchmark-tables.md) · [Reproduce the measurements](docs/benchmarks.md)

</details>

### How much does a test log shrink?

[Replaying real logs](https://bykit.bycoda.codes/benchmarks.html#run-logs) measures **output tokens only**. Large logs dominate the total. Short logs can grow. These summaries omit detail, so they stay out of the comparison above.

<!--bench:readme-runs-->
| Log sample | Runs | Full log tokens | Summary tokens | Change |
| --- | ---: | ---: | ---: | ---: |
| All logs | 43 | 226,193 | 8,457 | -96.3% |
| Excluding the three largest | 40 | 36,942 | 7,217 | -80.5% |

In [this Windows and macOS sample](site/assets/run-sample.json) (Bykit 0.4.30, 2026-12-17), 17 summaries were shorter and 26 were longer. The longer ones added 163 tokens in total.
<!--/bench-->

<details>
<summary>See how Bykit condenses a 5,000-test run</summary>

[![Bykit groups three failures from 5,000 synthetic tests and saves the full log locally.](site/assets/test-log.svg)](https://bykit.bycoda.codes/)

In this [synthetic Windows example](bench/results/current/windows/log.json), the summary used <!--bench:log.reduction-->99.85%<!--/bench--> fewer tokens than the full log. It kept the three errors, test names, totals and exit code. This compares the output of two commands, not two AI sessions.

</details>

**[Earlier agent session trials](bench/results/agent-trials/2026-12-15-candidate/README.md)** · In one trial, all five comparable sessions with the SQL guide used more total tokens than the controls without Bykit. [Later SQL trials](bench/results/agent-trials/2026-12-16-terra-hydrogen-profile/README.md) recorded fewer model calls, but tool choice and cache hits varied. These small samples cannot predict a change in your bill.

## CLI and MCP examples

After [installing Bykit](#install), try these lookups in this repository. The CLI and MCP examples answer the same questions.

| Question | CLI | MCP tool and arguments |
| --- | --- | --- |
| Where does the program start? | `bykit find 'fn main' src/main.rs` | `bykit_find` `{"pattern":"fn main","paths":["src/main.rs"]}` |
| What does that function do? | `bykit read src/main.rs -s main` | `bykit_read` `{"path":"src/main.rs","symbol":"main"}` |
| What changed in that file? | `bykit diff --file src/main.rs` | `bykit_diff` `{"file":"src/main.rs"}` |
| Which version is in the manifest? | `bykit json Cargo.toml package.version` | `bykit_json` `{"file":"Cargo.toml","query":"package.version"}` |

- `bykit log worker.log` groups repeated diagnostics and shows the first occurrence, count and last line. Add `--all` for individual hits, up to 2,000.
- `bykit sql orders.db --discover` lists SQLite columns and samples short labels such as order statuses. Use `--schema` for definitions only. When the columns and labels are known, calculate related totals in one SELECT.
- `bykit find -c -e TODO -e FIXME -- src` counts files, matching lines and matches separately for each pattern.

**For agents** · Use the matching tool for one lookup. Group independent requests in `bykit_batch`. If only batch is loaded, send one item. If MCP is unavailable, use the CLI. [MCP request examples](docs/mcp.md) · [CLI reference](SPEC.md)

## Tools

- `bykit_find` - Search one or more `paths` for a regex or literal `pattern`. Set `count: true` for counts per file.
- `bykit_read` - Read a file by `path`. Use `lines` for a range or `at` for the declaration around a line number.
- `bykit_symbol` - Find declarations by `name` across source files. Request `body: true` when you need the implementation.
- `bykit_json` - Read a key from a JSON, YAML or TOML `file`. Set `keys: true` to see which keys a `query` can select.
- `bykit_sql` - Query a SQLite `database`, CSV or JSONL file with read-only SQL. For CSV and JSONL, try a `query` like `SELECT count(*) FROM data`.
- `bykit_diff` - Inspect Git changes relative to a `base` revision. Use `staged: true` for staged changes or `file` for one patch.
- `bykit_log` - Search saved log `paths`. Use `query` to rank relevant lines or `match` when you have a regular expression.
- `bykit_batch` - Run independent lookups in one call. Each item in `requests` requires a `cmd` and the arguments for that command.

## MCP setup

`bykit mcp` exposes the eight tools above over stdio by default. They run on the machine hosting the MCP client. Commands that execute programs or edit files belong to the CLI.

For an MCP client that supports `mcpServers`, this pinned configuration starts Bykit with Node.js 18+.

```json
{
  "mcpServers": {
    "bykit": {
      "command": "npx",
      "args": ["-y", "bykit@0.4.37", "mcp"]
    }
  }
}
```

Start a new session in this repository and ask “Use Bykit to find the definition of `main` in `src/main.rs`.” For a different working directory, append `"--cwd", "/absolute/project/path"` to `args`. Choose one setup method per client to avoid duplicate registrations. See the [MCP guide](docs/mcp.md) for example requests.

## Install

[Bycoda](https://bycoda.codes/en/) includes the CLI. To use it separately, install [Bykit from npm](https://www.npmjs.com/package/bykit) with Node.js 18 or newer.

```sh
npm install -g bykit --allow-scripts=bykit
bykit --version
```

When npm permits install scripts, a direct global install configures detected agents. Start a new agent session to load the MCP tools, supported hooks and instructions. Claude Code uses the CLI and gets the MCP server only with `--mcp`. If scripts were blocked or you added an agent later, run `bykit setup --global`. Local dependencies and `npx` skip setup.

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
npm install -g https://github.com/bahadryalcn/bykit/releases/download/v0.4.37/bykit-0.4.37.tgz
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

The scripts download the release archive for your system, check it against `SHA256SUMS`, replace any `bykit` already on your `PATH` (or install to `~/.local/bin` / `%LOCALAPPDATA%\Programs\bykit`), and run `bykit setup --global` for coding agents already detected on your machine. Set `BYKIT_NO_SETUP=1` to install the binary only, `BYKIT_VERSION` for another version, or `BYKIT_INSTALL_DIR` for another folder. Run `bykit update` to update later, or `bykit update --auto on` to have it checked once a day. A terminal install asks this once; `BYKIT_AUTO_UPDATE=1` or `0` answers it in advance. Browser commands use installed Chrome, Edge, or Chromium.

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

Run `bykit setup --dry-run` inside a repo to preview changes. Run `bykit setup` to connect detected agents in that repo, then `bykit doctor` to check the configuration. The shell and PowerShell installers already configure detected agents globally.

[Agent guide](https://bykit.bycoda.codes/coding-agents.html) · [Browser testing](https://bykit.bycoda.codes/browser-testing.html) · [All commands](https://bykit.bycoda.codes/commands.html)

<details>
<summary>Project and global setup, backups and uninstall</summary>

`bykit setup` registers MCP tools, installs supported hooks and adds a marked instruction block (`<!-- bykit:start --> ... <!-- bykit:end -->`). For Claude Code it adds the MCP server only with `--mcp`, because a registered server costs about 870 tokens in every model turn. An entry that is already there is kept. It backs up existing files to the local Bykit state directory and prints the paths it creates or updates. The agent chooses which tool to call.

For Claude Code the hook also shortens long shell and `Grep` output before the model reads it: repeated folders and file names are written once, and every path, line number and text stays.

The hook rewrites a command only when the result can be trusted to say the same. A rewritten `grep -r` lists binary matches and names the ignored paths it did not search (add `--no-ignore` to include them), a rewritten `rg` leaves hidden files out as `rg` does, and `git diff REV` is rewritten only for `HEAD` and its ancestors.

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

Opt-out flags work in both modes: `--no-instructions`, `--no-hooks`, `--no-mcp`, `--no-skill` (project-only). Usage statistics are stored locally. [Skill guide](skills/bykit/SKILL.md) · [Setup and statistics reference](SPEC.md)

</details>

<details>
<summary>Plugins, MCP Bundle and standalone npx launcher</summary>

The Cursor plugin provides the MCP server and skill. Both Cursor and Claude Code
require the `bykit` executable on PATH.

With Bykit installed on your PATH, Claude Code can also load the skill and hooks from this checkout using `claude --plugin-dir .`. Choose one setup method to avoid duplicate hooks. The marketplace installs the [standalone plugin](plugins/bykit) and requires Node.js on PATH. For a native setup without a launcher, use `bykit setup --agent claude --mcp`.

```text
/plugin install bykit --marketplace bahadryalcn/bykit
```

For a desktop client, [download the MCP Bundle](https://github.com/bahadryalcn/bykit/releases/latest) and check its SHA-256 against `SHA256SUMS` before opening the `.mcpb` file. The bundle includes native binaries for Windows x64 and macOS and Linux on x64 and ARM64. The release workflow verifies the published bundle against `server.json` before submitting the [MCP Registry entry](https://registry.modelcontextprotocol.io/v0.1/servers/io.github.bahadryalcn%2Fbykit/versions/latest).

To use the release archive instead of the npm package, configure this pinned, script-free launcher.

```json
{
  "mcpServers": {
    "bykit": {
      "command": "npx",
      "args": ["-y", "https://github.com/bahadryalcn/bykit/releases/download/v0.4.37/bykit-mcp-0.4.37.tgz"]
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
gh release download v0.4.37 -p 'bykit-v0.4.37.mcpb' -p SHA256SUMS -D target/grok-release
python3 .github/scripts/build-npx.py target/grok-release/bykit-v0.4.37.mcpb
python3 .github/scripts/test-npx.py target/grok-release/bykit-mcp-0.4.37.tgz
```

By default `bykit mcp` exposes eight read-only tools. Use `bykit mcp --batch-only` to expose only `bykit_batch` with all seven request types. Opt into `bykit mcp --browser` to expose `bykit_page` for isolated headless `http(s)` sessions (see [docs/browser-mcp.md](docs/browser-mcp.md)). Measure startup with `python bench/mcp_startup.py bykit`.

</details>

Read the [MCP guide](docs/mcp.md) for tested request examples, SQL profiles, paging, workspace roots and server updates. Use `bykit stats --ui` to compare saved log bytes with printed bytes on your machine.

<details>
<summary>Local statistics and opt-in session checks</summary>

Use `bykit stats --since 7d` or `bykit stats --ui` for hook outcomes and measured
output sizes by agent. A pass-through can be intentional. Set `BYKIT_STATS=off`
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

</details>

## What you can do

`bykit rg` is an alias for `bykit find`. Try `bykit rg -n 'parse|render' src` or `bykit rg -c TODO src` for matching lines per file. Both use Bykit's search flags, paging and output format. They work without installing ripgrep and leave the system `rg` command alone. `find` respects ignore files (`--no-ignore` searches them too). `replace` changes text files only and names the matching files it left because they are binary or not UTF-8. `bykit json --set` changes only the edited text of a JSON, YAML or TOML file.

| What you need | Command |
| --- | --- |
| Read one function in a large file | `bykit read src/routes.ts --symbol registerRoutes` |
| Read two known files in one call | `bykit read src/routes.ts src/auth.ts` |
| Find its callers | `bykit refs registerRoutes src` |
| Review one file in a large diff | `bykit diff main...HEAD --file src/routes.ts` |
| Spot missing environment keys without printing values | `bykit env .env --compare .env.example` |
| Check the running app for console errors | `bykit page http://localhost:3000 --console` |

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
- **Trace a symbol** with `bykit inspect computeTax src`. See its body, imports, likely callers and impact in one command. Use `--all` to expand the report. A name that nothing declares, but that one source file has, shows that file.
  For short JS/TS helpers and referenced numeric or boolean JSON settings, use `bykit inspect computeTax -d src config`. Only files inside the selected scope are eligible.
- **Impact & affected checks:** `bykit impact PATH [SCOPE ...]` traces conservative transitive reverse dependencies and related tests, while `bykit impact --symbol NAME [SCOPE ...]` is a separate lexical mode for declarations, likely call sites, and references; `bykit check --affected` expands git-changed files through reverse dependencies and related tests, whereas `bykit check --changed` matches changed file paths directly against configured `paths` globs ([docs/impact.md](docs/impact.md)).
- **Semantic diffs & baseline change reads:** `bykit diff --semantic` summarizes added, removed, and edited declarations across a Git diff; `bykit read FILE --changes` saves an opt-in line-hash baseline on the first `--changes` read (printing the whole file) and prints only changed line hunks on later `--changes` reads (`--changes-scope`, `--changes-reset`; [docs/code-changes.md](docs/code-changes.md)).
- **Additional page inspection & session history:** `bykit page --session NAME --annotate FILE.png` (requires `--session`), `bykit page URL --extract CSS`, and `bykit page --session NAME --back` / `--forward` ([docs/page-tools.md](docs/page-tools.md)).
- **Session benchmarks** — [Compare browser actions and worker startup](https://bykit.bycoda.codes/benchmarks.html#sessions) or [reproduce the fixtures](docs/feature-benchmarks.md).

</details>

## Compare tools

Compare the same workloads in [Bykit vs RTK](https://bykit.bycoda.codes/bykit-vs-rtk.html), [ripgrep](https://bykit.bycoda.codes/bykit-vs-ripgrep.html) and [git diff](https://bykit.bycoda.codes/bykit-vs-git-diff.html).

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

---

<p align="center">
  <a href="https://bykit.bycoda.codes/"><img src="site/assets/bykit-icon-512.png" width="56" alt="Bykit"></a><br>
  <strong>Bykit</strong> by <a href="https://bycoda.codes/en/">Bycoda</a><br>
  <a href="https://bykit.bycoda.codes/commands.html">Commands</a> ·
  <a href="#agent-setup-global-or-project-only">Agent setup</a> ·
  <a href="SPEC.md">Specification</a> ·
  <a href="LICENSE">MIT license</a> ·
  <a href="https://github.com/bahadryalcn/bykit/issues">Report an issue</a>
</p>
