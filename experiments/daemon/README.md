# BykitDaemon PowerShell module (PowerShell 7.2+, Windows)

This is an opt-in module you build from source. `BykitDaemon.psm1` keeps one hidden
`bykit daemon --stdio` worker per PowerShell session, so repeated read-only lookups skip
process start-up. It changes no profile, alias or global setting. Import it only where
you want it.

## Build

```powershell
cargo build --release --target-dir target/daemon
```

The `daemon` Cargo feature is on by default, so every build contains the `bykit daemon`
command. To leave it out, build with `--no-default-features`; this module then cannot
start a worker. Use stays opt-in: nothing starts a worker unless you import this module
and call `Invoke-BykitFast`.

## Install for your user

Run this from the repository root after a fresh build. It copies the module and a private
copy of the binary into a new `BykitDaemon` folder under your user module path. It stops
without changing anything if that folder already exists. It does not edit your profile,
add aliases or change PATH.

```powershell
$modules = [System.IO.Path]::Combine([Environment]::GetFolderPath('MyDocuments'), 'PowerShell', 'Modules')
$dest = [System.IO.Path]::Combine($modules, 'BykitDaemon')
if (Test-Path -LiteralPath $dest) { throw "$dest already exists; remove or rename it first" }
New-Item -ItemType Directory -Path ([System.IO.Path]::Combine($dest, 'bin')) | Out-Null
Copy-Item -LiteralPath experiments/daemon/BykitDaemon.psm1 -Destination $dest
Copy-Item -LiteralPath target/daemon/release/bykit.exe -Destination ([System.IO.Path]::Combine($dest, 'bin'))
```

Then load it in any session where you want it:

```powershell
Import-Module BykitDaemon
```

To update, run `Remove-Module BykitDaemon` in open sessions, delete the folder and install
again. To uninstall, delete the folder.

To use it from the repository without installing:

```powershell
Import-Module ./experiments/daemon/BykitDaemon.psm1
```

## Which binary the worker uses

The worker binary is chosen in this order:

1. `BYKIT_DAEMON_BIN`, which must be an absolute path. A relative or missing path means no
   worker, and requests fall back to the CLI. Later candidates are never tried. Example:
   `$env:BYKIT_DAEMON_BIN = "$PWD\target\release\bykit.exe"` to use your ordinary build.
2. `bin\bykit.exe` next to the module (the installed layout).
3. `target/daemon/release/bykit.exe` in the repository, when loaded from
   `experiments/daemon`. That separate target folder keeps this build away from your
   normal `target/release`.

PATH is never searched for the worker. It is only used to find plain `bykit` for the CLI
fallback.

## Usage

```powershell
Invoke-BykitFast read src/main.rs --lines 1:40
Invoke-BykitFast find "fn main" src
Invoke-BykitFast symbol Config src
Invoke-BykitFast json Cargo.toml package.version
Invoke-BykitFast diff --name-only
$LASTEXITCODE                 # exit code of the last request

Get-BykitDaemonStatus         # Running, Pid, memory, MemoryLimitMiB, RecycleCount,
                              # LastRecycledPid; never starts a worker
Stop-BykitDaemon              # stop the worker now
Remove-Module BykitDaemon     # also stops it
```

Arguments are passed through as strings, unchanged. Stdout lines go to the pipeline,
stderr is written to the console's stderr, and `$LASTEXITCODE` is set as with plain `bykit`.

## Behaviour

- Starts the worker on the first `Invoke-BykitFast` call, in the current folder, as
  `bykit daemon --stdio --idle-seconds 600 --memory-mib N`.
- Protocol: one JSON line per request on stdin (`{"args":["read","file"]}`), one reply
  line on stdout (`{"code":0,"stdout":"...","stderr":""}`). There is one request in flight
  at a time. Closing stdin stops the worker, and it also exits by itself after 600 idle
  seconds.

## Memory guard

- The worker's limit is `BYKIT_DAEMON_MEMORY_MIB`, a whole number from 1 to 65536 written
  as plain digits. When unset, the limit is 32. Any other value is refused before a worker
  starts (exit 2), and the value is not echoed.
- After each request the worker frees its reply buffers and checks its working set (RSS).
  If it is still over the limit, the worker sends the normal reply with `recycle: true`
  added and exits cleanly.
- The module uses that reply exactly once. It then disposes of the worker and counts the
  recycle in `RecycleCount` and `LastRecycledPid`. The next call starts a fresh worker.
  A completed request is never replayed.
- The check runs only after a request. A peak during a request (a large `find`, say) can
  go well over the limit and is not stopped; only memory that stays resident afterwards
  triggers a recycle. This is a guard against slow growth, not a hard memory cap.
- Debug builds use more memory. Set a higher limit for them, or every request will recycle.
  A limit of `1` forces a recycle after every request, which is useful for testing.
- The worker keeps no file contents between requests: every request reads files from
  disk, so a rewrite that keeps the same size and modified time is still seen. State the
  plain CLI keeps (its cache, `--changes` baselines) and user profiles are left alone.
- Starts a fresh worker when the folder (compared case-sensitively), any environment variable (including
  `BYKIT_READ_ONLY` and other governance settings) or a config file (`%APPDATA%\bykit\bykit.json`,
  `.bykit.toml` or `bykit.json` in the folder or a parent) changes. Only a SHA-256 hash of
  these is kept; nothing is logged.
- Allowed: `read`, `find`, `symbol`, `json`, `diff`. Refused before anything runs, with no
  fallback: other commands, `read --changes*`, `json --set/--set-each/--delete/--expect-each`,
  and a `-` (stdin) argument. Use plain `bykit` for those.
- Falls back to ordinary `bykit` (on PATH, else the worker binary) when the worker is
  missing, fails to start, crashes or sends a broken reply. A failed start is retried
  after 30 seconds. Replies with `rejected: true` are printed and never retried.
- `BYKIT_NO_DAEMON=1` stops a running worker and sends every request straight to the CLI.
- `Remove-Module BykitDaemon` stops the worker. When PowerShell exits, the worker sees its
  stdin close and exits on its own.

## Smoke test

`smoke.ps1` checks the lifecycle in a temporary folder:

- status without auto-start, and a stable PID
- same-size rewrites
- large outputs (about 2 MB, non-ASCII) matching the plain CLI exactly
- refused `json` edits, `--changes`, and invalid memory limits
- folder, environment and memory-limit recycling
- forced recycles with a limit of 1: two requests in a row both answer correctly, use
  different PIDs, and leave no worker processes behind
- stop and restart, opt-out, and missing-binary fallback with exit codes
- module removal

The normal checks run with `-MemoryMiB 1024` (default) so debug builds do not recycle.

```powershell
pwsh -NoProfile -File experiments/daemon/smoke.ps1            # repository build in target/daemon
pwsh -NoProfile -File experiments/daemon/smoke.ps1 -Bin C:\path\bykit.exe -MemoryMiB 256
```

It exits 1 if a check fails.

## Benchmark

Run `python bench/daemon_ab.py --runs 20 --out temp/daemon-ab.json` for a direct
stdio comparison in an isolated Git fixture. It compares exit codes and both output
streams byte for byte, checks a same-size rewrite with the original timestamp,
and records worker memory. The PowerShell benchmark below includes the client overhead.

`benchmark.ps1` compares plain `bykit.exe` with `Invoke-BykitFast`. Both sides use the same
`target/daemon/release/bykit.exe`. Run it from the repository root:

```powershell
pwsh -NoProfile -File experiments/daemon/benchmark.ps1 -Rounds 24 -OutFile daemon-bench.json
```

- The script measures in a fresh `pwsh -NoProfile` child shell. It sets `BYKIT_STATS=off`,
  `BYKIT_DAEMON_BIN` and `BYKIT_DAEMON_MEMORY_MIB` (`-MemoryMiB`, default 32) there and
  restores them afterwards.
- A memory recycle at any point aborts the run, so a recycled worker never counts toward
  warm or cold numbers. If that happens, rerun with a higher `-MemoryMiB`.
- Six fixed workloads run in this order: `read` (line range), `read --symbol`, `json`,
  `find --count`, `symbol`, and `diff --name-only`. Every output is compared with the plain
  CLI output.
- **cli**: median time of one new `bykit.exe` process per request.
- **warm**: median time of repeated requests to one live worker. Each round alternates which
  side goes first, so `-Rounds` must be even (2 to 200). Two warm-up rounds are not counted.
- **cold**: median of 9 samples. Each sample is the first request to a new worker after
  `Stop-BykitDaemon`, so it includes the worker start. Module import is not included.
- The run fails instead of reporting numbers if a cold request did not start a new worker,
  if the worker PID changed during the warm rounds, or if the request count is wrong. Any of
  these means a CLI fallback happened.
- The console shows medians, worker private and working-set MB, and output hashes per
  workload, plus the exe SHA-256.
- `-OutFile` is optional. When given, the script writes a JSON report with the exe path,
  SHA-256 and size, the daemon command line, each workload's arguments and output SHA-256,
  and the raw samples in run order (cold samples, then warm/CLI pairs with which side went
  first). An existing file is never overwritten.

## Limitations

- Windows and PowerShell 7.2 or later only. No browser commands; use the CLI or MCP server for those.
- Global options before the command (for example `--json read ...`) are not accepted.
- Stdout is returned in full after the request finishes; nothing streams.
- No request timeout. Ctrl+C stops waiting and recycles the worker.
- The memory guard checks memory after a request, not during it. It is not a hard cap.
- Each environment or config check runs on every call (a hash plus a few file stats).
- The worker's own stderr is drained and discarded.
- Installed copies do not update themselves. Reinstall after each source build.
