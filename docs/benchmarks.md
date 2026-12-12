# Bykit benchmarks

## Read the matrix

[Full results](benchmark-tables.md) · [Benchmark data (JSON)](../site/assets/benchmark-data.json)

**Matched** rows passed a shared output check with at least one other tool on the same platform, suite, workload and scale. Head-to-head comparisons use the first designated Bykit command in the fixture. A faster or smaller response never changes that choice. A failed baseline leaves the comparison empty.

**Reference** rows retain the original measurements. Coverage describes the check that ran. A score of 100% can mean that all requested filenames appeared somewhere in a patch. It cannot establish that two commands supplied the same information. The JSON fields `outputScope`, `check`, `eligible` and `baseline` explain each decision. Failed, partial and unavailable rows remain visible in Raw data.

### What counts as the same result

| Task | Check required for comparison |
| --- | --- |
| Changed paths | Exactly the changed relative paths, with no extras or duplicates. Expand tokf's folder tree and ignore its replay hint only during validation. The Windows preview includes Bykit `diff --name-only`. Earlier runs lack that command. |
| Change counts | Each full path paired with its own added and removed line counts. Bykit's grouped output and Git's `--numstat` are parsed separately. |
| Unified patch | One tracked file with matching headers, hunks, context and edits. A character-count header is ignored only during verification. |
| Search and source | Exact path and line pairs, or one full method in order. Previews, ignored dependencies and name-only outline checks stay separate. |
| JSON and SQLite | The scripts object, sorted missing keys, ordered session records including IDs, or table names paired with counts. |
| Writes | Expected file bytes including comments and line endings. The editor simulation stays unranked. |
| Processes | The listener stops accepting connections. Polling intervals, startup log excerpts and PID substring checks are reference data. |
| Logs, tests and browser | Selected facts, PNG counts and unchecked latency cannot establish the same response. These are reference data. |
| MCP and CLI | Each batch item must match its own CLI output in order. Transport headings and navigation footers count toward tokens. Warm server timings exclude server startup. |

The 693 archived rows retain their original scores and measurements. The original output is unavailable for stricter rechecks. Historical byte checks and port release checks still qualify where two tools passed. The additional Windows suite uses Bykit 0.4.20 on a shared machine with seven timed runs and two warmups, except for the large rename which has one warmup. A score of 9/9 includes the two warmups. Times exclude warmups. CPU and memory headlines use the same pairs with positive readings for both metrics. Zero CPU ticks on Windows cannot support a ratio.

## CPU time and memory

Every process a timed run starts is measured together with its children, through the same launcher that takes the time. A run is all the calls of one arm, such as the six `agent-browser` calls of one probe:

- **Windows:** every call of a run starts suspended inside one job object for that run (nested in any job the harness runs in), then resumes. A background daemon that a call starts, such as agent-browser's or Playwright CLI's browser session, stays in that job, so its work for the later calls counts too. CPU time is the job's total user + kernel time. Peak memory is the job's largest peak private commit of one process.
- **macOS and Linux:** the harness reaps the call with `wait4`, which reports `ru_utime + ru_stime` and `ru_maxrss` (the largest peak resident set of one process) for the call and the children it waited for. `wait4` misses every process that nobody in the call's tree waits for: a daemon that detaches, such as agent-browser's, Playwright CLI's or the browser of `bykit page --session`, and children still running when their parent exits, such as Chrome's helper processes when the browser process exits first. The harness adds those itself. Each call's environment carries a tag for its run, and every 20 ms a sampler thread lists all processes and reads the ones that carry the tag or descend from one that does, with `proc_pid_rusage` on macOS and `/proc` on Linux. It reads a process's own CPU time apart from the time of the children it has reaped, so each process counts once: an exited child counts through its parent's reaped time once that has grown by as much, and on its own when no tracked parent ever reaps it. Peak memory also takes the largest resident set sampled from those processes: `VmHWM`, the process's own peak, on Linux, and the largest sampled resident size on macOS. Linux charges a child's `ru_maxrss` with the memory of the process that forked it (the harness, about 110 MB), so Linux peak memory comes from a second run in which GNU `time` starts every command; that run's times are not used.

CPU time is the mean of the timed runs, because Windows counts CPU time in 15.6 ms clock ticks and a median would round short calls to 0 or one tick. Peak memory is the median. Private commit (Windows) and resident set (macOS, Linux) are different measures, so compare memory within one platform. On macOS and Linux, what the sampler adds is a lower bound: a process that init or launchd reaps loses the CPU time of its last 20 ms, a process that leaves the tree and exits between two samples is missed, Linux reports CPU time in 10 ms clock ticks, and a macOS resident set peak shorter than 20 ms can be missed. `python bench/benchenv.py selftest` checks the method with a double-forked daemon that burns a known amount of CPU time and holds 200 MB. A run counts only the processes it started, and a daemon that keeps running after a run ends counts only until then. Results measured before this sampler, up to the bykit 0.4.1 runs, have no CPU time or memory for the daemon arms on macOS and Linux, and their other browser rows there leave out the Chrome helpers that outlive the browser process. Setup, cleanup and correctness checks run outside the measurement.

## Environments

The Windows comparisons use the same installed Microsoft Edge executable for overlapping browser tests, including Playwright CLI 0.1.25. The supplementary Windows CLI cases use yq 4.54.3, fd 10.5.2 with the sd v1.1.0 release binary, and ast-grep 0.51.3. That sd binary reports `sd 1.0.0` through `--version`, which is the value recorded in the benchmark data. macOS runs on an Apple M5 Pro with Google Chrome. The 0.4.3 Linux archive ran in the `bench/Dockerfile.linux` image (Debian trixie, Chromium) inside the WSL2 VM of the Windows machine, including the archived tokf 0.2.54 comparison. The 0.4.20 Linux checks use Ubuntu 26.04 on WSL2.

The runs compare Bykit against directly comparable agent tools—[RTK 1.3.0](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), [agent-browser 0.45.0](https://github.com/vercel-labs/agent-browser/releases/tag/v0.45.0), and Playwright CLI 0.1.25—as well as standard CLIs and scripting baselines. Tokens include the command and captured stdout and stderr, counted with `tiktoken` `o200k_base`.

The standard CLI runs use 20 timed samples after three warmups. Agent CLI runs use 15 after two warmups. The largest rename and port release use eight samples each, servers and readiness polling use ten, real test runners use seven, and cold browser cases use five. The open-browser latency rows use 30 runs and report time only. Arms take turns within a workload. P90 uses that workload's timed samples. Fixture timings vary with the machine and input.

## Command coverage

The table maps Bykit’s commands to benchmarked workflows and related tools. Unmeasured workflows have no speed or token claim.

The harness checks for `hyperfine` during environment discovery. Its separate timing workflow is unmeasured.

| Bykit commands | Workflows in the suite | Related tools and unmeasured workflows |
| --- | --- | --- |
| `map`, `deps`, `find`, `read`, `symbol` | All search matches, source outline, single-file declaration, and line reads | ripgrep and grep for search, ast-grep for structural matches. RTK can compact search or display files. `map`, `deps`, `symbol`, paging, and other read modes are unmeasured in this matrix. |
| `edit`, `replace`, `mv` | Exact patches and cross-file renames, checked against expected file bytes | Patch tools, sed, fd and sd, Python, and Node scripts. File moves with `mv`, including `--refs`, are unmeasured. |
| `diff`, `history` | List paths, count changes by path or inspect one unified patch | Git, RTK and tokf. History remains unmeasured. |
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

Reproduce the new Windows suite with a local release binary. Use the archived reports for the remaining rows. The original 0.4.3 commands and their coverage checks predate the new harness.

```powershell
python bench/compare.py --bykit target/release/bykit.exe --runs 7 --warmup 2 --only find,symbol,json,missing,sql,diff,edit,config,set_each,replace,outline,run,run_similar --label "Windows 11 x64, Bykit 0.4.20, shared machine, audited output checks" --out bench/results/checked-0.4.20-windows.md --json bench/results/checked-0.4.20-windows.json
```

For the Windows build comparison, compile commit `0e04326` and the working tree with `cargo build --locked --release`. Keep the first executable as `base.exe`. The [paired results](../bench/results/checked-local-windows.json) retain both SHA-256 digests, each timing and the median paired change in milliseconds with its 95% bootstrap interval. A negative change means less elapsed time. Intervals that include zero are inconclusive. Default output must stay identical across both builds. The optional unnumbered method is checked separately against the source text.

```powershell
python bench/check_cli.py base.exe target/release/bykit.exe --out bench/results/checked-local-windows.json
```

The unnumbered command's first warmup checks whether the flag exists. It does not enter its output-check count. On Windows, allow more than five minutes for the complete paired run. Each large write trial waits five seconds after restoring the inputs outside the timed interval.

For the [Windows preview](../bench/results/checked-candidate-windows.json), build the
`v0.4.21` baseline and the candidate in release mode. Use the same fixture generator for
both. A benchmark compares a specific result on that fixture. Search checks the set of
paths and hit lines. The separate bgrep suite also checks source text. Git and Bykit
count the same changes because the fixture has only unstaged edits. The default Bykit
summary also checks for conflicts and untracked files. A patch checks for staged changes.
The new path-only command runs against Git directly and has no older Bykit equivalent.

The replacement test verifies all resulting paths and bytes, including untouched neighbors,
after each warmup and measured run. The default and `--quiet` modes share write checks and
rollback. The original Python script writes in place without a report. A second script
writes a temporary file, calls `fsync` and replaces each destination independently.
Neither Python script implements batch rollback. Matching final bytes do
not establish the same failure behavior. Optional modes never replace the default in the
aggregate. The candidate is a local build, identified by SHA-256 in the report.
The comparison labels treat a ratio below 1.04 between the larger and smaller value
as similar. This display threshold does not change raw values or confidence intervals.

### Windows preview findings

The preview filter covers the CLI, bgrep and RTK runs. Each comparison uses one
preselected Bykit baseline and one eligible alternative in the same run. A task can
appear in multiple suites and have multiple alternatives. The counts describe pairs,
so they cannot predict the speed or token cost of a particular project.

- **Bulk replace.** On 800 changed files, median time fell from 985 to 775 ms.
  The median of the seven paired differences was −142 ms (95% interval −210 to −23 ms).
  The candidate's p90 was 1.52 s. The in-place script took 569 ms and the script
  with per-file staging and sync took 2.46 s. Neither script kept rollback copies.
  The Windows writer now reads metadata and content through one handle, prepares both
  copies with the original hidden and system flags and preserves ordered commits.
  It still rechecks each destination just before moving the file. The totals-only
  option reduced command plus output from 239 to 23 tokens, with a median of 826 ms.
- **Git.** The 60-file counts took 84 ms against Git's 63 ms and used 696 versus
  824 tokens. The full patch took 42 versus 30 ms with similar token counts.
  Direct Git remains faster here. The paths-only mode skips counting and the
  untracked scan, so it has different semantics from the full summary.
- **Search.** The [full-line check](../bench/results/checked-candidate-bgrep.json)
  measured 45.87 ms for Bykit, 46.17 for ripgrep and 43.35 for bgrep on the large
  literal search. Grouping by file saved about 32% of tokens. Bykit used more CPU
  than both and more peak memory than ripgrep.
- **Reading data.** Reading the scripts object took 8.98 ms versus 43.73 ms for
  Node.js. Reading a method took about 19 ms with or without line numbers, versus
  37 ms for a Python script that locates the method then prints exactly 30 lines.
  The script relies on knowing the length. Bykit finds the declaration boundaries.

### Reproduce the Windows preview

The original comparison used a rotating order. The current paired CLI runner
also reverses every second timed round, so the old build runs first as often
as the new one over each two rounds. This matters when a third command such
as Git is present. Only the execution order changes. Warmups stay untimed.
Use `--pair-paths` when **both** executables support `diff --name-only`. Without
that flag, `--new-modes` checks the new paths command against Git only.
The paired search report also retains the earlier build's mean CPU time
and median peak memory when available. Compare those values within one run.

To measure the cost of the Git launcher, use `--only diff --pair-paths --direct-git PATH`
with a candidate that supports `BYKIT_GIT`. Leave that variable unset in the calling
shell. The runner keeps the normal Git and Bykit commands, then runs both with
the specified executable. It checks that each tool's output stays unchanged.
The `directGit` timing arrays compare each tool with itself on the same fixture.
The direct executable can have a different environment for filters and helpers.
This synthetic repository uses neither. The experiment does not change the machine's PATH.

```powershell
python bench/check_cli.py before.exe after.exe --new-modes --only find,symbol,diff,json,missing,sql,replace --suite "Windows candidate vs 0.4.21" --out bench/results/checked-candidate-windows.json
python bench/compare_extra.py --bykit (Resolve-Path after.exe).Path --before before.exe --bgrep (Get-Command bgrep.exe).Source --suite "Windows preview · bgrep" --runs 32 --out bench/results/checked-candidate-bgrep.json
python bench/compare_rivals.py --new-modes --bykit (Resolve-Path after.exe).Path --rtk (Get-Command rtk.exe).Source --only search,outline,json,diff,run --scale both --runs 7 --warmup 2 --label "Windows 11 x64, local preview, RTK 1.3.0" --out bench/results/checked-candidate-rtk.md --json bench/results/checked-candidate-rtk.json
```

For the Windows RTK run, put Git for Windows' `usr/bin` on PATH for grep. Use the original 0.4.20 build for this report.

```powershell
python bench/compare_rivals.py --bykit (Resolve-Path base.exe).Path --rtk (Get-Command rtk.exe).Source --only search,outline,json,diff,run --scale both --runs 7 --warmup 2 --label "Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0" --out bench/results/checked-rtk-windows.md --json bench/results/checked-rtk-windows.json
```

For Ubuntu, use the Linux x86-64 release of Bykit 0.4.20, RTK 1.3.0, tokf 0.2.54 and Git 2.53.0. Use the second run only for peak memory to exclude the Python parent's resident memory from the measurements.

```sh
python bench/compare_extra.py --bykit "$BYKIT" --rtk "$RTK" --tokf "$TOKF" --suite "Ubuntu CLI 0.4.20" --runs 7 --out bench/results/checked-0.4.20-linux.json
BENCH_MAXRSS_WRAPPER=/usr/bin/time python bench/compare_extra.py --bykit "$BYKIT" --rtk "$RTK" --tokf "$TOKF" --suite "Ubuntu CLI 0.4.20" --runs 3 --out bench/results/checked-0.4.20-linux-peak.json
```

### bgrep, ripgrep and Bykit

The [Windows run](../bench/results/bgrep-0.1.7-windows.json) and the [Ubuntu 26.04 run on WSL2](../bench/results/bgrep-0.1.7-linux.json) compare local release builds from immediately before and after the find optimization. Both platforms use Blood bgrep 0.1.7 and ripgrep 16.0.0. The [release checksums](https://blood-lang.org/releases/bgrep/v0.1.7/SHA256SUMS.txt) cover the archives. Each report records the SHA-256 of the executables.

Each tool searches the project root, including the same ignored dependency fixture. The two projects contain 200 and 4,000 generated TSX files. A literal query finds 80 and 1,600 lines. A regex selects 40 and 800 function declarations. The harness checks paths, line numbers and exact source text for both queries. Separate tests check matching paths and per-file line counts. Order, path separators and output formatting are normalized for validation only. Token counts include the command and the original output. These tests cover shared search features, excluding PCRE extensions.

Each row records the median of 32 interleaved runs after two warmups. The output check includes the warmups. The previous build runs opposite the candidate in a rotating four-command order. Both must return identical text and exit codes on every run. Only the candidate enters the tool rankings. The paired change is the median of within-round differences with a 95% bootstrap interval. Compare within a platform. Linux peak memory comes from the [separate memory run](../bench/results/bgrep-0.1.7-linux-peak.json).

Set `BYKIT_BEFORE` to the earlier local binary. Build both binaries with `cargo build --release --locked` using the same toolchain. On Linux also set `BYKIT` and `BGREP` to the candidate and bgrep executables.

```powershell
python bench/compare_extra.py --bykit target/release/bykit.exe --before $env:BYKIT_BEFORE --bgrep (Get-Command bgrep.exe).Source --suite "bgrep · local build" --runs 32 --out bench/results/bgrep-0.1.7-windows.json
```

```sh
python bench/compare_extra.py --bykit "$BYKIT" --before "$BYKIT_BEFORE" --bgrep "$BGREP" --suite "bgrep · Ubuntu local build" --runs 32 --out bench/results/bgrep-0.1.7-linux.json
BENCH_MAXRSS_WRAPPER=/usr/bin/time python bench/compare_extra.py --bykit "$BYKIT" --bgrep "$BGREP" --suite "bgrep · Ubuntu local build" --runs 3 --out bench/results/bgrep-0.1.7-linux-peak.json
```

### Test log summary · Windows 0.4.21

Run `python bench/check_log.py --bykit target/release/bykit.exe --out bench/results/log-0.4.21-windows.json` on Windows. The test checks each failure against its exact error, the totals and exit code on two warmups and seven measured runs. The report stores output token counts in run order. The table adds command tokens to the median measured output. The saved log path can vary by a few tokens. The full log and its summary are excluded from equivalent-output comparisons.

### Rebuild the matrix

Rebuild the published matrix from the checked-in reports without running any benchmark.

```powershell
python bench/publish_matrix.py `
  --report "windows:Usual tools" bench/results/compare-0.4.3-windows.json bench/results/compare-0.4.3-windows.md `
  --report "windows:Agent tools" bench/results/compare-rivals-0.4.3-windows.json bench/results/compare-rivals-0.4.3-windows.md `
  --report "macos:Usual tools" bench/results/compare-0.4.3-macos.json bench/results/compare-0.4.3-macos.md `
  --report "macos:Agent tools" bench/results/compare-rivals-0.4.3-macos.json bench/results/compare-rivals-0.4.3-macos.md `
  --report "linux:Usual tools" bench/results/compare-0.4.3-linux-docker.json bench/results/compare-0.4.3-linux-docker.md `
  --peak-from "linux:Usual tools" bench/results/compare-0.4.3-linux-docker-peak.json bench/results/compare-0.4.3-linux-docker-peak.md `
  --report "linux:Agent tools" bench/results/compare-rivals-0.4.3-linux-docker.json bench/results/compare-rivals-0.4.3-linux-docker.md `
  --peak-from "linux:Agent tools" bench/results/compare-rivals-0.4.3-linux-docker-peak.json bench/results/compare-rivals-0.4.3-linux-docker-peak.md `
  --report "windows:Checked CLI 0.4.20" bench/results/checked-0.4.20-windows.json bench/results/checked-0.4.20-windows.md `
  --report "windows:RTK CLI 0.4.20" bench/results/checked-rtk-windows.json bench/results/checked-rtk-windows.md `
  --report "windows:Windows preview · RTK" bench/results/checked-candidate-rtk.json bench/results/checked-candidate-rtk.md `
  --supplement windows:bench/results/extra-0.4.3/extra-tools-windows.json `
  --supplement windows:bench/results/extra-0.4.3/extra-pwcli-windows.json `
  --supplement macos:bench/results/extra-0.4.3/extra-pwcli-macos.json `
  --supplement linux:bench/results/extra-0.4.3/extra-tokf-linux.json `
  --peak-from linux:tokf bench/results/extra-0.4.3/extra-tokf-linux-peak.json - `
  --supplement windows:bench/results/checked-local-windows.json `
  --supplement windows:bench/results/checked-candidate-windows.json `
  --supplement windows:bench/results/checked-candidate-bgrep.json `
  --supplement linux:bench/results/checked-0.4.20-linux.json `
  --peak-from "linux:Ubuntu CLI 0.4.20" bench/results/checked-0.4.20-linux-peak.json - `
  --supplement windows:bench/results/bgrep-0.1.7-windows.json `
  --supplement windows:bench/results/log-0.4.21-windows.json `
  --supplement linux:bench/results/bgrep-0.1.7-linux.json `
  --peak-from "linux:bgrep · Ubuntu local build" bench/results/bgrep-0.1.7-linux-peak.json - `
  --measured-at 2026-12-12 --environment "Windows 11 x64 (0.4.21 log and local Windows preview), Windows and Ubuntu on WSL2 (0.4.20 and local search builds on Dec 12), Windows, macOS and Linux (0.4.3 archive on Dec 6)" `
  --out-json site/assets/benchmark-data.json --out-md docs/benchmark-tables.md
```

Then rewrite the figures that README.md, the website and `llms.txt` quote from that data. CI runs it with `--check` and fails when a quoted figure differs from the data, or when the data no longer supports a claim the text makes.

```powershell
python bench/headlines.py
```

The benchmark generates fixtures in temporary directories. [Benchmark setup](../bench/README.md) · [Historical results](../bench/results/README.md)
