# bykit token benchmark

The [release checklist](release-guard.md) covers versioned results, paired
AI measurements, limits on regressions and mandatory follow-up checks.

### Fixed model tasks

For an optional log stress test, run `ai_compare.py` or `ai_antigravity.py`
with `--task repeats` once without `--binary` and once with the candidate.
Use the same model and effort and separate output files. This live trial uses
model quota. Check both the counts and the last failure after 2,100 retries.
The original eight release tasks, fixture hashes and scoring stay unchanged.

[Windows results and limitations](results/agent-trials/2026-12-15-choice/README.md)
cover Hydrogen, Terra 6.1 and Sonnet 5.5. Verify the archive offline with
`python bench/choice_sessions.py check`.

The [inspection follow-up](results/agent-trials/2026-12-15-inspect/README.md)
reuses the same six uninstalled controls. To use that format, set the top-level
`baseline` field to `2026-12-15-choice` and supply only the six candidate rows
in `runs`. Both archives must have the same plan and fixture hashes.

[choice-v1.json](choice-v1.json) freezes two synthetic tasks, three models and
one attempt per condition. The prompts do not prescribe a tool. Run these
local checks before spending provider tokens:

```sh
python bench/choice_sessions.py prepare
python bench/choice_probe.py path/to/bykit
python bench/session_probe.py path/to/bykit
pwsh -NoProfile -File bench/choice_daemon.ps1 -Binary path/to/bykit.exe
```

`choice_probe.py` replays two reads grouped with either exact inspection or a
bounded profile, an aggregate with integrity checks, and unchanged and changed
inspection calls. It edits only a temporary copy of the synthetic dataset.
`localMcpCalls` counts serialized requests plus response text. `toolOutputTokens`
counts response text alone. No model is involved. The [profile replay](results/agent-trials/2026-12-16-profile/README.md)
also records the cost of the earlier Sonnet validation query.

The last command measures repeated SQL in a single PowerShell session. A new
process per shell call cannot benefit from worker reuse. The 21 warm samples
alternate the order of CLI and worker and check identical text and worker PID.
The first worker request is measured separately.

For a model trial, start fresh sessions in the repository root using the exact
two prompts for each model. Keep the original fixture bytes across conditions.
Record provider usage and per-call counts, including refusals. Do not retry or
pool with previous models. In a separate archive with the same runs.json format,
use `python bench/choice_sessions.py report --archive PATH` and then `check`.
Only the model sessions use provider tokens. Change the scenario version when
changing prompts or models.

Start with the [model session comparison](results/agent-trials/2026-12-15-candidate/README.md)
for end-to-end questions. Run `python bench/agent_sessions.py --check` to verify
answers and per-call token sums offline. Run `python bench/session_probe.py PATH_TO_BYKIT`
to replay the observed tool issues and measure startup text in a temporary project.
Neither command sends a model request. Keep these results separate from CLI output counts.

The [installation trial](results/agent-trials/2026-12-15-install/README.md)
compares fresh sessions before and after restoring the actual installation.
Models chose their own tools. Failed and excluded attempts are recorded.
The [RTK extension](results/agent-trials/2026-12-15-rtk/README.md) uses the same
prompts and separates confirmed command filtering from installation alone.

The [single-turn model trial](results/agent-trials/2026-12-15/README.md) records
the exact tasks, answers, CLI commands and separate provider and local resource
measurements for Sol 6.2, Opus 5.5 and Neon 4. These experimental observations
stay outside the release tables. The [ten-repeat trial](results/agent-trials/2026-12-15-repeat/README.md)
alternates which tool set goes first and checks session totals against per-call records.
Both experiments compared prescribed CLI routes with Bykit installed in both arms.
The [startup context audit](results/agent-trials/2026-12-15-repeat/README.md#startup-context-audit)
explains which Bykit instructions remained visible.

See the [versioned results](results/README.md), [cross-platform benchmark tables](../docs/benchmark-tables.md), [methodology](../docs/benchmarks.md) and [workflow benchmarks](../docs/feature-benchmarks.md).

```
python bench/run.py                       # fixtures only, prints markdown tables
python bench/run.py --bykit target/release/bykit.exe
python bench/perf_suite.py --bykit target/release/bykit.exe --fixtures-only --json target/perf.json
python bench/run.py --corpus DIR --corpus-repo GIT_DIR   # optional real edits, read from outside the repo
python bench/usage.py --roots DIR [DIR ...] [--since YYYY-MM-DD]   # bykit vs inline python/node per ISO week
python bench/gen_fixtures.py              # regenerate bench/fixtures (synthetic only)
python bench/compare_refs.py --bykit target/release/bykit.exe --before PATH_TO_PREVIOUS_BINARY --browser PATH_TO_CHROME --agent-browser PATH_TO_BINARY --playwright-cli PATH_TO_JS --out target/refs.json
python bench/feature_suite.py --bykit target/release/bykit.exe --out target/feature-benchmarks.json
```

- `feature_suite.py` measures task workflows (CLI vs `--flow` vs `bykit mcp --browser` plus independent command probes for `context`, `diagnose`, `impact`, `diff --semantic`, `read --changes`, `check --affected`, `page --extract`, `page --session ... --annotate`, and `page --session ... --back`/`--forward`). See [session measurements](../docs/feature-benchmarks.md).
- `compare_refs.py` runs local experiments only (exercising `page` session flags such as `--interactive`, `--changes`, and ref actions; not part of the published release dataset). Requires tiktoken. The previous
  binary, agent-browser executable and Playwright CLI JS entry are optional.
  If the `--before` binary supports compact refs, add `--before-interactive` for an
  A/B run with the same scoped `--interactive` calls in `focus` and `links-focus`
  and the same selected-button checks in `focus`. The report records
  `before_interactive`. The default baseline uses `--a11y`, and `changes` runs only
  on the candidate.
  Use `--site DIR` to pin a copy of the static site. By default this uses
  `site/` if it has HTML files, otherwise `site/ui/dist/`. Each tool gets a warm, isolated
  session in the same browser build. By default two warmups precede ten measured
  runs, rotating tool order. Timings sum CLI calls and any required snapshot file
  reads. Output and shell command tokens are counted separately with o200k_base.
  Full snapshots and scoped controls are separate tasks. Three button clicks
  must reach the expected titles and preserve distinct references to every task.
  The changes case reconstructs the controls from one snapshot and three deltas.
  The two-link trip checks both destinations using a fresh snapshot on each page.
  The scoped trip reads the header and current heading. Playwright runs only full
  scenarios, using its automatic post-click snapshots. If a destination is
  missing, one extra read is counted in time, tokens and retries. No timing is published
  when a required check fails.
- Tokens: tiktoken `o200k_base` if installed, else chars/4 (labelled in the output).
- For shareable CLI and MCP checks, `perf_suite.py --fixtures-only` skips personal session history
  and telemetry. It counts response tokens only. The MCP handshake includes the compact JSON
  results of both `initialize` and `tools/list`. Older reports counted only the tool list.
  Compare totals within one suite. The separate `compare.py` reports include command tokens.
- Edit arms: python heredoc, `bykit edit` plan, native Edit calls (simulated, exact-match; the real tool
  may normalise line endings), raw patch (`arms_patch.py`: per change the cheaper of minimal whole-line hunks and an `@@ old`/`@@ new`/`@@ end` fragment, run through `bykit edit`).
  Results are compared byte-for-byte with a reference result; CRLF/LF-only differences are the
  "EOL damage" column. The python arm's CRLF task uses the common text-mode read pattern.
- Read checks use exact path and line pairs, JSON objects, missing keys, ordered SQLite rows
  and table counts. The locale presence probe checks the status of each key.
- bykit runs use a temp `LOCALAPPDATA`/`XDG_STATE_HOME` and `BYKIT_STATS=off` (`make_env` in `run.py`,
  shared by `compare.py` and `compare_rivals.py`; `arms_patch.py` and `ab.py` set it too), so benchmark
  calls never reach the real stats log.
- `benchenv.py` holds what the scripts share: temp folders removed at exit, process cleanup, CPU time and
  peak memory of each call's processes, the recorded environment and the filter for personal data.
  On Linux and macOS a sampler thread adds the processes `wait4` does not see, such as browser
  daemons ([methodology](../docs/benchmarks.md#cpu-time-and-memory)); `python bench/benchenv.py
  selftest` checks it with a double-forked daemon of known CPU time and memory, and exits 1 on a
  failed check.
- `usage.py` counts these subcommands in agent transcripts: diff, json, check, run, edit, replace, find,
  sql, shot, page, port, serve, wait, read, init, stats, mv, ask.
- `--corpus DIR` expects `DIR/good.pkl` (list of dicts: `rev`, `rel`, `path`, `reps`, `body`) and blobs
  from `--corpus-repo` (or `BENCH_CORPUS_REPO`). The pickle is loaded with `pickle`: use only your own files.
  Python-script results on a corpus depend on the OS (default text-mode writes use CRLF on Windows).

## Speed and tokens against other tools

### Compare replacement writes with and without rollback

Build the benchmark binary in a separate target directory. The regular CLI never
accepts `--bench-in-place`. On Windows add `.exe` to the binary path.

```sh
cargo rustc --release --locked --bin bykit --target-dir target/replace-bench -- --cfg bykit_bench
python bench/compare.py --bykit target/replace-bench/release/bykit --only replace_pairs --skip-browser --runs 7 --warmup 1 --out target/replace-bench/pairs.md --json target/replace-bench/pairs.json
```

The harness creates disposable trees, interleaves all four commands and checks
every file under `src` after each run, including warmups. It restores the inputs
outside the timer. Each pair gets its own Bykit baseline and raw timing samples.

- **Rollback** compares normal `replace --apply` with a Python script that stages
  all outputs and backups, checks original bytes before each move and rolls back
  earlier moves on failure. Python syncs each output separately. Bykit can batch
  these operations on supported filesystems.
- **In place** compares parallel Bykit overwrites with a sequential Python
  overwrite loop. Neither stages, syncs or restores a partial write. Bykit keeps
  its normal planning, path checks, match limits and report. Both Python scripts
  read the generated TSX files and the untouched TypeScript file.

Use this mode only on generated fixtures. The benchmark build checks the supplied
workspace and output paths before direct writes. These local comparisons stay
outside the release totals and the usual `replace` suite.

### Standard suites

```
python bench/compare.py [--scale small|large|both] [--runs N] [--browser PATH | --skip-browser] \
    [--label TEXT] [--out FILE.md] [--json FILE.json]
python bench/compare_rivals.py [--rtk PATH/rtk] [--agent-browser PATH/agent-browser] [--browser PATH] \
    [--scale small|large|both] [--runs N] [--label TEXT] [--out FILE.md] [--json FILE.json]
python bench/ab.py OLD NEW [--scenario NAME]... [--runs 30] [--warmup 3] [--label TEXT] [--out FILE.md] [--json FILE.json]
python bench/check_cli.py OLD NEW [--only find,symbol,diff,replace] [--runs 21] [--edits 7] --out FILE.json
python bench/gaps.py OLD NEW [--part find|shot]... [--label TEXT] [--out FILE.md] [--json FILE.json]
```

- `check_cli.py` alternates two release builds with ripgrep, Python or Git. It checks default
  output across builds, measures unnumbered method bodies separately, and checks each file
  under `src` after every replace. Its JSON has a paired comparison and a matrix supplement.
  See [the methodology](../docs/benchmarks.md) for timing and coverage details.
- `compare.py`: bykit against `rg`, `grep`, `git grep`, `cat`, `sed`, `jq`, `sqlite3`, `git diff`,
  PowerShell/netstat (Windows) or `lsof` (Linux, macOS), `python -` / `node -e` scripts and a Python
  Playwright script (`pip install playwright`; nothing is downloaded). Also: YAML and TOML edits
  against Python scripts, and `wait` against `curl` and Python loops (with their usual pause, and
  with bykit's 0.1 s). `--skip-browser` leaves out `shot` and `page`.
- Browser choice in `compare.py`: without `--browser` on Windows, Playwright uses Edge and bykit
  its own choice, as in the results before 0.3.0. These can differ: bykit takes Chrome in
  `C:\Program Files` before Edge in `C:\Program Files (x86)`. With `--browser` both use that one;
  on Linux and macOS both always use the same one. The environment line names each browser.
- YAML/TOML rows: correct means the original file with only that value changed. Otherwise the cell
  says whether all values still match, and counts lost comments, changed lines and changed line
  endings as damage. Their Python scripts need PyYAML, tomli-w or tomlkit; without them, their
  rows are skipped.
- `compare_rivals.py`: bykit against RTK (Rust Token Killer) and Vercel agent-browser, plus real
  `pytest`, `cargo test`, `tsrs` (7.1.0 in CI), `tsc`, ESLint and Vitest runs (each only when installed; Vitest from
  `PATH` or `$BENCH_VITEST`). RTK state goes to a temp dir (`RTK_DB_PATH` and friends), so a
  local RTK history is not touched; agent-browser gets a fresh session and temp profile per run,
  and its sockets go to a temp dir (`AGENT_BROWSER_SOCKET_DIR`, which its help does not list).
  Both browser tools drive `--browser` (bykit through `BYKIT_BROWSER`). Use agent-browser's native
  binary, not its Node launcher (see the versions below).
- jest through `npm test`: real jest from `PATH` or `$BENCH_JEST`. Without it, npm replays
  `fixtures/jest/npm-test-jest-30.5.2.log`, recorded from real jest 30.5.2 on the same generated
  suite (its one time value is replaced by `1 s`). The table says which one ran; a replay's times
  are not jest's. `rtk jest` needs real jest. A bykit that prints only its generic digest here
  keeps its row and its score, with a note.
- `page --network` and `--a11y` run against `agent-browser network requests` and
  `agent-browser snapshot` (`snapshot -s CSS` for one part of the page). Except for `read` and
  the open-page latency table, agent-browser runs twice in each browser table: one call per
  step, and all steps in one `agent-browser batch` call.
- `rtk lint` must name the linter (`rtk lint eslint src`). `rtk lint src` takes `src` as the linter
  and runs `npx --no-install -- src`, which asks the npm registry for a package of that name: do not
  run it. RTK starts `pytest` from `PATH`, so the script folder of the Python that runs the
  benchmark comes first; if that still finds another Python's pytest, the row is skipped.
- `ab.py` compares two bykit binaries: each has its own state folder and session, they alternate
  and swap which goes first. Scenarios: `diff`, `find`, `page`, `shot`, `session`, `session-click`
  (`--scenario`, repeatable). Exit code, stdout, stderr and PNG bytes must match on every timed run.
  Only the session name and state folder are normalised; any other difference is reported as a
  mismatch, and the script exits 1. `diff` also times the git commands behind it (read from git's
  own trace of each binary), one by one and all at once, plus `git diff --stat`. This shows the
  lowest time possible. Differences come with a 95 % interval: if it includes 0, there is no clear difference.
- `gaps.py` measures what the other scripts do not. It writes its own files, because
  `charts.py` draws every scenario in those of `ab.py`. It exits 1 after a wrong answer or a
  failed run. How it measures is at the top of the file.
  - `find`: OLD against NEW without an anchor, with `$` and with `\z`, each on LF and CRLF
    files. The number of matches is checked. Versions before 0.3.0 can miss matches of an
    anchor on CRLF; the report then says that the times are not for the same result.
  - `shot`: NEW only, `--full-page` on pages of 8,000 px (one capture), 16,000 px (2 joined
    pieces) and 48,000 px (6 pieces). It measures time and memory in separate runs. Memory
    sampling covers bykit and its browser processes, using `ps` on Linux and macOS or the
    optional Python package `psutil` on Windows.
- `--label TEXT` is printed above every table, so a copied table keeps it. Every report records the
  OS, architecture, CPUs, commit, and the versions of bykit, rg, git, Python and Node, plus RTK,
  agent-browser and the browser where used. User names, host names, home and temp paths are
  replaced, and a file is not written if any are still found.
- An arm that cannot run keeps its row with `skipped: <reason>` (not installed, another platform,
  a rival not given, a bykit without the feature). A hang shows as `failed`. Only bykit's
  "not implemented", "unexpected argument", "unrecognized subcommand" or "YAML and TOML are
  read-only" counts as a missing feature. That check runs the bykit arm once, so every other arm
  in that table gets one extra warmup too.
- A passed check describes only what was tested. `contracts.py` separates comparable
  results from reference rows, including page limits, log summaries, full files and PNG counts.
  Ratios require a preselected Bykit command and a matching output check. Failures never
  trigger a switch to a cheaper baseline. Exact checks include warmups and timed runs.
- Git workloads separately test relative paths, per-file additions and removals, and a
  single complete patch. The paths-only task has no Bykit arm. See [the method](../docs/benchmarks.md).
- Arms take turns in every table, and no arm always goes first. `port --kill` and `serve` also
  have 1 warmup. The generated repo sets `core.autocrlf=false`, so every git, also one started by a
  wrapper, sees the same content.
- Known differences that are not evened out: bykit's `shot` and `page` times include deleting their
  browser profile, and agent-browser's profiles are deleted after the run, untimed. `run` keeps a
  full log on disk; the plain commands don't. The smaller read and find pages are real
  output, but their cells say how much they hold.
- Inputs are generated in a temp dir and removed afterwards, also after an error. Port arms kill
  only listeners the script started; other leftovers are stopped only if their command line names
  this run's random temp folder. On Linux and macOS, child processes also get their own `TMPDIR`,
  because a killed Chromium leaves folders there. rg is taken from `PATH`, `$BENCH_RG`, or the
  newest rg bundled with VS Code or Cursor.
- On Windows, use the base Python. `compare.py` and `compare_rivals.py` refuse to run in a venv:
  its `python.exe` starts the real Python as a second process, which slows the Python arms and
  gives the port rows the wrong process ID. Put extra packages in a folder on `PYTHONPATH`.
- Status: the 0.3.0 results in [results/](results/README.md) come from these scripts, on Windows and
  in Linux (Docker). The macOS workflow has never run.

### Changes since the older results

The files in `results/` from before 0.3.0 are unchanged, but their rows can't be compared with the
0.3.0 rows:

- **ESLint against RTK:** the published `rtk lint` row (53 tokens, 0 %) ran `rtk lint src`, the wrong
  call described above. It says nothing about RTK's ESLint filter. On Linux with RTK 1.2.1,
  `rtk lint eslint src` shows every file, rule and the total. Why the Windows run printed counts
  was not checked. Both the call and the score have changed.
- **Scores:** `tsc` (plain `tsc` was 86 % only because of the missing total), `rtk jest`, and any
  cell that used to match part of a longer name or number or round up to 100 %. Tokens and
  times are unaffected.
- **Times:** `port --kill` and `serve` (arms used to run one after another, without a warmup),
  `diff` and `rtk git …` where the user's `core.autocrlf` is not `false`, and `rtk pytest`,
  which may have used another Python's pytest.
- **Screenshots:** the old count also included PNGs left by earlier runs, so 4/4 didn't show that
  every run worked.
- **New arms, not in the older tables:** `agent-browser batch`, `grep` and `rtk grep` without
  `node_modules`, the faster `wait` loops and `rg --path-separator // | xargs sed` (Windows).
  In the older browser tables, agent-browser was never given its one-call mode.
- **Agent shell:** the 0.3.0 runs set `CLAUDECODE=1`, which shortens Vitest's and jest's plain output
  (see [Final runs](#final-runs)). The older runs did not record whether it was set.

### Pinned tools

| tool | version | source |
|---|---|---|
| Docker base images | `node:24.22.1-trixie-slim`, `rust:1.99.0-trixie` | by the digest of each multi-platform index, read from the Docker Hub registry |
| GitHub actions | checkout v4.4.0, upload-artifact v4.6.2 | `bench.yml` only, by commit: the commit each `v4` tag pointed to |
| RTK | 1.3.0 | GitHub release of [rtk-ai/rtk](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), checked against its published SHA-256. Other packages share the name, including the `rtk` crate. |
| agent-browser | 0.45.0 | npm `agent-browser`, installed with `--ignore-scripts`. Its install script only relinks the launcher, and downloads the native binary if its package is missing. The binary comes from `@agent-browser/cli-*` (`bin/agent-browser[.exe]`) and runs without that script. It never installs a browser here. |
| ripgrep | 16.0.0 | GitHub release (all three platforms), checked against its published SHA-256 |
| tokf | 0.2.54 | GitHub release of [mpecan/tokf](https://github.com/mpecan/tokf/releases/tag/tokf-v0.2.54) (Linux image), checked against its published SHA-256 |
| jq, yq, fd, sd, ast-grep | jq 1.8.2, yq 4.54.3, fd 10.5.2, sd 1.1.0, ast-grep 0.51.3 | GitHub releases (Windows `compare_extra.py --windows-tools`) |
| Playwright CLI | 0.1.25 | npm `@playwright/cli`, with `--ignore-scripts` |
| npm | typescript 5.9.2, eslint 9.36.0, vitest 5.1.0, jest 30.5.2 | with `--ignore-scripts` |
| Python | tiktoken 0.12.0, pytest 9.0.0, playwright 1.65.2, PyYAML 6.0.2, tomlkit 0.15.3, tomli-w 1.2.0 | PyPI |

Not pinned:

- **What the npm and Python packages depend on.** Only the packages in the table have fixed versions.
  Lock files would not stay small: `package-lock.json` has 6,171 lines for 441 packages, 69 of them
  for one platform only, and hashes for every platform's Python files would be more than 300. A
  later build can therefore get newer dependencies. Use one image for all runs you compare.
- **Debian packages** (Chromium, git, SQLite, Python, …), which come from the current Debian
  repository. Reports record the Chromium, git, SQLite and Python versions.
- **macOS:** `macos-latest`, with the Rust, Python, Node, git and browser it comes with. Reports
  record these versions, except Rust (in the workflow log) and the macOS runner image.
- **Windows:** whatever is installed, apart from the tools in the commands below.

### Final runs

Run these on an idle machine, with no other builds, agents or containers running. Build once, then
run one job at a time, and do not rebuild between them. Use the same files for every report from one
platform. Every table needs a label.

1. Build the release binary once: `cargo build --release --locked`.
2. Windows: `compare.py`, then `compare_rivals.py`, then `ab.py`.
3. Linux: build the image, then run `linux.sh all` in one container. Do not run it alongside step 2.
4. macOS, and `gaps.py` on Linux: start the workflow by hand (below).

**Agent shell.** Vitest and jest print a shorter report when they detect a coding agent's shell. bykit
is compared for agents, so the runs set `CLAUDECODE=1`, on Windows and in the container. In a
check of the plain commands on Windows, with everything else unchanged, this reduced Vitest's output
from 1,072 to 721 tokens and jest's (through `npm test`) from 747 to 558; bykit's and RTK's
answers differed by at most 3 tokens, about as much as from run to run. The plain output of tsc,
ESLint and pytest did not change.

Windows (PowerShell, from the repo root). `$tools` is any folder outside the repo. The Git Bash tools
(`grep`, `sed`, `cat`, `xargs`, `bash`, `curl`) must come first on `PATH`, before Windows' own
`bash.exe`. All three scripts use the same browser; without `--browser`, the last two would choose
Chrome if it is installed:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'; $env:CLAUDECODE = '1'
python -m pip install --no-deps --target $tools\pydeps tomlkit==0.15.3 tomli-w==1.2.0
Push-Location $tools; '{"private":true}' | Set-Content package.json
npm install --ignore-scripts --save-exact agent-browser@0.45.0 vitest@5.1.0 jest@30.5.2; Pop-Location
# rtk.exe: unpack rtk-x86_64-pc-windows-msvc.zip from the RTK 1.3.0 release
# jq.exe: rename jq-windows-amd64.exe from the jq 1.8.2 release (SHA-256 a6fc67fedaf9128a3309a1e2ebb8b986aeccf70122ee46d2cb4849e423f0c627)
$env:PATH += ";$tools\jq"
$env:PYTHONPATH = "$tools\pydeps"
$env:BENCH_VITEST = "$tools\node_modules\.bin\vitest.cmd"
$env:BENCH_JEST = "$tools\node_modules\.bin\jest.cmd"
$new = "target\release\bykit.exe"; $label = "Windows 11, bare metal"
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
python bench/compare.py --bykit $new --browser $edge --label $label --out $out\compare-windows.md --json $out\compare-windows.json
python bench/compare_rivals.py --bykit $new --browser $edge --label $label --rtk $tools\rtk.exe `
    --agent-browser $tools\node_modules\@agent-browser\cli-win32-x64-msvc\bin\agent-browser.exe `
    --out $out\rivals-windows.md --json $out\rivals-windows.json
python bench/ab.py OLD.exe $new --browser $edge --label $label --out $out\ab-windows.md --json $out\ab-windows.json
```

### Linux in Docker

`Dockerfile.linux` holds Rust 1.99.0, Node 24.22.1, Python, git, Chromium, SQLite and the tools
above, for x86_64 only (the build checks). Sources are copied in through the allowlist in
`Dockerfile.linux.dockerignore` (about 1 MB; the repo root needs no `.dockerignore`), and bykit is
built as a release build. Benchmarks run as a normal user, with their workspace on the container's
own disk; nothing is mounted. Chromium cannot start a sandbox under Docker's default profile ("No
usable sandbox!"), so the wrapper `chromium-bench` adds `--no-sandbox`, only in the container and
through `BYKIT_BROWSER`. `--init` is needed: without it, no process collects exited browsers, and a
closed one can still look alive. `--shm-size` gives Chromium more than Docker's 64 MB.

The image freezes the sources, so build it after the last source change. `git archive` below only
reads the repo; the old version is then built in the container with the same toolchain. Use
PowerShell (Git Bash rewrites `/paths`; set `MSYS_NO_PATHCONV=1` there):

```powershell
docker --context=default buildx build --builder default --load -f bench/Dockerfile.linux -t bykit-bench-linux:0.3.0-dev `
    --build-arg BENCH_COMMIT="$(git rev-parse --short HEAD) + uncommitted changes" .
git archive --format=tar -o $out\old.tar v0.2.5
docker create --init --shm-size=1g -e CLAUDECODE=1 --name bykit-bench-run bykit-bench-linux:0.3.0-dev bench/linux.sh all /tmp/old.tar
docker cp $out\old.tar bykit-bench-run:/tmp/old.tar
docker start -a bykit-bench-run
docker cp bykit-bench-run:/home/bench/out $out\linux
docker rm bykit-bench-run
```

**Peak memory on Linux.** Linux charges a child's `ru_maxrss` with the memory of the process that
forked it, so in the run above every command shows at least the harness's own ~110 MB. Take Linux
peak memory from a second, memory-only run in which GNU `time` starts every command
(`BENCH_MAXRSS_WRAPPER`); its times are not used, because the wrapper adds an exec to every call.
Merge it with `publish_matrix.py --peak-from "linux:Usual tools" JSON MD` (one per suite):

```powershell
docker create --init --shm-size=1g -e CLAUDECODE=1 -e BENCH_MAXRSS_WRAPPER=/usr/bin/time -e BENCH_OUT=/home/bench/peak `
    --name bykit-bench-peak bykit-bench-linux:0.3.0-dev bash -c "bench/linux.sh compare --runs 5 --warmup 1 && bench/linux.sh rivals --runs 5 --warmup 1 --browser-runs 3"
docker start -a bykit-bench-peak
docker cp bykit-bench-peak:/home/bench/peak $out\linux-peak
docker rm bykit-bench-peak
```

- Keep `--builder default`. Without it, `docker buildx build` uses your selected builder, and
  starts it if it is stopped. buildx only accepts the builder of another Docker context if the
  command also names that context, so `--context=default` is there too (it changes no setting).
  Check that this context and your current one reach the same engine (`docker --context=default
  info` and `docker info`); otherwise the image ends up in another engine. The build uses that
  builder's cache.
- One job: replace `all /tmp/old.tar` with `compare`, `rivals`, or `ab /tmp/old.tar`, plus options.
  Without an archive, `all` says it skipped `ab.py`.
- bykit's tests: `docker run --rm --init --shm-size=1g bykit-bench-linux:0.3.0-dev bench/linux.sh test`
  (sets `BYKIT_REQUIRE_BROWSER=1`). Only the benchmark scripts set `BYKIT_STATS=off`, because
  some of these tests check the stats log.
- The CPU and memory sampler: `docker run --rm --init bykit-bench-linux:0.3.0-dev python
  bench/benchenv.py selftest` (about 10 s; exit code 1 on a failed check).
- Every table carries this label, with the architecture from `uname -m`: "Linux x86_64 in Docker
  (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with
  the Windows rows." `linux.sh` checks that the kernel is WSL2 and stops otherwise unless
  `BENCH_LABEL` is set. A container cannot check that the host is Windows 11. Reports record the
  CPUs and any CPU quota; with the Kiri engine, `docker info` says 2 CPUs but the container has 32.

### GitHub workflow

`.github/workflows/bench.yml` runs only when started by hand. On `macos-latest`, it builds this
version and `old_ref` (default `v0.2.5`), runs `compare.py`, `compare_rivals.py`, `ab.py` and
`gaps.py` one after another, and uploads the results as `bench-macos`. On `ubuntu-latest`, outside
Docker, it builds both versions, runs only `gaps.py` and uploads `bench-linux`. With `only=gaps`,
macOS runs only `gaps.py`, too. Start it with the GitHub CLI, then download the results:

```
gh workflow run bench.yml --ref BRANCH -f old_ref=v0.2.5 -f only=gaps
gh run list --workflow bench.yml
gh run download RUN_ID
```

`BRANCH` must be on GitHub, with this version of the workflow. GitHub only lets you start a
workflow by hand if its file is also on the default branch. The results of `gaps.py` are
`gaps-macos.md` and `gaps-macos.json` in `bench-macos`, and `gaps-linux.md` and
`gaps-linux.json` in `bench-linux`.

**It has never run.** `actionlint` has not checked the Linux job, `only` and the `gaps.py` steps.
The rest parses and `actionlint` accepts it, but
macOS behaviour (BSD `sed` and `grep`, `lsof`, the browser, the tools above) is untested. ripgrep
and RTK are pinned for Apple silicon; on another runner, RTK rows are skipped, and ripgrep rows
are too unless the runner already has `rg`. The runner is a shared virtual machine, so each
table is labelled to be compared only within itself.

- Current results: [results/README.md](results/README.md).

## Charts and demo

Both tools read or record real results; no number is typed in. Run them after the final runs,
with the variables from there (PowerShell, from the repo root):

```powershell
cmd /c "python bench/charts.py --windows $out --linux $out\linux --out assets > $out\charts.md"
python bench/demo/demo.py --bykit $new --browser $edge --out assets
```

Both print the `<picture>` Markdown for the README. For each platform, `charts.py` prints `summary`
and then `scripts`, each below a sentence that says what it compares; keep both visible and in this
order. Every other chart is in its own `<details>` block (keep the blank lines, GitHub needs them). `cmd /c`
keeps the file in UTF-8; `>` in Windows PowerShell 5.1 writes UTF-16. `--link` changes the image path
in the Markdown (default: the name of the `--out` folder).

The SVG generator uses explicit eligibility recorded by the harness. Historical
reports without this field are unranked. Use the matrix for the original figures.

**`charts.py`** (standard library only) writes `summary`, `scripts`, `tokens`, `time`, `rivals-tokens`,
`rivals-time` and `versions` as `NAME-PLATFORM-light.svg` and `-dark.svg`: 14 files per platform.
Without `--linux` it makes only the Windows charts. It lists everything it left out and exits 1 when
a file is missing or refused, or when the files of one platform have different versions, commits or
labels.

- `summary` (tokens only) has seven tasks, one per kind of work. The list and the rule behind it are
  in `SUMMARY` in the script. The rule uses the README's "Why" table and the order of the reports,
  never a result: do not change the list because of one.
- Each summary row compares bykit's `base` arm with the best other tool: the lowest complete arm
  from both `compare.py` and `compare_rivals.py`, which give these tasks the same input and checks
  (editing is only in `compare.py`). So it needs both files, from the same version, commit, label,
  system and workspace size. A row says why when there is nothing to compare: for example when no
  RTK or agent-browser arm ran, or when bykit's own count differs by more than 5% between the files.
- Summary bars start at zero and can be compared only within a row. The headline and percentages come
  from the data, and so does the note on how many of all measured tasks bykit loses. Times are only
  in the detailed charts: they depend on the machine and are noisy.
- `scripts` (tokens only, drawn like `summary`) compares bykit only with the kinds of script in the
  README's "Why" table. It needs only the `compare.py` file. `SCRIPTS` in the script maps every row
  of that table, in its order, to every `compare.py` task that does the same work, with a reason. It
  never uses a result: do not change it because of one. Image crops have no task, and JSON updates
  only have the locale tasks; the chart says so. The YAML and TOML edits are left out because that
  row counts JSON. Reading one method and waiting for a server fit no row.
- A script is code the agent writes (inline Python or Node). Ports are the exception: their row is
  about commands that differ by OS, so PowerShell and `netstat`, or `lsof`, count. Ordinary tools do
  not: `jq`, `sqlite3`, `sed`, the agent's edit tool, or `python -m http.server`, which starts a
  finished server. Of the listed scripts, the lowest complete one counts. All of them must have run,
  or the task is not compared. If none is complete, the row has no script bar, win or loss. It shows
  the best share that was right (such as 7 of 8) if every listed script has one below 100%.
- Because it has no other tools, its footer says how the compared tasks end against the best usual
  tool, and where that changes the result. Its scripts are the benchmark's own, not transcript ones.
- Both short charts use one layout for laptops and phones (text is at least 10 px at 360 px wide). GitHub's
  Markdown API keeps `media="(prefers-color-scheme: dark) and (max-width: 600px)"`. But for readers
  who chose a light or dark theme, its page script replaces that value and drops the width, so a
  separate phone version could show up on a laptop (checked in November 2026).
- The detailed charts have a fixed list of every measured task, from the largest workspace in the
  file. Arms that failed the correctness check are counted, never drawn. bykit's number is always its
  `base` arm; the others show their lowest complete arm. The alt text names every task bykit loses.
- Linux files need the Docker label, which is on every Linux chart. The platforms never share one.
- For test runs, add `--draft` and an `--out` outside the repo. A label or commit with "smoke",
  "draft", "provisional" or "worthless" always makes a draft. Drafts cannot be written to the repo.
- The same input gives the same bytes. Charts use the reader's system font.

**`demo/demo.py`** needs Pillow, pytest, git, ffmpeg and a Chromium-family browser, and port 5173
must be free. It records bykit on a small temporary project and writes `demo.gif` (about 24 s, at
most 3 MB) and `demo.png` (a still of the last scene). It stops when a command fails, its result is
wrong, or private data would be shown. Only pytest's time and the log path are replaced, by
`<time>` and `<log file>`.

- The font is an installed Ubuntu Mono, or `--font FILE`. Use only fonts whose licence allows this.
- The same bykit, pytest, Pillow, font and browser give the same frames; compare the printed
  checksum. Another ffmpeg version can still change the GIF's colours and size.
- The Markdown shows `demo.png` to people who prefer less motion. GitHub's Markdown API keeps
  `media="(prefers-reduced-motion: reduce)"` (checked in November 2026). Whether github.com then
  shows the still has not been checked: look at the pushed page with reduced motion turned on.
