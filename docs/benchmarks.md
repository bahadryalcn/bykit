# Bykit benchmarks

## Read the matrix

[Full results](benchmark-tables.md) · [Benchmark data (JSON)](../site/assets/benchmark-data.json)

Each row includes the tool variant, fixture scale, tokens, median time, and p90 time where available. Coverage checks depend on the task, such as retained facts, byte-for-byte file edits, or valid screenshot files. Use complete results from the same workload and environment for direct comparisons. The matrix also retains partial, failed, and unavailable rows with their reported checks or reasons.

The Windows comparisons use the same installed Microsoft Edge executable for overlapping browser tests, including Playwright CLI 0.1.25. The supplementary Windows CLI cases use yq 4.54.3, fd 10.5.2 with the sd v1.1.0 release binary, and ast-grep 0.51.3. That sd binary reports `sd 1.0.0` through `--version`, which is the value recorded in the benchmark data. The tokf 0.2.54 comparison runs with Linux Bykit on WSL2 Ubuntu 26.04 against baselines from the same environment.

The runs compare Bykit against directly comparable Windows agents—[RTK OSS 1.3.0](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), [agent-browser 0.45.0](https://github.com/vercel-labs/agent-browser/releases/tag/v0.45.0), and Playwright CLI 0.1.25—as well as standard CLIs and scripting baselines. Tokens include the command and captured stdout and stderr, counted with `tiktoken` `o200k_base`.

The standard CLI runs use 20 timed samples after three warmups. Agent CLI runs use 15 after two warmups. The largest rename and port release use eight samples each, servers and readiness polling use ten, real test runners use seven, and cold browser cases use five. The open-browser latency rows use 30 runs and report time only. Arms take turns within a workload. P90 uses that workload's timed samples. Fixture timings vary with the machine and input.

## Command coverage

The table maps Bykit’s commands to benchmarked workflows and related tools. Unmeasured workflows have no speed or token claim.

The harness checks for `hyperfine` during environment discovery. Its separate timing workflow is unmeasured.

| Bykit commands | Workflows in the suite | Related tools and unmeasured workflows |
| --- | --- | --- |
| `map`, `deps`, `find`, `read`, `symbol` | All search matches, source outline, single-file declaration, and line reads | ripgrep and grep for search, ast-grep for structural matches. RTK can compact search or display files. `map`, `deps`, `symbol`, paging, and other read modes are unmeasured in this matrix. |
| `edit`, `replace`, `mv` | Exact patches and cross-file renames, checked against expected file bytes | Patch tools, sed, fd and sd, Python, and Node scripts. File moves with `mv`, including `--refs`, are unmeasured. |
| `diff`, `history` | List changed files | Git diff, `git log`, and RTK. Targeted file diffs and `history` (`--lines`, `--blame`) are unmeasured. |
| `json`, `sql`, `env` | Read package scripts, compare and update locale keys, change YAML and TOML values, query SQLite and count table rows | jq, yq, SQLite CLI, parser scripts, and RTK’s JSON view. SQLite schema, CSV/JSONL export, and secret-safe `.env` audits (`env`) are unmeasured. |
| `run`, `check`, `log` | Summarize test logs and selected test, compiler, and lint commands | Raw runner output, RTK and tokf filters. Named `check` tasks and saved-log `log` scans are unmeasured in this matrix. |
| `page`, `shot` | Click and inspect text or console output, inspect accessibility and network output, and capture four screenshot variants | agent-browser and Playwright CLI provide snapshots, browser actions, and screenshots. `--evidence`, `--click-ref`, and local PNG crop or comparison are unmeasured. |
| `port`, `serve`, `wait`, `http` | Inspect and stop a listener, serve files to the first HTTP response, poll for HTTP readiness | Platform process tools, static servers, and curl or Python polling. Loopback `http` probes and other wait targets are unmeasured. |
| `batch`, `mcp` | Multi-query batch reads and stdio MCP server are unmeasured | `batch` runs multiple read-only queries in one process; `mcp` exposes core tools over stdio MCP. |
| `init`, `hook`, `stats` | Setup and usage-statistics workflows are unmeasured | Bykit has `init --skill`, an opt-in `hook install` for Claude Code, and local `stats`. RTK and tokf have filter integrations and savings tracking. Playwright CLI offers skill installation. |
| `ask`, `help` | The configured decision command and help output are unmeasured | `ask` sends typed requests to your configured program. `help` lists available options. |

[Bykit command reference](../SPEC.md) · [RTK](https://github.com/rtk-ai/rtk) · [tokf](https://tokf.net/docs/getting-started/) · [agent-browser](https://agent-browser.dev/commands) · [Playwright CLI](https://playwright.dev/docs/getting-started-cli)

## Reproduce

Run from the repository root with Python 3.12+, `tiktoken`, the named tools, and an installed Chromium browser. Substitute paths to the executables and the Node entry point for the Playwright CLI.

```powershell
python bench/compare.py --scale both --runs 20 --warmup 3 --bykit BYKIT_EXE --browser EDGE_EXE --out standard.md --json standard.json
python bench/compare_rivals.py --scale both --runs 15 --warmup 2 --browser-runs 5 --tests 300 --bykit BYKIT_EXE --rtk RTK_EXE --agent-browser AGENT_BROWSER_EXE --browser EDGE_EXE --out rivals.md --json rivals.json
python bench/compare_extra.py --bykit BYKIT_EXE --playwright-cli PLAYWRIGHT_CLI_ENTRY --browser EDGE_EXE --out playwright.json
python bench/compare_extra.py --bykit BYKIT_EXE --windows-tools EXTRACTED_WINDOWS_TOOLS --out windows-tools.json
```

For the specialized Windows tests, give `--windows-tools` a directory containing the extracted yq, fd, sd, and ast-grep binaries. Run the tokf suite in WSL2 with the Linux binaries.

```bash
python3 bench/compare_extra.py --bykit LINUX_BYKIT --tokf LINUX_TOKF --rtk LINUX_RTK --suite 'tokf (WSL2)' --out tokf-wsl2.json
```

Use the reports to regenerate the GitHub table and the site data. The environment label and date should describe your run.

```powershell
python bench/publish_matrix.py --report standard standard.json standard.md --report rivals rivals.json rivals.md --supplement playwright.json --supplement windows-tools.json --supplement tokf-wsl2.json --measured-at 2026-12-05 --environment 'Windows 11 x64 and WSL2 Ubuntu 26.04' --out-json site/assets/benchmark-data.json --out-md docs/benchmark-tables.md
```

The benchmark generates fixtures in temporary directories. [Benchmark setup](../bench/README.md) · [Historical results](../bench/results/README.md)
