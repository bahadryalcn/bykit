# BykitDaemon PowerShell module (PowerShell 7.2+, Windows)

The Windows release ZIP includes this optional module. `BykitDaemon.psm1` keeps one hidden
`bykit daemon --stdio` worker per PowerShell session, so repeated read-only lookups skip
process start-up. It changes no profile, alias or global setting. Import it only where
you want it.

## Use the Windows ZIP

Extract the verified archive and run these commands from the folder containing
`bykit.exe`. The module and binary stay together in the extracted folder.

```powershell
$env:BYKIT_DAEMON_BIN = (Resolve-Path ./bykit.exe).Path
Import-Module ./BykitDaemon/BykitDaemon.psm1
Invoke-BykitFast read README.md --lines 1:5
Get-BykitDaemonStatus
```

For automatic routing, use the alias in the section below with the extracted
`BykitDaemon/bykit.ps1` path. Use the same release on PATH for commands that
require the regular CLI. For a permanent install, open a fresh shell and run
`& .\BykitDaemon\install.ps1 -Binary 'C:\path\to\bykit.exe'` with the absolute
path to the installed CLI.

## Build from source

```powershell
cargo build --release --target-dir target/daemon
```

The `daemon` Cargo feature is on by default, so every build contains the `bykit daemon`
command. To leave it out, build with `--no-default-features`; this module then cannot
start a worker. The first eligible call to `Invoke-BykitFast` or the optional alias
starts the worker.

## Install for your user

Run this from a trusted checkout. Check that `$cli` points to the installation you
update regularly. The helper installs or replaces the two scripts and writes the
absolute CLI path to `worker.json` under Documents\PowerShell\Modules\BykitDaemon.
It leaves your profile, aliases and PATH alone.

```powershell
$cli = (Get-Command bykit.exe -CommandType Application | Select-Object -First 1).Source
$cli
& ./experiments/daemon/install.ps1 -Binary $cli
```

Then load it in any session where you want it:

```powershell
Import-Module BykitDaemon
```

Reopen shells that loaded an older module once after migration. Later CLI upgrades
at the same path take effect on the next eligible request. The client checks file
size, creation time and last write time between requests. It downloads nothing.
The Windows web installer also updates existing standard modules when the verified
ZIP includes the helper. It skips this step with `BYKIT_NO_SETUP=1`, a custom
`BYKIT_INSTALL_DIR`, or a module already bound to a different CLI. To uninstall,
remove the optional profile alias below before removing the module directory.

To use it from the repository without installing:

```powershell
Import-Module ./experiments/daemon/BykitDaemon.psm1
```

## Which binary the worker uses

The worker binary is chosen in this order:

1. `BYKIT_DAEMON_BIN`, which must be an absolute path. A relative or missing path means no
   worker, and requests fall back to the CLI. Later candidates are never tried. Example:
   `$env:BYKIT_DAEMON_BIN = "$PWD\target\release\bykit.exe"` to use your ordinary build.
2. The absolute CLI path in the module's `worker.json`. An invalid binding falls
   back to the regular CLI without trying a stale private copy.
3. `bin\bykit.exe` next to the module (legacy installs without a binding).
4. `target/daemon/release/bykit.exe` in the repository, when loaded from
   `experiments/daemon`. That separate target folder keeps this build away from your
   normal `target/release`.

PATH is never searched for the worker. It is only used to find plain `bykit` for the CLI
fallback.

## Optional Git launcher shortcut

Each `diff` still starts Git. On Windows you can skip the extra launcher process
by selecting the trusted native executable from the same Git installation.
Check its version, configuration and any required filters or helpers first.
The path varies by installation. For example, with the `$cli` above on UCRT64:

```powershell
& ./experiments/daemon/install.ps1 -Binary $cli -DirectGit 'C:\Program Files\Git\ucrt64\bin\git.exe'
```

The module records the current Git launcher path and uses the shortcut only while
that launcher is selected and the direct file exists. It sets `BYKIT_GIT` only in
the worker. An explicit environment override takes precedence. Inspect `Git` in
`Get-BykitDaemonStatus` while running. Rerun the helper with `-DirectGit ''` to
restore normal Git resolution.

## Usage

```powershell
Invoke-BykitFast read src/main.rs --lines 1:40
Invoke-BykitFast find "fn main" src
Invoke-BykitFast symbol Config src
Invoke-BykitFast json Cargo.toml package.version
Invoke-BykitFast sql sales.csv 'SELECT count(*) FROM data'
Invoke-BykitFast sql sales.db --schema orders
Invoke-BykitFast sql sales.db --inspect orders
Invoke-BykitFast sql sales.db --profile orders
Invoke-BykitFast diff --name-only
$LASTEXITCODE                 # exit code of the last request

Get-BykitDaemonStatus         # Running, Pid, memory, MemoryLimitMiB, RecycleCount,
                              # LastRecycledPid; never starts a worker
Stop-BykitDaemon              # stop the worker now
Remove-Module BykitDaemon     # also stops it
```

## Automatic routing (opt-in)

`Import-Module` never shadows `bykit`. To send plain `bykit` calls through the module,
point an alias at the absolute path of the installed `bykit.ps1` in your own profile. The
module does not need to be imported first; the script loads its sibling `BykitDaemon.psm1`
by absolute path on first use (and keeps it loaded, so the worker lives on).

```powershell
Set-Alias -Name bykit -Value "$([Environment]::GetFolderPath('MyDocuments'))\PowerShell\Modules\BykitDaemon\bykit.ps1"
```

The script propagates the native exit code to `$?` and `$LASTEXITCODE`. This keeps
`bykit run -- cmd && next` from running `next` after a failure.
`bykit.ps1` passes its raw `$args`, its `$MyInvocation` and any piped input to the module's
`Invoke-BykitAuto` as explicit parameters, then ends with `exit $LASTEXITCODE`.

Safe reads (the requests `Invoke-BykitFast` accepts) go to the worker, with the same status,
recycling and fallback. Other requests go once to the real `bykit.exe`
found with `Get-Command bykit.exe -CommandType Application`. That covers `read --changes`,
`json` edits, piped input, options before the command (such as `--json read ...`), `run`,
writes, and anything else. Output, errors and `$LASTEXITCODE` come straight from the exe,
and nothing is retried. `BYKIT_NO_DAEMON=1` sends everything to the exe. To bypass the
alias for one call, write `bykit.exe`.

When a worker request fails (nonzero exit), its stderr lines are written as error records
shaped like native stderr, so `2>&1` and `2>` capture them. Stderr from a request that
succeeds goes straight to the console instead, because any error record would turn `$?`
false.

PowerShell removes a bare `--` before a script sees its arguments. The module finds where
it stood by parsing the invocation text, without running anything, and puts it back. So
`bykit run -- cargo test`, `bykit run --timeout $seconds -- pwsh -c x` and
`bykit diff -- path` keep it. A quoted `'--'` is passed as is. Every argument counts as one
position, except splatting (`@args`) and `-name:value`. If one side of the `--` is free of
those, the position is still known (`bykit run -- @rest` works). If both sides have them,
the call stops with exit 2 and asks you to quote it as `'--'`, which always works.

PowerShell passes pipeline input to the script as objects and the script forwards
it as text. Use `bykit.exe` directly for binary pipelines or native-only quoting.
Each PowerShell session has its own worker. Starting a new shell for every command
does not reuse the worker.

## Behaviour

- Starts the worker on the first eligible `bykit` or `Invoke-BykitFast` call, in the current folder, as
  `bykit daemon --stdio --ready --idle-seconds 600 --memory-mib N`.
  The module waits up to five seconds for `{"ready":1}` before sending any request.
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
- Allowed commands include `read`, `find`, `symbol`, `json`, `diff` and database-first `sql`.
  SQL covers table lists, `--schema`, `--profile`, `--inspect` and queries starting with `SELECT`, `WITH` or `VALUES`.
  Each request opens a fresh connection. The automatic alias leaves other SQL forms
  (including `PRAGMA`) and `batch` on the CLI.
- `Invoke-BykitFast` refuses before anything runs, with no
  fallback: other commands, `read --changes*`, `json --set/--set-each/--delete/--expect-each`,
  and a `-` (stdin) argument. Use plain `bykit` for those.
- Falls back to ordinary `bykit` (on PATH, else the worker binary) when the worker is
  missing, incompatible or fails to start. A failed start is retried after 30 seconds.
  A lost or invalid reply after sending a request returns exit 1 without replaying it.
  Replies with `rejected: true` are printed and never retried.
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

`pwsh -NoProfile -File experiments/daemon/update.ps1` uses a temporary module
and a debug build to test legacy migration, live CLI replacement and overrides.

Use `pwsh -NoProfile -File experiments/daemon/automatic.ps1` to verify the
repository's automatic routing against a debug build. After enabling the profile
alias, `pwsh -File experiments/daemon/automatic.ps1 -Installed` exercises the
installed commands in a temporary folder, including stdin, writes, error streams,
conditional execution, opt-out and memory recycling.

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

- Windows and PowerShell 7.2 or later only.
- The `bykit` alias sends browser commands and calls with global options before the command
  (for example `--json read ...`) to `bykit.exe`. The worker-only `Invoke-BykitFast` rejects them.
- Stdout is returned in full after the request finishes; nothing streams.
- No request timeout. Ctrl+C stops waiting and recycles the worker.
- The memory guard checks memory after a request, not during it. It is not a hard cap.
- Each environment or config check runs on every call (a hash plus a few file stats).
- The worker's own stderr is drained and discarded.
- Installed copies do not update themselves. Reinstall after each source build.
- With the `bykit` alias, PowerShell still binds the arguments first, as it does for any
  script. On PowerShell older than 7.4, a bare `--` is only restored when the call is on a
  single line. Arrays become separate arguments and `$null` is dropped, as for native
  commands. Piped input is collected first and reaches the exe as PowerShell text lines,
  not raw bytes. The stop-parsing token `--%` is not supported. With
  `$PSNativeCommandUseErrorActionPreference = $true`, a failing exe call can throw inside the
  module. Use `bykit.exe` when exact native behaviour matters.
