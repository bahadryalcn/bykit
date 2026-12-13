#Requires -Version 7.2
# Lifecycle smoke test for BykitDaemon.psm1. Runs in a temporary folder and restores
# the location and environment variables it changes. Exit code 1 if any check fails.
param(
    # Daemon build to test; default target/daemon/release/bykit.exe in this repository.
    [string] $Bin,
    # Memory limit for the normal (non-recycling) checks. Debug builds need more than the
    # 32 MiB default; the forced-recycle checks always use 1.
    [ValidateRange(2, 65536)]
    [int] $MemoryMiB = 1024
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false  # nonzero CLI exits are checked, not thrown

if (-not $Bin) {
    $Bin = [System.IO.Path]::Combine($PSScriptRoot, '..', '..', 'target', 'daemon', 'release', 'bykit.exe')
}
$Bin = [System.IO.Path]::GetFullPath($Bin)
if (-not (Test-Path -LiteralPath $Bin -PathType Leaf)) {
    Write-Error "daemon build not found: $Bin (cargo build --release --target-dir target/daemon)"
    exit 1
}

$script:Failures = 0
function Check([bool] $Condition, [string] $Name) {
    if ($Condition) { Write-Host "ok   $Name" }
    else { Write-Host "FAIL $Name"; $script:Failures++ }
}

# Runs Invoke-BykitFast, capturing pipeline output, wrapper stderr and exit code.
function Fast {
    $sw = [System.IO.StringWriter]::new()
    $old = [Console]::Error
    [Console]::SetError($sw)
    try { $out = @(Invoke-BykitFast @args) } finally { [Console]::SetError($old) }
    [pscustomobject]@{ Out = ($out -join "`n"); Err = $sw.ToString(); Code = $global:LASTEXITCODE }
}

function Status { Get-BykitDaemonStatus }

function Wait-Gone([int] $Id) {
    for ($i = 0; $i -lt 50; $i++) {
        if (-not (Get-Process -Id $Id -ErrorAction Ignore)) { return $true }
        Start-Sleep -Milliseconds 100
    }
    $false
}

# Plain CLI output of the same binary, for exact comparisons.
function Invoke-BykitReference {
    $out = @(& $Bin @args)
    [pscustomobject]@{ Out = ($out -join "`n"); Code = $global:LASTEXITCODE }
}

# bykit.exe processes started by this shell that are still alive.
function Get-ChildWorkers {
    Get-CimInstance Win32_Process -Filter "ParentProcessId = $PID AND Name = 'bykit.exe'" -ErrorAction Stop
}

$saved = @{}
foreach ($name in 'BYKIT_DAEMON_BIN', 'BYKIT_NO_DAEMON', 'BYKIT_SMOKE_MARK', 'BYKIT_DAEMON_MEMORY_MIB', 'PATH') {
    $saved[$name] = [System.Environment]::GetEnvironmentVariable($name)
}
$tmp = [System.IO.Path]::Combine([System.IO.Path]::GetTempPath(), "bykit-daemon-smoke-$([guid]::NewGuid().ToString('N'))")
$modulePath = [System.IO.Path]::Combine($PSScriptRoot, 'BykitDaemon.psm1')
Push-Location

try {
    $work = [System.IO.Path]::Combine($tmp, 'work')
    $sub = [System.IO.Path]::Combine($work, 'sub')
    $pathBin = [System.IO.Path]::Combine($tmp, 'bin')
    $emptyBin = [System.IO.Path]::Combine($tmp, 'empty')
    foreach ($d in $sub, $pathBin, $emptyBin) { [void][System.IO.Directory]::CreateDirectory($d) }
    # Ordinary CLI fallback comes from this private PATH entry only.
    Copy-Item -LiteralPath $Bin -Destination ([System.IO.Path]::Combine($pathBin, 'bykit.exe'))
    $env:PATH = "$pathBin;$($saved['PATH'])"
    $env:BYKIT_DAEMON_BIN = $Bin
    Remove-Item Env:BYKIT_NO_DAEMON -ErrorAction Ignore
    Remove-Item Env:BYKIT_SMOKE_MARK -ErrorAction Ignore
    $normalLimit = [string]$MemoryMiB
    $env:BYKIT_DAEMON_MEMORY_MIB = $normalLimit

    # Larger output: many lines with non-ASCII text, well over the 1 MiB forced limit.
    $big = [System.IO.Path]::Combine($work, 'big.txt')
    $bigText = [System.Text.StringBuilder]::new()
    for ($i = 1; $i -le 30000; $i++) {
        [void]$bigText.Append("line $i grüße € needle ").Append('x' * ($i % 80)).Append("`n")
    }
    [System.IO.File]::WriteAllText($big, $bigText.ToString())

    $file = [System.IO.Path]::Combine($work, 'a.txt')
    $json = [System.IO.Path]::Combine($work, 'cfg.json')
    [System.IO.File]::WriteAllText($file, "alpha`n")
    [System.IO.File]::WriteAllText($json, '{"a": 1}')
    [System.IO.File]::WriteAllText([System.IO.Path]::Combine($sub, 'b.txt'), "sub-file`n")
    Set-Location -LiteralPath $work

    Remove-Module BykitDaemon -ErrorAction Ignore
    Import-Module $modulePath -Force

    # Status never starts a worker.
    $s = Status
    Check (-not $s.Running -and $null -eq $s.Pid) 'status before first call: not running'
    $s = Status
    Check (-not $s.Running) 'status does not auto-start'
    $env:BYKIT_DAEMON_MEMORY_MIB = '0'
    $invalid = Fast read a.txt
    $s = Status
    Check ($invalid.Code -eq 2 -and -not $s.Running -and $null -eq $s.MemoryLimitMiB) 'bad limit blocks initial start'
    $env:BYKIT_DAEMON_MEMORY_MIB = $normalLimit
    $s = Status
    Check ($s.MemoryLimitMiB -eq $MemoryMiB -and $s.RecycleCount -eq 0 -and $null -eq $s.LastRecycledPid) 'status shows configured limit and no recycles'

    # Lazy start and stable PID.
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and $r.Out -match 'alpha') 'first read through worker'
    $s = Status
    Check ($s.Running -and $s.Pid -gt 0 -and $null -ne $s.WorkingSetMB) 'worker running with PID and memory'
    $pilot = $s.Pid
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and (Status).Pid -eq $pilot) 'PID stable across requests'

    # Same-size rewrite keeping the modified time must still be seen.
    $stamp = [System.IO.File]::GetLastWriteTimeUtc($file)
    [System.IO.File]::WriteAllText($file, "bravo`n")
    [System.IO.File]::SetLastWriteTimeUtc($file, $stamp)
    $r = Fast read a.txt
    Check ($r.Out -match 'bravo' -and $r.Out -notmatch 'alpha') 'same-size rewrite with same mtime is read fresh'
    Check ((Status).Pid -eq $pilot) 'PID stable after rewrite'

    # Exit code from the worker for a failing read.
    $missingWorker = Fast read missing.txt
    Check ($missingWorker.Code -ne 0) 'worker reports nonzero exit for missing file'
    Check ((Status).Pid -eq $pilot) 'PID stable after failing request'

    # Larger outputs match the plain CLI exactly and keep the worker under a normal limit.
    $bigCases = @(
        @('read', 'big.txt', '--all'),
        @('read', 'big.txt', '--lines', '1000:25000'),
        @('find', 'needle', 'big.txt'),
        @('find', 'needle', '--count'))
    $bigRefs = @{}
    foreach ($case in $bigCases) {
        $ref = Invoke-BykitReference @case
        $bigRefs[$case -join ' '] = $ref
        $r = Fast @case
        Check ($r.Code -eq $ref.Code -and $r.Out -ceq $ref.Out -and $r.Out.Length -gt 0) "large output matches CLI: $($case -join ' ')"
    }
    $s = Status
    Check ($s.Pid -eq $pilot -and $s.RecycleCount -eq 0) 'large outputs: same worker, no recycle'

    # Refusals: nothing runs, worker untouched, file unchanged.
    foreach ($case in @(
            @('json', 'cfg.json', '--set', 'a=2'),
            @('json', 'cfg.json', '--set=a=2'),
            @('json', 'cfg.json', '--delete', 'a'),
            @('json', $work, '--set-each', '{}'),
            @('read', 'a.txt', '--changes'),
            @('read', 'a.txt', '--changes', '--changes-reset'))) {
        $r = Fast @case
        Check ($r.Code -eq 2 -and $r.Out -eq '' -and $r.Err.Length -gt 0) "refused: $($case -join ' ')"
    }
    Check ([System.IO.File]::ReadAllText($json) -eq '{"a": 1}') 'json file unchanged after refusals'
    $r = Fast replace alpha omega a.txt --apply
    Check ($r.Code -eq 2 -and $r.Err -notmatch 'replace') 'unsupported command refused without echoing it'
    Check ((Status).Pid -eq $pilot) 'refusals leave worker alone'

    # Invalid memory limits are refused before anything starts; the value is not echoed.
    foreach ($bad in '0', '65537', '99999', '100000', 'abc', ' 32', '32 ', '+32', '-1', '032', '1.5', '0x20', "32`n", '٣٢') {
        $env:BYKIT_DAEMON_MEMORY_MIB = $bad
        $s = Status
        $r = Fast read a.txt
        $shown = $bad.Trim()
        $echoed = $shown.Length -ge 2 -and $r.Err.Contains($shown)
        Check ($s.MemoryLimitMiB -eq $MemoryMiB -and $s.Pid -eq $pilot -and $r.Code -eq 2 -and $r.Out -eq '' -and $r.Err.Length -gt 0 -and -not $echoed) "invalid limit refused: '$($bad -replace "`n", '\n')'"
    }
    $env:BYKIT_DAEMON_MEMORY_MIB = $normalLimit
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and (Status).Pid -eq $pilot) 'invalid limits leave worker alone'
    $env:BYKIT_DAEMON_MEMORY_MIB = '65536'
    $r = Fast read a.txt
    $s = Status
    Check ($r.Code -eq 0 -and $s.MemoryLimitMiB -eq 65536 -and $s.Pid -ne $pilot) 'upper bound 65536 accepted (new worker)'
    Check (Wait-Gone $pilot) 'old worker exits after limit change'
    $env:BYKIT_DAEMON_MEMORY_MIB = $normalLimit
    [void](Fast read a.txt)
    $pilot = (Status).Pid

    # Folder change recycles.
    Set-Location -LiteralPath $sub
    $r = Fast read b.txt
    $s = Status
    Check ($r.Out -match 'sub-file' -and $s.Pid -ne $pilot) 'cwd change starts new worker'
    Check (Wait-Gone $pilot) 'old worker exits after cwd change'
    $pilot = $s.Pid
    Set-Location -LiteralPath $work

    # Environment change recycles.
    [void](Fast read a.txt)
    $before = (Status).Pid
    $env:BYKIT_SMOKE_MARK = '1'
    [void](Fast read a.txt)
    $after = (Status).Pid
    Check ($after -ne $before) 'environment change starts new worker'
    Check (Wait-Gone $before) 'old worker exits after environment change'
    Remove-Item Env:BYKIT_SMOKE_MARK

    # Stop and restart.
    $before = (Status).Pid
    Stop-BykitDaemon
    Check (-not (Status).Running) 'Stop-BykitDaemon stops worker'
    Check (Wait-Gone $before) 'stopped worker process is gone'
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and (Status).Running -and (Status).Pid -ne $before) 'next call restarts worker'

    # Opt-out stops the worker and uses the CLI.
    $before = (Status).Pid
    $env:BYKIT_NO_DAEMON = '1'
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and $r.Out -match 'bravo') 'opt-out read via CLI'
    Check (-not (Status).Running -and (Status).Disabled) 'opt-out stops worker'
    Check (Wait-Gone $before) 'opt-out worker process is gone'
    $r = Fast read missing.txt
    Check ($r.Code -eq $missingWorker.Code) 'opt-out exit code matches worker'
    Check (-not (Status).Running) 'opt-out never starts worker'
    Remove-Item Env:BYKIT_NO_DAEMON

    # Missing daemon binary: fall back to bykit on PATH, same output and exit codes.
    $env:BYKIT_DAEMON_BIN = [System.IO.Path]::Combine($tmp, 'nope', 'bykit.exe')
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and $r.Out -match 'bravo' -and -not (Status).Running) 'missing bin falls back to PATH CLI'
    $r = Fast read missing.txt
    Check ($r.Code -eq $missingWorker.Code) 'missing bin fallback keeps exit code'
    $env:BYKIT_DAEMON_BIN = 'relative\bykit.exe'
    $r = Fast read a.txt
    Check ($r.Code -eq 0 -and -not (Status).Running) 'relative BYKIT_DAEMON_BIN is ignored'

    # No binary anywhere: exit 127.
    $env:BYKIT_DAEMON_BIN = [System.IO.Path]::Combine($tmp, 'nope', 'bykit.exe')
    $env:PATH = $emptyBin
    $r = Fast read a.txt
    Check ($r.Code -eq 127 -and $r.Err.Length -gt 0) 'no binary at all: exit 127'
    $env:PATH = "$pathBin;$($saved['PATH'])"
    $env:BYKIT_DAEMON_BIN = $Bin

    # Forced recycle: a 1 MiB limit makes every worker exit after its reply.
    [void](Fast read a.txt)
    $before = (Status).Pid
    $env:BYKIT_DAEMON_MEMORY_MIB = '1'
    $count0 = (Status).RecycleCount
    $r1 = Fast read a.txt
    $s1 = Status
    $p1 = $s1.LastRecycledPid
    Check ($r1.Code -eq 0 -and $r1.Out -match 'bravo') 'forced recycle: first reply valid'
    Check (-not $s1.Running -and $s1.RecycleCount -eq $count0 + 1 -and $p1 -gt 0 -and $p1 -ne $before) 'forced recycle: first worker recycled'
    Check ((Wait-Gone $before) -and (Wait-Gone $p1)) 'forced recycle: earlier workers gone'
    $bigRef = $bigRefs['read big.txt --all']
    Check ($bigRef.Out.Length -gt 1MB) 'forced recycle fixture exceeds 1 MiB'
    $r2 = Fast read big.txt --all
    $s2 = Status
    $p2 = $s2.LastRecycledPid
    Check ($r2.Code -eq $bigRef.Code -and $r2.Out -ceq $bigRef.Out) 'forced recycle: second (large) reply valid, not replayed'
    Check (-not $s2.Running -and $s2.RecycleCount -eq $count0 + 2 -and $p2 -gt 0 -and $p2 -ne $p1) 'forced recycle: second request used a different PID'
    Check (Wait-Gone $p2) 'forced recycle: second worker gone'
    $r3 = Fast read missing.txt
    Check ($r3.Code -eq $missingWorker.Code -and (Status).RecycleCount -eq $count0 + 3) 'forced recycle keeps failing exit code'
    $r = Fast json cfg.json --set a=3
    Check ($r.Code -eq 2 -and (Status).RecycleCount -eq $count0 + 3) 'forced recycle: refusal starts nothing'
    Check ([System.IO.File]::ReadAllText($json) -eq '{"a": 1}') 'forced recycle: json file unchanged'
    Start-Sleep -Milliseconds 200
    Check (@(Get-ChildWorkers).Count -eq 0) 'forced recycle: no leaked worker processes'
    $env:BYKIT_DAEMON_MEMORY_MIB = $normalLimit

    # Normal limit again: PID stable, no further recycles.
    $countN = (Status).RecycleCount
    [void](Fast read a.txt)
    $pilot = (Status).Pid
    $r = Fast read big.txt --all
    $s = Status
    Check ($r.Out -ceq $bigRef.Out -and $s.Pid -eq $pilot -and $s.RecycleCount -eq $countN) 'normal limit after forced: stable PID'

    # Module removal stops the worker.
    $r = Fast read a.txt
    $last = (Status).Pid
    Check ($r.Code -eq 0 -and $last -gt 0) 'worker running before module removal'
    Remove-Module BykitDaemon
    Check (Wait-Gone $last) 'module removal stops worker'
    Check (@(Get-ChildWorkers).Count -eq 0) 'no worker processes left after module removal'
} catch {
    Write-Host "FAIL line $($_.InvocationInfo.ScriptLineNumber): $_"
    $script:Failures++
} finally {
    if (Get-Module BykitDaemon) {
        try { Stop-BykitDaemon } catch { }
        Remove-Module BykitDaemon -ErrorAction Ignore
    }
    Pop-Location
    foreach ($name in $saved.Keys) {
        [System.Environment]::SetEnvironmentVariable($name, $saved[$name])
    }
    if (Test-Path -LiteralPath $tmp) {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction Ignore
    }
}

if ($script:Failures -gt 0) {
    Write-Host "$($script:Failures) check(s) failed"
    exit 1
}
Write-Host 'all checks passed'
