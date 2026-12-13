#Requires -Version 7.2
# Opt-in source-build module: one hidden `bykit daemon --stdio` worker per PowerShell session.
# Import-Module BykitDaemon (installed) or ./experiments/daemon/BykitDaemon.psm1 (repository),
# then: Invoke-BykitFast read src/main.rs --lines 1:40
# Nothing here touches profiles, aliases or global settings.

Set-StrictMode -Version Latest

$script:Worker = $null          # live worker state, or $null
$script:LastStartFailure = $null # [datetime] of the last failed start, to avoid restart storms
$script:RecycleCount = 0         # workers that exited after a recycle:true reply
$script:LastRecycledPid = $null
$script:DefaultMemoryMiB = 32
$script:Utf8 = [System.Text.UTF8Encoding]::new($false)
$script:Supported = @('read', 'find', 'symbol', 'json', 'diff')
# Worker binary candidates after BYKIT_DAEMON_BIN, in order: a private copy next to the
# module (installed layout), then the repository's isolated build. PATH is never searched
# for the worker; it is used only for the ordinary CLI fallback.
$script:BundledBin = [System.IO.Path]::Combine($PSScriptRoot, 'bin', 'bykit.exe')
$script:RepoBin = [System.IO.Path]::GetFullPath(
    [System.IO.Path]::Combine($PSScriptRoot, '..', '..', 'target', 'daemon', 'release', 'bykit.exe'))

function Resolve-BykitDaemonBin {
    $custom = $env:BYKIT_DAEMON_BIN
    if ($custom) {
        # Explicit choice wins and is never replaced by another candidate.
        if (-not [System.IO.Path]::IsPathFullyQualified($custom)) { return $null }
        if (Test-Path -LiteralPath $custom -PathType Leaf) { return $custom }
        return $null
    }
    foreach ($path in $script:BundledBin, $script:RepoBin) {
        if (Test-Path -LiteralPath $path -PathType Leaf) { return $path }
    }
    $null
}

# Memory limit in MiB from BYKIT_DAEMON_MEMORY_MIB (plain decimal 1..65536), the default
# when unset, or $null when the value is invalid.
function Get-BykitMemoryLimit {
    $raw = $env:BYKIT_DAEMON_MEMORY_MIB
    if ($null -eq $raw -or $raw -eq '') { return $script:DefaultMemoryMiB }
    # \A..\z, not ^..$: '$' would accept a trailing newline.
    if ($raw -cnotmatch '\A[1-9][0-9]{0,4}\z') { return $null }
    $value = [int]::Parse($raw, [System.Globalization.NumberStyles]::None, [System.Globalization.CultureInfo]::InvariantCulture)
    if ($value -gt 65536) { return $null }
    $value
}

function Resolve-BykitCliBin {
    $cmd = Get-Command bykit -CommandType Application -ErrorAction Ignore | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    Resolve-BykitDaemonBin
}

# Returns a refusal message for requests this wrapper must not run, else $null.
# Refused requests never reach the worker or the CLI fallback.
function Test-BykitFastArgs([string[]] $Tokens) {
    if ($Tokens.Count -eq 0) { return 'usage: Invoke-BykitFast <read|find|symbol|json|diff> ...' }
    $first = $Tokens[0]
    if ($script:Supported -notcontains $first) {
        return "Invoke-BykitFast supports only: $($script:Supported -join ', '). Use plain bykit for other commands."
    }
    $rest = @($Tokens | Select-Object -Skip 1)
    foreach ($t in $rest) {
        if ($t -eq '-') { return "Invoke-BykitFast does not read stdin ('-'). Use plain bykit." }
    }
    switch ($first) {
        'read' {
            foreach ($t in $rest) {
                if ($t -match '^--changes') { return 'read --changes keeps state; use plain bykit.' }
            }
        }
        'json' {
            foreach ($t in $rest) {
                if ($t -match '^--(set|set-each|delete|expect-each)(=|$)') {
                    return "json $($t -replace '=.*$', '') writes files; use plain bykit."
                }
            }
        }
    }
    $null
}

# SHA-256 of the environment plus config file stamps. Only the hash is kept.
function Get-BykitFingerprint([string] $Cwd) {
    $sb = [System.Text.StringBuilder]::new()
    $vars = [System.Environment]::GetEnvironmentVariables()
    $names = [string[]]::new($vars.Count)
    $vars.Keys.CopyTo($names, 0)
    [System.Array]::Sort($names, [System.StringComparer]::Ordinal)
    foreach ($name in $names) {
        [void]$sb.Append($name).Append('=').Append($vars[$name]).Append("`0")
    }
    $configs = [System.Collections.Generic.List[string]]::new()
    if ($env:APPDATA) { $configs.Add([System.IO.Path]::Combine($env:APPDATA, 'bykit', 'bykit.json')) }
    $dir = $Cwd
    while ($dir) {
        $configs.Add([System.IO.Path]::Combine($dir, '.bykit.toml'))
        $configs.Add([System.IO.Path]::Combine($dir, 'bykit.json'))
        $dir = [System.IO.Path]::GetDirectoryName($dir)
    }
    foreach ($c in $configs) {
        $info = [System.IO.FileInfo]::new($c)
        if ($info.Exists) {
            [void]$sb.Append($c).Append('|').Append($info.Length).Append('|').Append($info.LastWriteTimeUtc.Ticks).Append("`0")
        }
    }
    $bytes = $script:Utf8.GetBytes($sb.ToString())
    [void]$sb.Clear()
    [System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes))
}

function Start-BykitWorker([string] $Bin, [string] $Cwd, [string] $Fingerprint, [int] $MemoryMiB) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($Bin)
    foreach ($a in 'daemon', '--stdio', '--idle-seconds', '600', '--memory-mib', [string]$MemoryMiB) {
        $psi.ArgumentList.Add($a)
    }
    $psi.WorkingDirectory = $Cwd
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardInputEncoding = $script:Utf8
    $psi.StandardOutputEncoding = $script:Utf8
    $psi.StandardErrorEncoding = $script:Utf8
    $proc = [System.Diagnostics.Process]::Start($psi)
    $proc.StandardInput.AutoFlush = $true
    # Drain the worker's own stderr so it can never block; never shown or logged.
    $drain = $proc.StandardError.ReadToEndAsync()
    $script:Worker = [pscustomobject]@{
        Process     = $proc
        Pid         = $proc.Id
        Drain       = $drain
        Bin         = $Bin
        Cwd         = $Cwd
        Fingerprint = $Fingerprint
        MemoryMiB   = $MemoryMiB
        Started     = Get-Date
        Requests    = 0
    }
    $script:Worker
}

function Stop-BykitDaemon {
    [CmdletBinding()]
    param()
    $w = $script:Worker
    $script:Worker = $null
    if (-not $w) { return }
    $proc = $w.Process
    try { $proc.StandardInput.Close() } catch { }
    try {
        if (-not $proc.WaitForExit(2000)) { $proc.Kill($true) }
    } catch { }
    try { $proc.Dispose() } catch { }
}

function Get-BykitDaemonStatus {
    [CmdletBinding()]
    param()
    $w = $script:Worker
    $alive = $false
    if ($w) { try { $alive = -not $w.Process.HasExited } catch { } }
    $status = [ordered]@{
        Running         = $alive
        Pid             = $null
        WorkingSetMB    = $null
        PrivateMB       = $null
        Started         = $null
        Requests        = $null
        Cwd             = $null
        Bin             = if ($w) { $w.Bin } else { Resolve-BykitDaemonBin }
        Disabled        = $env:BYKIT_NO_DAEMON -eq '1'
        # Live worker's limit, else the configured one ($null: BYKIT_DAEMON_MEMORY_MIB is invalid).
        MemoryLimitMiB  = if ($alive) { $w.MemoryMiB } else { Get-BykitMemoryLimit }
        RecycleCount    = $script:RecycleCount
        LastRecycledPid = $script:LastRecycledPid
    }
    if ($alive) {
        try {
            $w.Process.Refresh()
            $status.Pid = $w.Process.Id
            $status.WorkingSetMB = [math]::Round($w.Process.WorkingSet64 / 1MB, 1)
            $status.PrivateMB = [math]::Round($w.Process.PrivateMemorySize64 / 1MB, 1)
        } catch { }
        $status.Started = $w.Started
        $status.Requests = $w.Requests
        $status.Cwd = $w.Cwd
    }
    [pscustomobject]$status
}

function Get-ReplyField($Reply, [string] $Name) {
    $prop = $Reply.PSObject.Properties[$Name]
    if ($prop) { $prop.Value } else { $null }
}

function Write-BykitReply($Reply) {
    $out = [string](Get-ReplyField $Reply 'stdout')
    if ($out.Length -gt 0) {
        $lines = $out -split "`n"
        if ($lines[-1] -eq '') { $lines = $lines[0..($lines.Count - 2)] }
        foreach ($line in $lines) { $line.TrimEnd("`r") }
    }
    $err = [string](Get-ReplyField $Reply 'stderr')
    if ($err.Length -gt 0) { [Console]::Error.Write($err) }
    $code = Get-ReplyField $Reply 'code'
    $global:LASTEXITCODE = if ($null -eq $code) { 1 } else { [int]$code }
}

function Invoke-BykitCli([string[]] $Tokens) {
    $bin = Resolve-BykitCliBin
    if (-not $bin) {
        [Console]::Error.WriteLine('Invoke-BykitFast: no bykit binary found (PATH or BYKIT_DAEMON_BIN).')
        $global:LASTEXITCODE = 127
        return
    }
    & $bin @Tokens
}

# Sends one request; returns the parsed reply, or $null if the worker died.
function Send-BykitRequest($Worker, [string[]] $Tokens) {
    $proc = $Worker.Process
    $line = ConvertTo-Json -Compress -InputObject @{ args = [string[]]$Tokens }
    $done = $false
    try {
        try { $proc.StandardInput.WriteLine($line) } catch { return $null }
        $task = $proc.StandardOutput.ReadLineAsync()
        # Short waits keep Ctrl+C responsive while a long request runs.
        while (-not $task.Wait(200)) { }
        $text = $task.Result
        if ($null -eq $text) { return $null }
        $reply = $text | ConvertFrom-Json
        if ($reply -isnot [pscustomobject] -or $null -eq (Get-ReplyField $reply 'code')) { return $null }
        $done = $true
        $Worker.Requests++
        $reply
    } catch {
        $null
    } finally {
        # Interrupted or broken mid-request: the stream is out of sync, recycle.
        if (-not $done -and $script:Worker -eq $Worker) { Stop-BykitDaemon }
    }
}

function Invoke-BykitFast {
    # Plain function on purpose: $args reaches bykit unmodified as strings.
    $tokens = [string[]]@($args | ForEach-Object { [string]$_ })

    $refusal = Test-BykitFastArgs $tokens
    if ($refusal) {
        [Console]::Error.WriteLine($refusal)
        $global:LASTEXITCODE = 2
        return
    }

    if ($env:BYKIT_NO_DAEMON -eq '1') {
        Stop-BykitDaemon
        return Invoke-BykitCli $tokens
    }
    $memoryMiB = Get-BykitMemoryLimit
    if ($null -eq $memoryMiB) {
        # Checked before any start; the value itself is not echoed.
        [Console]::Error.WriteLine('BYKIT_DAEMON_MEMORY_MIB must be a whole number from 1 to 65536 (digits only).')
        $global:LASTEXITCODE = 2
        return
    }
    $loc = Get-Location
    if ($loc.Provider.Name -ne 'FileSystem') { return Invoke-BykitCli $tokens }
    $cwd = $loc.ProviderPath
    $fingerprint = Get-BykitFingerprint $cwd

    $w = $script:Worker
    if ($w) {
        # Case-sensitive on purpose: any spelling change of the folder recycles the worker.
        $stale = $w.Cwd -cne $cwd -or $w.Fingerprint -cne $fingerprint
        $dead = $true
        try { $dead = $w.Process.HasExited } catch { }
        if ($stale -or $dead) { Stop-BykitDaemon; $w = $null }
    }
    if (-not $w) {
        $bin = Resolve-BykitDaemonBin
        $cooling = $script:LastStartFailure -and ((Get-Date) - $script:LastStartFailure).TotalSeconds -lt 30
        if (-not $bin -or $cooling) { return Invoke-BykitCli $tokens }
        try {
            $w = Start-BykitWorker $bin $cwd $fingerprint $memoryMiB
            $script:LastStartFailure = $null
        } catch {
            $script:LastStartFailure = Get-Date
            return Invoke-BykitCli $tokens
        }
    }

    $reply = Send-BykitRequest $w $tokens
    if ($null -eq $reply) {
        # Worker crashed or is unusable: the request is read-only, run it once via the CLI.
        Stop-BykitDaemon
        return Invoke-BykitCli $tokens
    }
    if ((Get-ReplyField $reply 'recycle') -eq $true) {
        # The request is complete: the worker passed its memory limit after replying and is
        # exiting. Dispose it now; the next call starts a fresh one. Never replay the request.
        $script:RecycleCount++
        $script:LastRecycledPid = $w.Pid
        if ($script:Worker -eq $w) { Stop-BykitDaemon }
    }
    # rejected:true replies are shown as-is and never retried.
    Write-BykitReply $reply
}

# Module removal stops the worker; on host exit the worker sees EOF on stdin and exits.
$ExecutionContext.SessionState.Module.OnRemove = { Stop-BykitDaemon }

Export-ModuleMember -Function Invoke-BykitFast, Stop-BykitDaemon, Get-BykitDaemonStatus
