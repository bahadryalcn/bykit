#Requires -Version 7.2
# A/B timing: plain bykit.exe versus Invoke-BykitFast, same target/daemon/release/bykit.exe on
# both sides. Run from the repository root:
#   pwsh -NoProfile -File experiments/daemon/benchmark.ps1 [-Rounds 24] [-MemoryMiB 32] [-OutFile report.json]
# The measurement runs in a fresh `pwsh -NoProfile` child; this shell's environment is untouched.
# A memory recycle during the run aborts it: recycled workers are never mixed into warm numbers.
param(
    # Measured rounds per workload; even so each side goes first equally often.
    [ValidateRange(2, 200)]
    [int] $Rounds = 24,
    # Worker memory limit (BYKIT_DAEMON_MEMORY_MIB); 32 is the daemon default.
    [ValidateRange(1, 65536)]
    [int] $MemoryMiB = 32,
    # Optional JSON report with raw samples. Never overwrites an existing file.
    [string] $OutFile,
    # Internal: set when running inside the fresh child shell.
    [switch] $Inner
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

if ($Rounds % 2 -ne 0) { throw "-Rounds must be even (got $Rounds)" }

$repo = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($PSScriptRoot, '..', '..'))
if ([System.IO.Path]::GetFullPath((Get-Location).ProviderPath).TrimEnd('\') -ne $repo.TrimEnd('\')) {
    throw "run from the repository root: $repo"
}
$exe = [System.IO.Path]::Combine($repo, 'target', 'daemon', 'release', 'bykit.exe')
$module = [System.IO.Path]::Combine($repo, 'experiments', 'daemon', 'BykitDaemon.psm1')
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "missing $exe (cargo build --release --target-dir target/daemon)"
}

if (-not $Inner) {
    $childArgs = @('-NoProfile', '-NonInteractive', '-File', $PSCommandPath, '-Inner',
        '-Rounds', [string]$Rounds, '-MemoryMiB', [string]$MemoryMiB)
    if ($OutFile) {
        $OutFile = [System.IO.Path]::GetFullPath($OutFile, (Get-Location).ProviderPath)
        if (Test-Path -LiteralPath $OutFile) { throw "refusing to overwrite existing $OutFile" }
        $childArgs += @('-OutFile', $OutFile)
    }
    & ([System.Environment]::ProcessPath) @childArgs
    exit $LASTEXITCODE
}

# ---- inner: fresh pwsh -NoProfile shell ----

$ColdTrials = 9
$Warmup = 2
$DaemonArgs = @('daemon', '--stdio', '--idle-seconds', '600', '--memory-mib', [string]$MemoryMiB)
# Six fixed workloads, in this order.
$cases = [ordered]@{
    read        = @('read', 'src/main.rs', '--lines', '90:106')
    declaration = @('read', 'src/main.rs', '--symbol', 'chosen_view')
    json        = @('json', 'Cargo.toml', 'package.version')
    find        = @('find', 'pub', 'src/page', '--count', '--all')
    symbol      = @('symbol', 'Navigation', 'src/page', '--all')
    diff        = @('diff', '--name-only', '--all')
}

function Get-Median($Series) {
    $s = @($Series | Sort-Object)
    [math]::Round(($s[[int][math]::Floor(($s.Length - 1) / 2)] + $s[[int][math]::Floor($s.Length / 2)]) / 2, 3)
}

function Get-TextSha256([string] $Text) {
    [System.Convert]::ToHexString(
        [System.Security.Cryptography.SHA256]::HashData([System.Text.UTF8Encoding]::new($false).GetBytes($Text)))
}

function Assert-NoRecycle([string] $Where) {
    # Read the module's counter directly: no process query between timed samples.
    $count = & (Get-Module BykitDaemon) { $script:RecycleCount }
    if ($count -ne 0) {
        throw "worker recycled at -MemoryMiB $MemoryMiB ($Where); no numbers reported. Rerun with a higher -MemoryMiB."
    }
}

$envNames = 'BYKIT_STATS', 'BYKIT_DAEMON_BIN', 'BYKIT_NO_DAEMON', 'BYKIT_DAEMON_MEMORY_MIB'
$savedEnv = @{}
foreach ($n in $envNames) { $savedEnv[$n] = [System.Environment]::GetEnvironmentVariable($n) }

$report = [ordered]@{
    generatedUtc = (Get-Date).ToUniversalTime().ToString('o')
    pwsh         = [ordered]@{ path = [System.Environment]::ProcessPath; version = $PSVersionTable.PSVersion.ToString() }
    os           = [System.Runtime.InteropServices.RuntimeInformation]::OSDescription
    exe          = [ordered]@{
        path   = $exe
        sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
        bytes  = (Get-Item -LiteralPath $exe).Length
    }
    daemonCommand = @($exe) + $DaemonArgs
    memoryLimitMiB = $MemoryMiB
    rounds       = $Rounds
    warmupRounds = $Warmup
    coldTrials   = $ColdTrials
    metrics      = [ordered]@{
        cli  = 'median ms of `& bykit.exe args` (new process per request)'
        warm = 'median ms of Invoke-BykitFast reusing one live worker'
        cold = 'median ms of the first Invoke-BykitFast after Stop-BykitDaemon (worker start + request); module import excluded'
    }
    workloads    = [ordered]@{}
}

try {
    $env:BYKIT_STATS = 'off'
    $env:BYKIT_DAEMON_BIN = $exe
    Remove-Item Env:BYKIT_NO_DAEMON -ErrorAction Ignore
    $env:BYKIT_DAEMON_MEMORY_MIB = [string]$MemoryMiB
    Import-Module $module -Force

    $timer = [System.Diagnostics.Stopwatch]::new()
    foreach ($k in $cases.Keys) {
        $words = $cases[$k]
        $refLines = & $exe @words
        if ($LASTEXITCODE -ne 0) { throw "workload $k failed with plain CLI (exit $LASTEXITCODE)" }
        $ref = $refLines -join "`n"

        # Cold: each sample is the first request to a new worker process.
        $coldSamples = [System.Collections.Generic.List[double]]::new()
        $startStatus = $null
        for ($trial = 0; $trial -lt $ColdTrials; $trial++) {
            Stop-BykitDaemon
            $timer.Restart()
            $actual = Invoke-BykitFast @words
            $coldSamples.Add($timer.Elapsed.TotalMilliseconds)
            if (($actual -join "`n") -cne $ref -or $LASTEXITCODE -ne 0) { throw "cold output mismatch: $k" }
            Assert-NoRecycle "cold $k"
            $startStatus = Get-BykitDaemonStatus
            if (-not $startStatus.Running -or $startStatus.Requests -ne 1 -or $startStatus.Bin -ne $exe) {
                throw "cold request did not use a new worker (fallback?): $k"
            }
        }

        # Warm vs CLI, alternating which side goes first each round.
        $pairs = [System.Collections.Generic.List[object]]::new()
        $cliSamples = [System.Collections.Generic.List[double]]::new()
        $warmSamples = [System.Collections.Generic.List[double]]::new()
        for ($i = -$Warmup; $i -lt $Rounds; $i++) {
            $fastFirst = $i % 2 -eq 0
            $pair = [ordered]@{ round = $i; first = if ($fastFirst) { 'warm' } else { 'cli' }; warm = $null; cli = $null }
            foreach ($fast in @($fastFirst, (-not $fastFirst))) {
                $timer.Restart()
                if ($fast) { $val = Invoke-BykitFast @words } else { $val = & $exe @words }
                $t = $timer.Elapsed.TotalMilliseconds
                if (($val -join "`n") -cne $ref -or $LASTEXITCODE -ne 0) { throw "output mismatch: $k round $i fast=$fast" }
                if ($fast) { Assert-NoRecycle "warm $k round $i"; $pair.warm = $t } else { $pair.cli = $t }
            }
            if ($i -ge 0) {
                $pairs.Add([pscustomobject]$pair)
                $warmSamples.Add($pair.warm)
                $cliSamples.Add($pair.cli)
            }
        }

        $status = Get-BykitDaemonStatus
        $expected = $Rounds + $Warmup + 1
        if (-not $status.Running -or $status.Pid -ne $startStatus.Pid -or $status.Requests -ne $expected) {
            throw "worker was not reused for $k (requests $($status.Requests), expected $expected)"
        }

        $row = [ordered]@{
            args         = $words
            outputSha256 = Get-TextSha256 $ref
            outputLines  = @($refLines).Count
            cliMs        = Get-Median $cliSamples
            warmMs       = Get-Median $warmSamples
            coldMs       = Get-Median $coldSamples
            privateMB    = $status.PrivateMB
            workingSetMB = $status.WorkingSetMB
            workerPid    = $status.Pid
            requests     = $status.Requests
            coldSamples  = @($coldSamples)
            pairs        = @($pairs)
        }
        $report.workloads[$k] = $row
        '{0,-12} cli {1,8:N3}  warm {2,8:N3}  cold {3,8:N3} ms  private {4,6} MB  working {5,6} MB  sha256 {6}' -f `
            $k, $row.cliMs, $row.warmMs, $row.coldMs, $row.privateMB, $row.workingSetMB, $row.outputSha256.Substring(0, 16)
    }

    "exe sha256 $($report.exe.sha256)"
    if ($OutFile) {
        $json = $report | ConvertTo-Json -Depth 8
        # CreateNew: fails instead of overwriting a file that appeared meanwhile.
        $stream = [System.IO.FileStream]::new($OutFile, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write)
        try {
            $writer = [System.IO.StreamWriter]::new($stream, [System.Text.UTF8Encoding]::new($false))
            $writer.Write($json)
            $writer.Flush()
        } finally { $stream.Dispose() }
        "report $OutFile"
    }
} finally {
    if (Get-Module BykitDaemon) {
        Stop-BykitDaemon
        Remove-Module BykitDaemon
    }
    foreach ($n in $envNames) { [System.Environment]::SetEnvironmentVariable($n, $savedEnv[$n]) }
}
