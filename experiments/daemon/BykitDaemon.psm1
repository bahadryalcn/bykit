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
$script:Supported = @('read', 'find', 'symbol', 'json', 'diff', 'sql')
# A managed installation records the trusted CLI path once, outside the workspace.
# Never use PATH to select the worker. Keep old ZIP and development layouts usable.
$script:WorkerConfig = [System.IO.Path]::Combine($PSScriptRoot, 'worker.json')
$script:BundledBin = [System.IO.Path]::Combine($PSScriptRoot, 'bin', 'bykit.exe')
$script:RepoBin = [System.IO.Path]::GetFullPath(
    [System.IO.Path]::Combine($PSScriptRoot, '..', '..', 'target', 'daemon', 'release', 'bykit.exe'))

function Get-BykitWorkerConfig {
    if (![IO.File]::Exists($script:WorkerConfig)) { return @{} }
    try {
        $config = [IO.File]::ReadAllText($script:WorkerConfig) | ConvertFrom-Json -AsHashtable -ErrorAction Stop
        if ($config -is [System.Collections.IDictionary] -and $config['cli'] -is [string]) { return $config }
    } catch { }
    # A broken binding must not silently select the stale bundled copy.
    return @{cli=''}
}

function Resolve-BykitDaemonBin($Config = (Get-BykitWorkerConfig)) {
    $custom = $env:BYKIT_DAEMON_BIN
    if ($custom) {
        # Explicit choice wins and is never replaced by another candidate.
        if (-not [System.IO.Path]::IsPathFullyQualified($custom)) { return $null }
        if (Test-Path -LiteralPath $custom -PathType Leaf) { return $custom }
        return $null
    }
    if ($Config.Contains('cli')) {
        $path = $Config['cli']
        if ([IO.Path]::IsPathFullyQualified($path) -and [IO.Path]::GetFileName($path) -ieq 'bykit.exe' -and [IO.File]::Exists($path)) { return $path }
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
    # Applications only: never an alias or function named bykit, so no recursion.
    $cmd = Get-Command bykit.exe -CommandType Application -ErrorAction Ignore | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    Resolve-BykitDaemonBin
}

# Returns a refusal message for requests this wrapper must not run, else $null.
# Refused requests never reach the worker or the CLI fallback.
function Test-BykitFastArgs([string[]] $Tokens) {
    if ($Tokens.Count -eq 0) { return 'usage: Invoke-BykitFast <read|find|symbol|json|diff|sql> ...' }
    $first = $Tokens[0]
    if ($script:Supported -notcontains $first) {
        return "Invoke-BykitFast supports only: $($script:Supported -join ', '). Use plain bykit for other commands."
    }
    $rest = @($Tokens | Select-Object -Skip 1)
    foreach ($t in $rest) {
        if ($t -eq '-') { return "Invoke-BykitFast does not read stdin ('-'). Use plain bykit." }
    }
    switch ($first) {
        'sql' {
            # Route common database-first forms. Leave other CLI layouts and
            # statements with process-wide effects (e.g. PRAGMA) to the exe.
            if ($rest.Count -eq 0 -or $rest[0].StartsWith('-') -or $rest -contains '--' -or
                ($rest.Count -gt 1 -and $rest -cnotcontains '--schema' -and $rest -cnotcontains '--inspect' -and $rest -cnotcontains '--profile' -and
                    $rest[1] -notmatch '\A[ \t\n\r\f]*(SELECT|WITH|VALUES)([ \t\n\r\f]|\z)' -and
                    ($rest.Count -ne 2 -or $rest[1] -cnotin @('--json', '--all')))) {
                return 'Use sql DATABASE [SELECT, WITH or VALUES query], sql DATABASE --profile [TABLE] or sql DATABASE [--schema] [--inspect] [TABLE]. Use plain bykit for other forms.'
            }
        }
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
function Get-BykitFingerprint([string] $Cwd, [string] $Bin) {
    $sb = [System.Text.StringBuilder]::new()
    $vars = [System.Environment]::GetEnvironmentVariables()
    $names = [string[]]::new($vars.Count)
    $vars.Keys.CopyTo($names, 0)
    [System.Array]::Sort($names, [System.StringComparer]::Ordinal)
    foreach ($name in $names) {
        [void]$sb.Append($name).Append('=').Append($vars[$name]).Append("`0")
    }
    $configs = [System.Collections.Generic.List[string]]::new()
    $configs.Add($script:WorkerConfig)
    if ($Bin) { $configs.Add($Bin) }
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
            [void]$sb.Append($c).Append('|').Append($info.Length).Append('|').Append($info.LastWriteTimeUtc.Ticks).Append('|').Append($info.CreationTimeUtc.Ticks).Append("`0")
        }
    }
    $bytes = $script:Utf8.GetBytes($sb.ToString())
    [void]$sb.Clear()
    [System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes))
}

function Start-BykitWorker([string] $Bin, [string] $Cwd, [string] $Fingerprint, [int] $MemoryMiB) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($Bin)
    # The direct executable is an explicit install-time choice, never inferred
    # from an arbitrary Git launcher. Respect overrides and a change of toolchain.
    $config = Get-BykitWorkerConfig
    if (!$env:BYKIT_GIT -and $config['git'] -is [string] -and $config['launcher'] -is [string]) {
        $git = $config['git']
        $selected = Get-Command git -CommandType Application -ErrorAction Ignore | Select-Object -First 1
        if ($selected -and $selected.Source -ieq $config['launcher'] -and
            [IO.Path]::IsPathFullyQualified($git) -and [IO.Path]::GetFileName($git) -ieq 'git.exe' -and [IO.File]::Exists($git)) {
            $psi.Environment['BYKIT_GIT'] = $git
        }
    }
    foreach ($a in 'daemon', '--stdio', '--ready', '--idle-seconds', '600', '--memory-mib', [string]$MemoryMiB) {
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
        Git         = $psi.Environment['BYKIT_GIT']
        Cwd         = $Cwd
        Fingerprint = $Fingerprint
        MemoryMiB   = $MemoryMiB
        Started     = Get-Date
        Requests    = 0
    }
    # Only fall back to the CLI before sending any user request. A previous
    # release or a binary without the daemon feature cannot acknowledge this.
    $ready = $proc.StandardOutput.ReadLineAsync()
    if (-not $ready.Wait(5000) -or $ready.Result -cne '{"ready":1}') {
        throw 'bykit daemon did not acknowledge startup'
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
        Git             = if ($w) { $w.Git } else { $env:BYKIT_GIT }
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

# Writes stderr text. With -Record, each line becomes an error record shaped like native
# stderr, so `2>&1` and `2>` capture it; otherwise it goes straight to the console.
function Write-BykitStderr([string] $Text, [switch] $Record) {
    if ($Text.Length -eq 0) { return }
    if (-not $Record) { [Console]::Error.Write($Text); return }
    $lines = $Text -split "`n"
    if ($lines[-1] -eq '') { $lines = $lines[0..($lines.Count - 2)] }
    foreach ($line in $lines) {
        $errorRecord = [System.Management.Automation.ErrorRecord]::new(
            [System.Management.Automation.RemoteException]::new($line.TrimEnd("`r")),
            'NativeCommandErrorMessage', [System.Management.Automation.ErrorCategory]::NotSpecified, $null)
        Write-Error -ErrorRecord $errorRecord -ErrorAction Continue
    }
}

# -Auto: stderr of a failed request becomes error records (redirectable). Stderr of a
# successful request stays on the console, because any error record would make $? false.
function Write-BykitReply($Reply, [switch] $Auto) {
    $out = [string](Get-ReplyField $Reply 'stdout')
    if ($out.Length -gt 0) {
        $lines = $out -split "`n"
        if ($lines[-1] -eq '') { $lines = $lines[0..($lines.Count - 2)] }
        foreach ($line in $lines) { $line.TrimEnd("`r") }
    }
    $code = Get-ReplyField $Reply 'code'
    $code = if ($null -eq $code) { 1 } else { [int]$code }
    Write-BykitStderr ([string](Get-ReplyField $Reply 'stderr')) -Record:($Auto -and $code -ne 0)
    $global:LASTEXITCODE = $code
}

function Invoke-BykitCli([string[]] $Tokens, $InputItems, [switch] $Piped, [switch] $Auto) {
    $bin = Resolve-BykitCliBin
    if (-not $bin) {
        Write-BykitStderr "bykit: no bykit.exe found (PATH or BYKIT_DAEMON_BIN).`n" -Record:$Auto
        $global:LASTEXITCODE = 127
        return
    }
    if ($Piped) { $InputItems | & $bin @Tokens } else { & $bin @Tokens }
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
    Invoke-BykitSafe $tokens
}

# Runs a request that already passed Test-BykitFastArgs. With -Auto, an invalid memory
# limit sends the request to the CLI instead of failing.
function Invoke-BykitSafe([string[]] $tokens, [switch] $Auto) {
    if ($env:BYKIT_NO_DAEMON -eq '1') {
        Stop-BykitDaemon
        return Invoke-BykitCli $tokens -Auto:$Auto
    }
    $memoryMiB = Get-BykitMemoryLimit
    if ($null -eq $memoryMiB) {
        if ($Auto) { return Invoke-BykitCli $tokens -Auto }
        # Checked before any start; the value itself is not echoed.
        [Console]::Error.WriteLine('BYKIT_DAEMON_MEMORY_MIB must be a whole number from 1 to 65536 (digits only).')
        $global:LASTEXITCODE = 2
        return
    }
    $loc = Get-Location
    if ($loc.Provider.Name -ne 'FileSystem') { return Invoke-BykitCli $tokens -Auto:$Auto }
    $cwd = $loc.ProviderPath
    $w = $script:Worker
    if ($w) {
        $fingerprint = Get-BykitFingerprint $cwd $w.Bin
        # Case-sensitive on purpose: any spelling change of the folder recycles the worker.
        $stale = $w.Cwd -cne $cwd -or $w.Fingerprint -cne $fingerprint
        $dead = $true
        try { $dead = $w.Process.HasExited } catch { }
        if ($stale -or $dead) { Stop-BykitDaemon; $w = $null }
    }
    if (-not $w) {
        $bin = Resolve-BykitDaemonBin
        $cooling = $script:LastStartFailure -and ((Get-Date) - $script:LastStartFailure).TotalSeconds -lt 30
        if (-not $bin -or $cooling) { return Invoke-BykitCli $tokens -Auto:$Auto }
        try {
            $w = Start-BykitWorker $bin $cwd (Get-BykitFingerprint $cwd $bin) $memoryMiB
            $script:LastStartFailure = $null
        } catch {
            Stop-BykitDaemon
            $script:LastStartFailure = Get-Date
            return Invoke-BykitCli $tokens -Auto:$Auto
        }
    }

    $reply = Send-BykitRequest $w $tokens
    if ($null -eq $reply) {
        # The worker may already have completed the command. Never replay it.
        Stop-BykitDaemon
        Write-BykitStderr "bykit: daemon reply lost. Request was not retried.`n" -Record:$Auto
        $global:LASTEXITCODE = 1
        return
    }
    if ((Get-ReplyField $reply 'recycle') -eq $true) {
        # The request is complete: the worker passed its memory limit after replying and is
        # exiting. Dispose it now; the next call starts a fresh one. Never replay the request.
        $script:RecycleCount++
        $script:LastRecycledPid = $w.Pid
        if ($script:Worker -eq $w) { Stop-BykitDaemon }
    }
    # rejected:true replies are shown as-is and never retried.
    Write-BykitReply $reply -Auto:$Auto
}

# PowerShell drops a bare `--` before a script or function sees $args (native commands keep
# it). This finds where it stood by parsing the invocation text, never running it. It returns
# the index in $args, -1 when there was none, or -2 when it cannot be placed safely.
# Every argument element is one $args entry, except splatting (@x) and -name:value; the side
# of the `--` without those is counted, so `run --timeout $s -- cmd @rest` still works.
function Get-BykitDashDashIndex($Invocation, [int] $ArgCount) {
    $sources = [System.Collections.Generic.List[object]]::new()
    $statement = $Invocation.PSObject.Properties['Statement']   # PowerShell 7.4+
    if ($statement -and $statement.Value) { $sources.Add(@([string]$statement.Value, -1)) }
    if ($Invocation.Line) { $sources.Add(@([string]$Invocation.Line, ($Invocation.OffsetInLine - 1))) }
    $sawDash = $false
    foreach ($source in $sources) {
        $text, $offset = $source
        # Cheap check first: no standalone `--` word, no parsing (`--lines` etc. never match).
        if ($text -notmatch '(?:^|\s)--(?:\s|$|;|\|)') { continue }
        $parsed = $null; $parseErrors = $null
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($text, [ref]$parsed, [ref]$parseErrors)
        $dashes = @($parsed | Where-Object { $_.Kind -eq [System.Management.Automation.Language.TokenKind]::MinusMinus })
        if ($dashes.Count -eq 0) { continue }   # quoted '--' only: already in $args
        $sawDash = $true
        $commands = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] }, $true))
        if ($offset -ge 0) {
            $commands = @($commands |
                Where-Object { $_.Extent.StartOffset -le $offset -and $offset -lt $_.Extent.EndOffset } |
                Sort-Object { $_.Extent.EndOffset - $_.Extent.StartOffset } | Select-Object -First 1)
        } else {
            $commands = @($commands | Where-Object { $_.GetCommandName() -eq $Invocation.InvocationName })
        }
        if ($commands.Count -ne 1 -or $commands[0].GetCommandName() -ne $Invocation.InvocationName) { continue }
        $cmd = $commands[0]
        $elements = @($cmd.CommandElements | Select-Object -Skip 1)
        # First `--` of this command that is not nested inside another argument.
        $marker = $null
        foreach ($d in ($dashes | Sort-Object { $_.Extent.StartOffset })) {
            if ($d.Extent.StartOffset -lt $cmd.Extent.StartOffset -or $d.Extent.EndOffset -gt $cmd.Extent.EndOffset) { continue }
            $nested = @($elements | Where-Object {
                    $_.Extent.StartOffset -lt $d.Extent.StartOffset -and $d.Extent.EndOffset -le $_.Extent.EndOffset })
            if ($nested.Count -eq 0) { $marker = $d; break }
        }
        if (-not $marker) { return -1 }
        $before = @($elements | Where-Object { $_.Extent.EndOffset -le $marker.Extent.StartOffset })
        $after = @($elements | Where-Object { $_.Extent.StartOffset -ge $marker.Extent.EndOffset })
        if (Test-BykitCountable $before) { return $before.Count }
        if (Test-BykitCountable $after) {
            $index = $ArgCount - $after.Count
            if ($index -ge 0) { return $index }
        }
        return -2
    }
    if ($sawDash) { -2 } else { -1 }
}

# True when each element is exactly one $args entry.
function Test-BykitCountable($Elements) {
    foreach ($e in $Elements) {
        if ($e -is [System.Management.Automation.Language.VariableExpressionAst] -and $e.Splatted) { return $false }
        if ($e -is [System.Management.Automation.Language.CommandParameterAst] -and $null -ne $e.Argument) { return $false }
    }
    $true
}

# Shared entry for bykit.ps1 (the opt-in `bykit` alias target). Safe reads go to the worker
# like Invoke-BykitFast; every other request, including piped input, runs once through the
# real bykit.exe with its output, errors and exit code untouched. Arguments arrive as the
# caller's raw $args array, never splatted, so nothing is lost on the way in.
function Invoke-BykitAuto {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)] [System.Management.Automation.InvocationInfo] $Invocation,
        [AllowNull()] [AllowEmptyCollection()] [object[]] $Arguments = @(),
        [AllowNull()] [AllowEmptyCollection()] [object[]] $InputItems = @(),
        [switch] $ExpectingInput
    )
    $raw = [System.Collections.Generic.List[object]]::new()
    if ($null -ne $Arguments) { foreach ($a in $Arguments) { $raw.Add($a) } }
    $index = Get-BykitDashDashIndex $Invocation $raw.Count
    if ($index -eq -2 -or $index -gt $raw.Count) {
        Write-BykitStderr "bykit: could not place a bare '--' here; quote it as '--'.`n" -Record
        $global:LASTEXITCODE = 2
        return
    }
    if ($index -ge 0) { $raw.Insert($index, '--') }

    # Like native argument passing: arrays become separate arguments, $null is dropped.
    $list = [System.Collections.Generic.List[string]]::new()
    foreach ($a in $raw) {
        if ($null -eq $a) { continue }
        if ($a -is [System.Collections.IList]) {
            foreach ($item in $a) { if ($null -ne $item) { $list.Add([string]$item) } }
        } else {
            $list.Add([string]$a)
        }
    }
    $tokens = $list.ToArray()

    if ($ExpectingInput) { return Invoke-BykitCli $tokens -InputItems $InputItems -Piped -Auto }
    if ($null -eq (Test-BykitFastArgs $tokens)) { return Invoke-BykitSafe $tokens -Auto }
    Invoke-BykitCli $tokens -Auto
}

# Module removal stops the worker; on host exit the worker sees EOF on stdin and exits.
$ExecutionContext.SessionState.Module.OnRemove = { Stop-BykitDaemon }

Export-ModuleMember -Function Invoke-BykitFast, Invoke-BykitAuto, Stop-BykitDaemon, Get-BykitDaemonStatus
