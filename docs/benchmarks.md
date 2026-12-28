# Bykit benchmarks

## What does a whole task cost?

The command matrix below measures command output: the tokens in a command and
what it prints. Its percentages, including the matched median, are not session
savings and cannot be applied to a whole model session.

The Bykit <!--bench:session.version-->0.4.38<!--/bench--> session check ran eight
short tasks once with Bykit and once without on Terra 6.1 at low effort. Totals
include cache reads.

<!--bench:docs-session-->

| Task | Total without | Total with | Uncached + output without | Uncached + output with |
| --- | ---: | ---: | ---: | ---: |
| Find failed orders in a log | 43,207 | 29,253 | 18,337 | 4,393 |
| Trace a tax calculation | 61,259 | 44,894 | 5,613 | 4,905 |
| Fix tax code and run tests | 61,027 | 46,085 | 5,573 | 5,707 |
| Query a database | 44,423 | 44,264 | 4,839 | 4,656 |
| Read two pricing settings | 29,184 | 29,247 | 4,360 | 4,384 |
| Read three config files | 29,111 | 29,414 | 4,319 | 4,474 |
| Inspect one function | 29,359 | 29,238 | 4,401 | 4,354 |
| Count matches in the source tree | 29,435 | 45,527 | 4,580 | 5,665 |
| All eight tasks | 327,005 | 297,922 | 52,022 | 38,538 |

<!--/bench-->

Total tokens came out <!--bench:session.total-change-->8.89% fewer<!--/bench--> with Bykit.
Tool calls were <!--bench:session.raw.tools-->13<!--/bench--> without and <!--bench:session.new.tools-->12<!--/bench--> with,
and wall time <!--bench:session.raw.time-->99.1 s<!--/bench--> and <!--bench:session.new.time-->95.2 s<!--/bench-->.
Both sides answered <!--bench:session.new.correct-->8/8<!--/bench--> correctly. The log task
gained clearly, because the summary of a log is short. The trace task used <!--bench:session.trace.saved-->16,365<!--/bench--> and the repair task <!--bench:session.repair.saved-->14,942<!--/bench--> fewer tokens with Bykit, with one call less each. The count task used <!--bench:session.count.added-->16,092<!--/bench--> more, because the model made a second call.
The PC was busy with other work, so the times say little.
The other four differed by <!--bench:session.rest.max-->303<!--/bench--> tokens or less.
The log task accounts for <!--bench:session.log-share-->all<!--/bench--> of the uncached saving.

The same check on Bykit <!--bench:session.previous.version-->0.4.37<!--/bench--> came out
<!--bench:session.first.total-change-->12.34% more<!--/bench--> in its
[first round](../bench/results/candidates/0.4.37/8d13e9d/README.md) and <!--bench:session.previous.total-change-->9.35% fewer<!--/bench--> in the second, after a fix to its short guide. One run per task varies that much.

This is one model, short tasks and one run per condition. It does not predict
typical savings, speed or billing, and general session-level savings are not yet
demonstrated. See the [numeric record](../bench/results/ai/0.4.38.quick.json),
the [release check](../bench/release-guard.md#v0438) and the
[earlier session trial](../bench/results/agent-trials/2026-12-15-candidate/README.md).

### Longer tasks on Claude

Six tasks in a generated project with sixteen modules ran once with Bykit
<!--bench:long.version-->0.4.34<!--/bench--> as `bykit setup --global` installs it and once without, at low effort
on Claude Code 2.1.354. The table shows total tokens, cache reads included.

<!--bench:docs-long-->

| Six long tasks | Without Bykit | With Bykit | Change |
| --- | ---: | ---: | ---: |
| Haiku 5.5 | 1,055,933 | 836,528 | 20.8% fewer |
| Sonnet 5.6 | 602,483 | 633,467 | 5.1% more |
| Opus 5.6 | 552,904 | 498,982 | 9.8% fewer |
| All three | 2,211,320 | 1,968,977 | 11.0% fewer |

<!--/bench-->

Both sides answered <!--bench:long.correct-->all 18<!--/bench--> correctly. Single tasks ranged from
<!--bench:long.best-->49.0% fewer<!--/bench--> to <!--bench:long.worst-->44.7% more<!--/bench--> with Bykit. The largest saving came from a run in which
the model never called Bykit itself; the installed hook only shortened one result.

Part of the loss on Sonnet has a known cause. In three of its six tasks it gave
`bykit read` one wrong path next to valid ones, and that version then printed
only the error.

One run per task cannot prove a saving. An earlier round on a development build,
which also registered the MCP server, came out 12.6% more on Haiku 5.5, 0.6% fewer
on Sonnet 5.6 and 7.4% fewer on Opus 5.6. See the
[numeric record](../bench/results/ai/0.4.34.claude-long.json) and the
[tasks and scoring](ai-compare.md#long-sessions).

### When Bykit helps, and when it does not

Bykit helps when the plain command would print far more than the agent needs: a
large log or test run, tracing a symbol to its definition and callers, or a wide
search across many files. It gains nothing when the agent would finish with one
short command anyway. Extra or failed calls can cost more than the shorter output
saves.

## Read the matrix

[Full results](benchmark-tables.md) · [Benchmark data (JSON)](../site/assets/benchmark-data.json)

**Matched** rows passed a shared output check with at least one other tool on the same platform, suite, workload and scale. Head-to-head comparisons use the first designated Bykit command in the fixture. A faster or smaller response never changes that choice. A failed baseline leaves the comparison empty.

**Repeated comparisons.** Totals and medians count a pair once per platform, scale, workload, output check and command combination. The two search suites label the same control `rg -n` and `rg -n (no wrapper)`. Both check paths and line numbers. The separate full-line test checks source text too, so it stays separate.

When several suites report the same pair, we use the first suite in this order regardless of the measured result. Usual tools, Agent tools, bgrep, Specialized CLI tools, Playwright CLI, tokf, then any other suites by name. Optional modes such as `--quiet` and `--no-line-numbers` keep `baseline: false`. The raw data and per-suite views retain every run.

**Reference** rows retain the original measurements. Coverage describes the check that ran. A score of 100% can mean that all requested filenames appeared somewhere in a patch. It cannot establish that two commands supplied the same information. The JSON fields `outputScope`, `check`, `eligible` and `baseline` explain each decision. Failed, partial and unavailable rows remain visible in Raw data.

### What counts as the same result

| Task | Check required for comparison |
| --- | --- |
| Changed paths | Exactly the changed relative paths, with no extras or duplicates. Expand tokf's folder tree and ignore its replay hint only during validation. Bykit uses `diff --name-only`. |
| Change counts | Each full path paired with its own added and removed line counts. Bykit's grouped output and Git's `--numstat` are parsed separately. |
| Unified patch | One tracked file with matching headers, hunks, context and edits. A character-count header is ignored only during verification. |
| Search and source | Exact path and line pairs, or one full method in order. Previews, ignored dependencies and name-only outline checks stay separate. |
| JSON and SQLite | The scripts object, sorted missing keys, ordered session records including IDs, or table names paired with counts. |
| Writes | Expected file bytes including comments and line endings. The editor simulation stays unranked. |
| Processes | The listener stops accepting connections. Polling intervals, startup log excerpts and PID substring checks are reference data. |
| Logs, tests and browser | Selected facts, PNG counts and unchecked latency cannot establish the same response. These are reference data. |
| MCP and CLI | Each batch item must match its own CLI output in order. Transport headings and navigation footers count toward tokens. Warm server timings exclude server startup. |

The source for this page is [Bykit <!--bench:version-->0.4.38<!--/bench-->](../bench/results/current/). The Windows, Linux and macOS runs use the same release version. Compare tools within a single host. Hardware, file systems and background work vary. CLI timings use seven interleaved trials after two warmups, with one warmup for the large write. The full-line bgrep suite uses 15 timed trials. Browser and test runner counts vary by case.

The log example checks that all three failures, the totals and the exit code survive in nine trials. Its token reduction describes a summary of a synthetic 5,000-test log. The full log and the summary serve different purposes and do not enter the matched median. The matrix includes every partial or skipped command from the current reports. Historical agent sessions are excluded.

In the published matrix, both normal and quiet Bykit replacements check for concurrent edits, flush staged writes and keep rollback copies. Python either writes in place or flushes a temporary file before replacing each destination. Those two scripts have no batch rollback. The byte check verifies the final files. It does not imply equal safety guarantees.

The separate [replacement comparison](../bench/README.md#compare-replacement-writes-with-and-without-rollback) groups commands by write behavior. One pair overwrites files directly. The other stages outputs and can roll back the batch. Only a benchmark build has the direct Bykit mode. These measurements stay out of the published totals.

For diff counts, only tracked, unstaged changes are present. Bykit also checks for untracked files and conflicts.

## CPU time and memory

Every process a timed run starts is measured together with its children, through the same launcher that takes the time. A run is all the calls of one arm, such as the six `agent-browser` calls of one probe:

- **Windows:** every call of a run starts suspended inside one job object for that run (nested in any job the harness runs in), then resumes. A background daemon that a call starts, such as agent-browser's or Playwright CLI's browser session, stays in that job, so its work for the later calls counts too. CPU time is the job's total user + kernel time. Peak memory is the job's largest peak private commit of one process.
- **macOS and Linux:** the harness reaps the call with `wait4`, which reports `ru_utime + ru_stime` and `ru_maxrss` (the largest peak resident set of one process) for the call and the children it waited for. `wait4` misses every process that nobody in the call's tree waits for: a daemon that detaches, such as agent-browser's, Playwright CLI's or the browser of `bykit page --session`, and children still running when their parent exits, such as Chrome's helper processes when the browser process exits first. The harness adds those itself. Each call's environment carries a tag for its run, and every 20 ms a sampler thread lists all processes and reads the ones that carry the tag or descend from one that does, with `proc_pid_rusage` on macOS and `/proc` on Linux. It reads a process's own CPU time apart from the time of the children it has reaped, so each process counts once: an exited child counts through its parent's reaped time once that has grown by as much, and on its own when no tracked parent ever reaps it. Peak memory also takes the largest resident set sampled from those processes: `VmHWM`, the process's own peak, on Linux, and the largest sampled resident size on macOS. Linux charges a child's `ru_maxrss` with the memory of the process that forked it (the harness, about 110 MB), so Linux peak memory comes from a second run in which GNU `time` starts every command; that run's times are not used.

CPU time is the mean of the timed runs, because Windows counts CPU time in 15.6 ms clock ticks and a median would round short calls to 0 or one tick. Peak memory is the median. Private commit (Windows) and resident set (macOS, Linux) are different measures, so compare memory within one platform. On macOS and Linux, what the sampler adds is a lower bound: a process that init or launchd reaps loses the CPU time of its last 20 ms, a process that leaves the tree and exits between two samples is missed, Linux reports CPU time in 10 ms clock ticks, and a macOS resident set peak shorter than 20 ms can be missed. `python bench/benchenv.py selftest` checks the method with a double-forked daemon that burns a known amount of CPU time and holds 200 MB. A run counts only the processes it started, and a daemon that keeps running after a run ends counts only until then.

Linux memory comes from a separate three-run pass with `BENCH_MAXRSS_WRAPPER=/usr/bin/time` to avoid inheriting the Python harness's resident set. Only its peak memory enters the tables. CPU and duration come from the unwrapped pass. Windows comparisons with Python require positive readings on both sides for both resource metrics.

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
| `batch`, `mcp`, `daemon` | Warm MCP reads, browser actions and fresh vs persistent read-only queries | The [session fixtures](feature-benchmarks.md) compare different ways to use Bykit, outside the cross-tool rankings. |
| `context`, `impact`, `diagnose` | Find a declaration, a dependent test or the local source of a failing frame | Standalone timings include output verification. There is no competitor ranking for these commands. |
| `init`, `hook`, `stats` | Setup and usage-statistics workflows are unmeasured | Bykit has `init --skill`, an opt-in `hook install` for Claude Code, and local `stats`. RTK and tokf have filter integrations and savings tracking. Playwright CLI offers skill installation. |
| `ask`, `help` | The configured decision command and help output are unmeasured | `ask` sends typed requests to your configured program. `help` lists available options. |

[Bykit command reference](../SPEC.md) · [RTK](https://github.com/rtk-ai/rtk) · [tokf](https://tokf.net/docs/getting-started/) · [agent-browser](https://agent-browser.dev/commands) · [Playwright CLI](https://playwright.dev/docs/getting-started-cli)

## Refresh a release

1. Update the package version, lockfile and plugin manifests. Commit the exact runtime sources to measure. Use a clean checkout. Push this commit to a branch under `bench-refresh/` to run [Refresh benchmarks](../.github/workflows/refresh-benchmarks.yml), or dispatch the workflow on that ref. Download both artifacts with `gh run download RUN_ID -D bench/results/current`. It writes the Linux and macOS folders. Check that both jobs passed.
2. On Windows, use Python 3.12 with the packages listed in the workflow, Node.js, Git for Windows, SQLite CLI, jq, ripgrep, RTK, bgrep, Chrome, agent-browser, @playwright/cli and the JS test tools listed in the workflow. Put yq_windows_amd64.exe, fd.exe, sd.exe and ast-grep.exe under the Windows tools folder. Run the script below from the repository root. Pass absolute paths to the executables and CLI script. The script builds the locked release and runs all Windows suites sequentially, using synthetic fixtures without session history. If that PC is too busy for steady times, dispatch the workflow with `windows_report=true` and `build_run=RUN_ID`. It makes the same eight reports on a GitHub runner, one job each, with the build of that run. 0.4.36 was measured so. Its Windows times are therefore not comparable with those of earlier releases.
3. Generate and verify the tables and pages with the commands below. Commit the raw reports, generated data, README and pages together. Tag only after CI passes. The release workflow rejects missing reports, mixed versions, old comparisons and edited numbers.

```powershell
./bench/refresh-windows.ps1 -Browser $chrome -AgentBrowser $agentBrowser -PlaywrightCli $playwrightCli -WindowsTools $tools -Rtk $rtk -Bgrep $bgrep
python bench/release_data.py
python bench/release_data.py --check
python -m unittest discover -s bench -p 'test_*.py'
```

4. Follow the [per-release benchmark checks](../bench/release-guard.md) before tagging.
   Record the paired AI trials with the same Windows binary. Review the comparison
   and any open targets from the preceding release. The publish job checks the
   evidence again and attaches its decision to the release.

## Pre-release AI tool coverage gate

Before tagging a release, verify live agents exercise all 8 read-only MCP tools and all 9 core CLI commands with zero schema errors, zero SQL timeouts, 100% `agent` attribution, and passing tests using the pinned fixture harness:

```sh
python bench/ai_release_gate.py prepare /tmp/bykit-ai-gate --arms full-tools,blind-bykit,control
# Run your target agents on the generated prompts under /tmp/bykit-ai-gate/prompts/
python bench/ai_release_gate.py grade /tmp/bykit-ai-gate --arm full-tools --agent claude --since <UNIX_TS> --save bench/results/ai-gate/latest-claude.json
```

Keep historical experiments outside `bench/results/current`. They do not supply missing values for a release. CLI and MCP timings use [the Windows fixture report](../bench/results/current/windows/perf.json). Only rows with equivalent responses appear in the warm MCP table.
