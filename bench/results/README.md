# Benchmark results

[Current release measurements](current/) · [Published tables](../../docs/benchmark-tables.md) · [Release procedure](../../docs/benchmarks.md)

Only the current folder feeds the site. The notes and files below are historical development records.

## Windows optimization experiments, December 12

These measurements compare local release builds of `9ef3c40` and `5762ea9`.
Both identify as 0.4.21. The JSON reports provide SHA-256 digests for each binary.
The runs used the same generated projects, independent output checks and interleaved
commands. They stay separate from the published matrix to avoid counting these
workloads again. Compare times within a run because host load varied.

- [Search](paired-search-windows.json) ran 32 timed rounds after two warmups.
  All eight cases matched the baseline output and passed the same checks as
  ripgrep and bgrep. On 4,000 files, median peak memory fell by 23–35% across
  literal lines, regex lines, file lists and counts. Median time rose by 0.79–3.49 ms.
  CPU varied by workload. The file list used 450 ms of CPU versus 413 ms before.
  Small-project bgrep searches remained faster.
- [Git](paired-git-windows.json) ran 24 timed rounds after two warmups.
  The default path showed no clear speed change between builds in any of six cases.
  With the same build, explicitly selecting the Git for Windows executable under
  `ucrt64/bin` saved 13–20 ms per Bykit call by median paired difference.
  In the 60-file paths test the medians were 61.41 and 48.10 ms for Bykit,
  49.50 and 38.01 ms for Git. Both tools benefit. All 14 Windows diff equivalence
  tests also passed with that executable, including clean filters. Other installations
  can depend on their launcher. The default remains unchanged.
- [Discarded replace experiment](experiment-replace-windows.json) used a separate
  test build and seven timed rounds after one warmup. Counting matches during
  rewriting preserved the output and all file contents. On 800 changed files,
  the paired difference was −15 ms with a 95% bootstrap interval of −161 to +143 ms.
  The change was removed. The ordered writes, content checks, flush and rollback
  remain in place.

Reproduce the retained changes with the two release binaries, bgrep and a local
Git for Windows installation. Leave `BYKIT_GIT` unset in the parent shell.

```powershell
python bench/compare_extra.py --bykit (Resolve-Path after.exe).Path --before before.exe --bgrep (Get-Command bgrep.exe).Source --suite "Windows search vs 9ef3c40" --runs 32 --out search.json
python bench/check_cli.py before.exe after.exe --only diff --pair-paths --direct-git "C:/Program Files/Git/ucrt64/bin/git.exe" --runs 24 --suite "Windows Git launcher comparison" --out git.json
```

## Checked CLI runs on December 12

- Local Windows preview against 0.4.21 and the same fixtures in other tools. [CLI timings and output checks](checked-candidate-windows.json), [search against bgrep and ripgrep](checked-candidate-bgrep.json), [RTK report](checked-candidate-rtk.md) and [RTK measurements](checked-candidate-rtk.json). The preview adds paths-only diffs and totals-only replacements. Optional modes are shown separately from defaults.

- [Bykit 0.4.21 on Windows](log-0.4.21-windows.json) measures the full output and the failure summary of 5,000 synthetic tests. [Reproduction and validation](../../docs/benchmarks.md#test-log-summary--windows-0421).

- Blood bgrep 0.1.7, ripgrep 16.0.0 and Bykit on [Windows](bgrep-0.1.7-windows.json) and [Ubuntu on WSL2](bgrep-0.1.7-linux.json) with [separate Linux peak memory](bgrep-0.1.7-linux-peak.json). [Reproduce the search benchmarks](../../docs/benchmarks.md#bgrep-ripgrep-and-bykit).

- [Windows before and after](checked-local-windows.json) compares release builds from commit `0e04326` and the local sources. The candidate includes an optional unnumbered method. Its default behavior is checked against the original binary. Only the candidate and the independent reference enter the explorer.
- [Windows RTK comparison](checked-rtk-windows.md) and [raw measurements](checked-rtk-windows.json) use Bykit 0.4.20 and RTK 1.3.0.
- [Ubuntu on WSL2](checked-0.4.20-linux.json) compares Bykit 0.4.20, Git 2.53.0, RTK 1.3.0 and tokf 0.2.54. The matrix takes peak memory from the [separate GNU time run](checked-0.4.20-linux-peak.json).

The [methodology](../../docs/benchmarks.md) covers output checks, excluded results and reproduction commands.

## Checked CLI comparisons on Windows

The [report](checked-0.4.20-windows.md) and [raw results](checked-0.4.20-windows.json)
add 108 rows from the same 0.4.20 binary identified below. These measurements
were collected separately on December 12. See [the output checks](../../docs/benchmarks.md)
before comparing commands. The 0.4.3 results remain available as recorded.

The [updated CLI and MCP run](checked-perf-0.4.20-windows.json) passed 34 fixture checks.
Only three workloads passed the separate output equivalence check. The warm read uses
20 calls per side. Each MCP batch had one warmup and four measured calls, compared
with three groups of sequential CLI launches. Output counts include headers and footers.
Reproduce with `python bench/perf_suite.py --bykit target/release/bykit.exe --fixtures-only --runs 5 --warmup 1 --json perf.json`.

## Bykit 0.4.20 Windows preview

Measured 12 December 2026 on a shared Windows 11 x64 host. This local release build
predates the optional batch-only mode and the latest doctor and stats changes.
The binary SHA-256 was `7c095fde5288830c9b5c2ae2cfac94940865331ae9b3b422a974f25c13157db4`.
Concurrent work can affect timings. The original mixed batch checked for errors
without comparing each individual response. Its timings are reference data.

- [CLI and MCP performance checks](perf-0.4.20-windows.json) passed 34/34 synthetic
  fixtures with `perf_suite.py --fixtures-only`. The tool server used its default
  eight tools. A warm server handled 12 mixed requests or 32 reads (20 distinct
  files) in one call. Each batch had one warmup and eight measured calls. Each CLI
  comparison had three timed groups of sequential launches. Times exclude server
  startup. Tokens count output only, using tiktoken o200k_base.
- The 2,200-test fixture retained all three failure IDs. The wrapper returned 176
  tokens versus 44,163 raw tokens and took 51.84 ms versus 36.28 ms. Fixture
  checks test specific facts, not full equivalence of compressed output.

## bykit 0.4.3

Measured on 6 December 2026: Windows and macOS with release builds of commit `79a1540`, Linux in Docker
with commit `372f59e` (only a test differs). Of 693 rows, 639 report CPU time. Rival versions as for
0.4.1 below. Compare rows within one platform only. Regenerate the site figures with
`python bench/headlines.py` after `publish_matrix.py`.

| Report | Windows 11, bare metal | macOS 27.0.1, Apple M5 Pro | Linux x86_64 in Docker (WSL2) |
|---|---|---|---|
| Usual tools and scripts (`compare.py`) | [report](compare-0.4.3-windows.md), [data](compare-0.4.3-windows.json) | [report](compare-0.4.3-macos.md), [data](compare-0.4.3-macos.json) | [report](compare-0.4.3-linux-docker.md), [data](compare-0.4.3-linux-docker.json) |
| RTK, agent-browser and test runners (`compare_rivals.py`) | [report](compare-rivals-0.4.3-windows.md), [data](compare-rivals-0.4.3-windows.json) | [report](compare-rivals-0.4.3-macos.md), [data](compare-rivals-0.4.3-macos.json) | [report](compare-rivals-0.4.3-linux-docker.md), [data](compare-rivals-0.4.3-linux-docker.json) |
| bykit 0.4.2 against 0.4.3 (`ab.py`) | [report](ab-0.4.3-windows.md), [data](ab-0.4.3-windows.json) | [report](ab-0.4.3-macos.md), [data](ab-0.4.3-macos.json) | [report](ab-0.4.3-linux-docker.md), [data](ab-0.4.3-linux-docker.json) |
| Linux peak memory only (GNU `time`) | — | — | [usual](compare-0.4.3-linux-docker-peak.md), [rivals](compare-rivals-0.4.3-linux-docker-peak.md) |

`extra-0.4.3/` holds the `compare_extra.py` runs and tool versions.

- **`replace --apply`, 800 of 4,000 files:** Linux 237 → 64 ms (457 → 168 ms CPU), macOS 286 → 235 ms
  (1,040 → 535 ms CPU). Output 178 → 21 tokens on every platform. Windows ran on a busier machine than
  the 0.4.2 run (Python's script 2.66 → 3.56 s); an interleaved run of both binaries took 1,616 ms
  (0.4.2) and 1,607 ms (0.4.3).
- **`run` on Windows** no longer gives the command a hidden console of its own: the 5,000-line log
  takes 55.7 ms against 36.3 ms raw (0.4.2: 63.1 against 33.8 ms).
- **`run -- tsc`:** 92 → 81 tokens, now below raw `tsc` (82–85).
- **PowerShell `Get-NetTCPConnection`** took 4.1–4.4 s in every run on this Windows machine
  (0.4.2 run: 780 ms); the row is published as measured.
- **0.4.2 against 0.4.3 (`ab.py`):** every difference has a 95% interval that includes 0; none of those
  commands changed.

## bykit 0.4.2

Measured on 6 December 2026 with release builds of commit `f55b230` (the 0.4.2 sources). Of 693 rows, 639 report CPU
time and 636 report peak memory. The website and [`docs/benchmark-tables.md`](../../docs/benchmark-tables.md)
are built from these files with `publish_matrix.py`. Rival versions as for 0.4.1 below. Compare rows
within one platform only.

| Report | Windows 11, bare metal | macOS 27.0.1, Apple M5 Pro | Linux x86_64 in Docker (WSL2) |
|---|---|---|---|
| Usual tools and scripts (`compare.py`) | [report](compare-0.4.2-windows.md), [data](compare-0.4.2-windows.json) | [report](compare-0.4.2-macos.md), [data](compare-0.4.2-macos.json) | [report](compare-0.4.2-linux-docker.md), [data](compare-0.4.2-linux-docker.json) |
| RTK, agent-browser and test runners (`compare_rivals.py`) | [report](compare-rivals-0.4.2-windows.md), [data](compare-rivals-0.4.2-windows.json) | [report](compare-rivals-0.4.2-macos.md), [data](compare-rivals-0.4.2-macos.json) | [report](compare-rivals-0.4.2-linux-docker.md), [data](compare-rivals-0.4.2-linux-docker.json) |
| bykit 0.4.1 against 0.4.2 (`ab.py`) | [report](ab-0.4.2-windows.md), [data](ab-0.4.2-windows.json) | [report](ab-0.4.2-macos.md), [data](ab-0.4.2-macos.json) | [report](ab-0.4.2-linux-docker.md), [data](ab-0.4.2-linux-docker.json) |
| Linux peak memory only (GNU `time`) | — | — | [usual](compare-0.4.2-linux-docker-peak.md), [rivals](compare-rivals-0.4.2-linux-docker-peak.md) |

`extra-0.4.2/` holds the `compare_extra.py` runs and tool versions, as `extra-0.4.1/` does.

- **Daemons on macOS and Linux** are measured now: `benchenv.py` samples every process a call started,
  also the ones that left its process tree (browser daemons, Chrome helpers that outlive the browser).
  So the macOS and Linux CPU time of one-call `shot` and `page` rows is about twice the 0.4.1 numbers:
  0.4.1 missed those helpers. Windows measures with a job object, as before.
- **Linux memory** comes from the `-peak` reports, as for 0.4.1.
- **0.4.1 against 0.4.2:** `ab.py` reports a mismatch for `diff` and `find --all`, because their
  output format changed on purpose (diff lists by folder; find prints `N: text` lines and a size
  header). `diff` got faster on macOS (-13.1 ms, -33%) and Linux (-1.9 ms, -15%), not measurably on
  Windows. Warm `page --session` calls got faster on macOS (-7.2 and -8.4 ms), because finding the
  session's port no longer starts `lsof`. `find --all` got slightly slower on macOS (+0.3 ms, +0.7%)
  and Linux (+0.4 ms, +3.3%). Every other difference has a 95% interval that includes 0.
- **Commit field:** the macOS reports say `unknown`, because the sources were copied there without
  `.git`; they are the same `f55b230` sources.

## bykit 0.4.1

Measured on 6 December 2026 with the published 0.4.1 release binaries (checked against `SHA256SUMS`),
with CPU time and peak memory where available. The website and [`docs/benchmark-tables.md`](../../docs/benchmark-tables.md)
are built from these files with `publish_matrix.py`. Rival versions: RTK 1.3.0, agent-browser 0.45.0,
Playwright CLI 0.1.25, ripgrep 16.0.0, tokf 0.2.54 (Linux), yq 4.54.3, fd 10.5.2, sd 1.1.0 and
ast-grep 0.51.3 (Windows). Compare rows within one platform only.

| Report | Windows 11, bare metal | macOS 27.0.1, Apple M5 Pro | Linux x86_64 in Docker (WSL2) |
|---|---|---|---|
| Usual tools and scripts (`compare.py`) | [report](compare-0.4.1-windows.md), [data](compare-0.4.1-windows.json) | [report](compare-0.4.1-macos.md), [data](compare-0.4.1-macos.json) | [report](compare-0.4.1-linux-docker.md), [data](compare-0.4.1-linux-docker.json) |
| RTK, agent-browser and test runners (`compare_rivals.py`) | [report](compare-rivals-0.4.1-windows.md), [data](compare-rivals-0.4.1-windows.json) | [report](compare-rivals-0.4.1-macos.md), [data](compare-rivals-0.4.1-macos.json) | [report](compare-rivals-0.4.1-linux-docker.md), [data](compare-rivals-0.4.1-linux-docker.json) |
| bykit 0.4.0 against 0.4.1 (`ab.py`) | [report](ab-0.4.1-windows.md), [data](ab-0.4.1-windows.json) | [report](ab-0.4.1-macos.md), [data](ab-0.4.1-macos.json) | [report](ab-0.4.1-linux-docker.md), [data](ab-0.4.1-linux-docker.json) |
| Linux peak memory only (GNU `time`) | — | — | [usual](compare-0.4.1-linux-docker-peak.md), [rivals](compare-rivals-0.4.1-linux-docker-peak.md) |

`extra-0.4.1/` holds the `compare_extra.py` runs (Windows yq, fd + sd and ast-grep; Playwright CLI on
Windows and macOS; tokf on Linux) and the tool versions the harness does not record itself.

- **Windows** ran `compare.py`, `compare_rivals.py` and `compare_extra.py` with one job object per
  measured run, so a browser daemon started by an earlier call of the same run is measured too.
  `ab.py` measures each call alone, which is the same for both versions.
- **macOS and Linux** measure with `wait4` rusage. It cannot see a daemon that left the process tree,
  so the website has no CPU time or memory for agent-browser, Playwright CLI and `bykit page --session`
  rows there (the reports here still print what rusage saw).
- **Linux memory** in the main Linux reports is the harness's own ~110 MB, not the command's: Linux
  charges a forked child with its parent's memory. The website takes Linux peak memory from the
  `-peak` reports, where GNU `time` started every command; their times are not used.
- **0.4.0 against 0.4.1:** the same output in every scenario on all three platforms (byte for byte,
  or after normalising the session name); no time difference whose 95% interval excludes 0, except
  Windows `shot URL`: 0.4.1 was 20.7 ms (2.0%) faster, interval 3.2 to 33.2 ms. CPU time and peak
  memory stayed within run-to-run noise.
- **Machine load:** the Windows host was not idle. Other applications and a few containers kept
  running throughout; they affect every arm, which run interleaved.

## bykit 0.3.0

Measured on 30 November 2026 with a release build of commit `6ddb747` plus the uncommitted 0.3.0
changes. Windows and Linux in Docker have separate files; never compare rows between them. macOS was
not measured: its workflow has never run.

| Report | Windows 11, bare metal | Linux x86_64 in Docker (WSL2) |
|---|---|---|
| Usual tools and scripts (`compare.py`) | [report](compare-0.3.0-windows.md), [data](compare-0.3.0-windows.json) | [report](compare-0.3.0-linux-docker.md), [data](compare-0.3.0-linux-docker.json) |
| RTK and agent-browser (`compare_rivals.py`) | [report](compare-rivals-0.3.0-windows.md), [data](compare-rivals-0.3.0-windows.json) | [report](compare-rivals-0.3.0-linux-docker.md), [data](compare-rivals-0.3.0-linux-docker.json) |
| bykit 0.2.5 against 0.3.0 (`ab.py`) | [report](ab-0.3.0-windows.md), [data](ab-0.3.0-windows.json) | [report](ab-0.3.0-linux-docker.md), [data](ab-0.3.0-linux-docker.json) |

- **Names in the charts.** The notes under the charts name the files as the scripts wrote them. The
  files here are exact copies with the version in the name:
  - `compare-windows.json` is [`compare-0.3.0-windows.json`](compare-0.3.0-windows.json)
  - `rivals-windows.json` is [`compare-rivals-0.3.0-windows.json`](compare-rivals-0.3.0-windows.json)
  - `ab-windows.json` is [`ab-0.3.0-windows.json`](ab-0.3.0-windows.json)
  - `compare-linux-docker.json` is [`compare-0.3.0-linux-docker.json`](compare-0.3.0-linux-docker.json)
  - `compare-rivals-linux-docker.json` is [`compare-rivals-0.3.0-linux-docker.json`](compare-rivals-0.3.0-linux-docker.json)
  - `ab-linux-docker.json` is [`ab-0.3.0-linux-docker.json`](ab-0.3.0-linux-docker.json)
- **Arm names with `|`** (for example `| tail -40`): by GitHub's Markdown rules, that character
  starts a new column. In the rendered reports, the numbers of these rows would then move to the
  right, and the last ones would be cut off. How GitHub shows them was not checked. The plain text
  of the reports and the JSON files are right.

### Setup

- **Order:** one job at a time. The Windows binaries were not rebuilt in between. Windows: `compare.py`, `compare_rivals.py`,
  `ab.py`; then `linux.sh all` in one container, which
  builds 0.2.5 just before its `ab.py`. Run counts are the defaults. Commands and tool
  versions: [bench/README.md](../README.md#final-runs). Each report names the versions it found.
- **Windows machine:** Windows 11 (build 26300), x86_64, 32 logical CPUs. All browser rows, in all
  three reports, use Microsoft Edge 158.0.4370.45.
- **Windows binaries (SHA-256):** 0.3.0 `8b690c62c089058ee5774a67b0dddb880222f49ea54734db12a4806fb1166d2f`; 0.2.5 (the `v0.2.5` tag, built with the same toolchain)
  `4a2c476a26ac9a2638a2edc6959d656cdc922b349cf1a6d700bbe13f54b1fbbd`.
- **Linux:** the image of `Dockerfile.linux`, built from the same sources, with Chromium from Debian.
  Version 0.3.0 was built with the image, and 0.2.5 in the container. bykit's own tests passed there before the runs:
  456 passed, 0 failed, 0 ignored.
- **Agent shell:** `CLAUDECODE=1` was set on both platforms, so Vitest and jest print their shorter
  report for agents ([details](../README.md#final-runs)).
- **Not installed on Windows, so not measured:** `yq`, `fd`, `sd`, `ast-grep` and `hyperfine`. The
  scripts only list them and have no rows for them. The `lsof` rows are for Linux and macOS only.
- **From other programs' folders on Windows:** `rg` 15.1.0 came with the Cursor editor, and `sqlite3`
  3.44.4 (32-bit) with Android platform-tools. `grep`, `sed`, `cat`, `bash`, `xargs` and `curl` came
  with Git for Windows. `jq` 1.8.2 was added to `PATH` for the runs only.

### Load

Share of all 32 logical CPUs that was busy, measured every 20 s over the whole machine. It includes the
benchmark itself.

| Job | Time (local) | Average | Median | Highest 20 s |
|---|---|---:|---:|---:|
| Windows `compare.py` | 11:38–11:52 | 25 % | 23 % | 40 % |
| Windows `compare_rivals.py` | 12:17–12:23 | 34 % | 32 % | 55 % |
| Windows `ab.py` | 12:25–12:28 | 28 % | 27 % | 32 % |
| Linux in Docker, all three (load of the Windows host) | 12:30–12:38 | 32 % | 26 % | 66 % |

The machine was in normal use, so it was never completely idle. Nothing that belongs to its owner was
stopped. These kinds of programs were running: an antivirus, an Android emulator, a remote-desktop
tool, a game launcher and its helpers, a browser, editor and chat apps, search indexing, and a
database container in WSL2. Occasional process checks during `compare_rivals.py`, `ab.py` and the
Linux run found no game. During `ab.py` and the Linux run, they also found no Rust build on
Windows. These checks were samples, not a continuous log.

Before each job, the machine had to be at most 22 % busy in four 20 s windows in a row, with no
game or build running. `compare.py` started after a game had ended. After it, the next job waited
for a second game and for a build of another project. The load limit doesn't apply during a job, because
the job itself uses the CPUs. The table above shows those values.

CPU parking was sampled only after `compare.py` had ended. In the four samples during the second
game, Windows had parked all of the CPUs 16–31. In the
later samples, the parked CPUs differed: in some, only CPUs below 16, and in others, lower and higher
ones together. That the game caused the difference is only an observation, but it supports the
rule that no job runs during a game.

The work done next to the runs was small: reading files, small edits, reading the logs, process
and git checks, and polling every 30–45 s. There were also some Docker queries during
`compare.py`, one load sample during `compare_rivals.py`, and one `docker stats`, one small text
check of a chart and one file hash during the Linux run. The charts and the README were made after
the runs.

### Checks and differences

Nothing was run again. Every job finished with exit code 0 on its first run. The slow spots and
differences below stay in the results.

- **Incomplete answers** are in the reports and never count as wins.
  - On both platforms: the edit scripts and the simulated Edit tool got 7 of 8 files. The PyYAML and
    tomllib + tomli_w scripts lost all 7 comments. `| tail -40` and `| grep` cut failures off. The
    first page of bykit's `find` and `read --outline` on large inputs is a summary. Several
    RTK answers that are capped or filtered miss hits, declarations or failures, and
    `agent-browser read` has half of the facts.
  - Only on Windows: `rg -l | xargs sed -i` changed nothing, because of the backslashes in the paths.
    On Linux it works, and it is the fastest rename.
- **Skipped for the platform:** the `lsof` rows on Windows. On Linux, the PowerShell and netstat rows
  and `rg --path-separator`.
- **Wide spreads.** The causes are not known. There was no clear problem with the setup or the load,
  so nothing was repeated.
  - Windows, only in small tables that the README and the charts don't use: in the small `diff` table
    of the rivals report, the 90th percentile was 1.6 to 2 times the median for all four rows.
    In the small search table, `bykit find --all` had a median of 27 ms and a 90th percentile of 43 ms.
  - Linux, large `diff` in `compare.py`, which the README and the charts use (minimum, median and
    90th percentile in ms): bykit 13/18/28, `git diff --stat` 8/12/19, `git diff` 10/13/23.
    `lsof -t | xargs kill` had 10/34/48. Some rows of 2–3 ms, and the small `rtk read -m 100`
    (9/11/16), also vary a lot for their size.
  - When a task has a small and a large workspace, the README and the charts use only the large one.
- **The same task in two files:** bykit's token counts are equal in `compare.py` and
  `compare_rivals.py`, except for two tasks. The first number is from `compare.py`:
  - the failing test run: 760 and 759 on Windows. On Linux, 749 and 747 (large workspace), and 684
    and 683 (small one);
  - the four screenshots: 187 and 184 on Windows, 176 and 174 on Linux.

  Both answers print paths with random parts. On Windows, the same kind of change in a path moved the
  count by a few tokens. That is consistent with these differences, but the exact cause was not
  isolated, and the Linux paths were not tested.
- **`ab.py`, both platforms:** in each of the six scenarios, all 60 runs gave the same output. For the
  two session scenarios, that is after the session name and the state folder were normalised. On
  Linux, no scenario has a clear difference between the versions.
- **`ab.py`, Windows:** its test server printed 14 "connection reset" errors. All of them came while
  it waited for the next request on an open connection.
- **Not explained:** `rtk jest` has 3,655 tokens on Windows and 1,309 on Linux. The agent-browser
  network task has 160 output tokens with 4 calls and 154 with one batch on Linux, and 158 with both
  on Windows.

## Older results

These files are unchanged. Their rows can't be compared with the 0.3.0 rows: see
[what changed](../README.md#changes-since-the-older-results).

- [runners-0.2.5.md](runners-0.2.5.md) (bykit 0.2.5): `run` against RTK and the plain tools for
  pytest, cargo test, tsc, ESLint and Vitest. Tokens and correctness only; times were left out
  because the machine was under load.
- [compare-rivals-0.2.4.md](compare-rivals-0.2.4.md) (bykit 0.2.4): bykit against RTK and
  agent-browser, real `pytest` / `cargo test` suites with the runner summaries, and
  `page --session` against agent-browser's daemon.
- [compare-final.md](compare-final.md) (bykit 0.2.3): bykit against the usual tools and scripts,
  speed and tokens (raw rows in `compare-final.json`).
- [compare-rivals.md](compare-rivals.md) (bykit 0.2.3): the rivals run before the runner summaries
  and sessions.

History, kept for the record. These describe problems that 0.2.3 fixed:

- [compare-baseline.md](compare-baseline.md), [compare.md](compare.md) (`compare.json`): bykit 0.2.2
  before the speed work. `replace`, `port` and `diff` were slow, and `run` hid failing test names.
- [compare-after.md](compare-after.md) (`compare-after.json`): after the first round of speed fixes,
  when `run` still dropped pytest's `E   TypeError:` lines.

The older runs: one Windows 11 machine with 32 logical CPUs. Absolute times move between runs with
machine load, so compare rows within one file.
