# Bykit benchmarks

## Read the matrix

[Full results](benchmark-tables.md) · [Benchmark data (JSON)](../site/assets/benchmark-data.json)

Each row includes the tool variant, fixture scale, tokens, median time, p90 time, CPU time and peak memory where available. Coverage checks depend on the task, such as retained facts, byte-for-byte file edits, or valid screenshot files. Use complete results from the same workload and environment for direct comparisons. The matrix also retains partial, failed, and unavailable rows with their reported checks or reasons.

## CPU time and memory

Every process a timed run starts is measured together with its children, through the same launcher that takes the time. A run is all the calls of one arm, such as the six `agent-browser` calls of one probe:

- **Windows:** every call of a run starts suspended inside one job object for that run (nested in any job the harness runs in), then resumes. A background daemon that a call starts, such as agent-browser's or Playwright CLI's browser session, stays in that job, so its work for the later calls counts too. CPU time is the job's total user + kernel time. Peak memory is the job's largest peak private commit of one process.
- **macOS and Linux:** the harness reaps the call with `wait4`, which reports `ru_utime + ru_stime` and `ru_maxrss` (the largest peak resident set of one process) for the call and the children it waited for. `wait4` misses every process that nobody in the call's tree waits for: a daemon that detaches, such as agent-browser's, Playwright CLI's or the browser of `bykit page --session`, and children still running when their parent exits, such as Chrome's helper processes when the browser process exits first. The harness adds those itself. Each call's environment carries a tag for its run, and every 20 ms a sampler thread lists all processes and reads the ones that carry the tag or descend from one that does, with `proc_pid_rusage` on macOS and `/proc` on Linux. It reads a process's own CPU time apart from the time of the children it has reaped, so each process counts once: an exited child counts through its parent's reaped time once that has grown by as much, and on its own when no tracked parent ever reaps it. Peak memory also takes the largest resident set sampled from those processes: `VmHWM`, the process's own peak, on Linux, and the largest sampled resident size on macOS. Linux charges a child's `ru_maxrss` with the memory of the process that forked it (the harness, about 110 MB), so Linux peak memory comes from a second run in which GNU `time` starts every command; that run's times are not used.

CPU time is the mean of the timed runs, because Windows counts CPU time in 15.6 ms clock ticks and a median would round short calls to 0 or one tick. Peak memory is the median. Private commit (Windows) and resident set (macOS, Linux) are different measures, so compare memory within one platform. On macOS and Linux, what the sampler adds is a lower bound: a process that init or launchd reaps loses the CPU time of its last 20 ms, a process that leaves the tree and exits between two samples is missed, Linux reports CPU time in 10 ms clock ticks, and a macOS resident set peak shorter than 20 ms can be missed. `python bench/benchenv.py selftest` checks the method with a double-forked daemon that burns a known amount of CPU time and holds 200 MB. A run counts only the processes it started, and a daemon that keeps running after a run ends counts only until then. Results measured before this sampler, up to the bykit 0.4.1 runs, have no CPU time or memory for the daemon arms on macOS and Linux, and their other browser rows there leave out the Chrome helpers that outlive the browser process. Setup, cleanup and correctness checks run outside the measurement.

## Environments

The Windows comparisons use the same installed Microsoft Edge executable for overlapping browser tests, including Playwright CLI 0.1.25. The supplementary Windows CLI cases use yq 4.54.3, fd 10.5.2 with the sd v1.1.0 release binary, and ast-grep 0.51.3. That sd binary reports `sd 1.0.0` through `--version`, which is the value recorded in the benchmark data. macOS runs on an Apple M5 Pro with Google Chrome. Linux runs in the `bench/Dockerfile.linux` image (Debian trixie, Chromium) inside the WSL2 VM of the Windows machine, never at the same time as the Windows runs; the tokf 0.2.54 comparison runs there too.

The runs compare Bykit against directly comparable agent tools—[RTK 1.3.0](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), [agent-browser 0.45.0](https://github.com/vercel-labs/agent-browser/releases/tag/v0.45.0), and Playwright CLI 0.1.25—as well as standard CLIs and scripting baselines. Tokens include the command and captured stdout and stderr, counted with `tiktoken` `o200k_base`.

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
python bench/compare_extra.py --bykit BYKIT_EXE --windows-tools EXTRACTED_WINDOWS_TOOLS --runs 20 --out windows-tools.json
python bench/ab.py OLD_BYKIT_EXE BYKIT_EXE --browser EDGE_EXE --out ab.md --json ab.json
```

For the specialized Windows tests, give `--windows-tools` a directory containing the extracted yq, fd, sd, and ast-grep binaries. Run the same `compare.py`, `compare_rivals.py` and `ab.py` commands on macOS, and in the Linux image (`bench/linux.sh all`), where the tokf suite runs too:

```bash
python bench/compare_extra.py --bykit "$BYKIT" --tokf "$(command -v tokf)" --rtk "$(command -v rtk)" --suite tokf --runs 10 --out tokf.json
```

Use the reports to regenerate the GitHub table and the site data. Prefix a suite or supplement with `windows:`, `macos:` or `linux:` to tag its rows; list Windows first, since the first report's tool versions are kept. The environment label and date should describe your run.

```powershell
python bench/publish_matrix.py --report "windows:Usual tools" standard.json standard.md --report "windows:Agent tools" rivals.json rivals.md --supplement windows:playwright.json --supplement windows:windows-tools.json --report "macos:Usual tools" mac-standard.json mac-standard.md --report "macos:Agent tools" mac-rivals.json mac-rivals.md --report "linux:Usual tools" linux-standard.json linux-standard.md --report "linux:Agent tools" linux-rivals.json linux-rivals.md --supplement linux:tokf.json --measured-at 2026-12-06 --environment 'Windows 11 x64, macOS (Apple M5 Pro) and Linux (Docker on WSL2)' --out-json site/assets/benchmark-data.json --out-md docs/benchmark-tables.md
```

Then rewrite the figures that README.md, the website and `llms.txt` quote from that data. CI runs it with `--check` and fails when a quoted figure differs from the data, or when the data no longer supports a claim the text makes.

```powershell
python bench/headlines.py
```

The benchmark generates fixtures in temporary directories. [Benchmark setup](../bench/README.md) · [Historical results](../bench/results/README.md)
