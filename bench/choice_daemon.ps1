# Local companion to choice-v1. Run via a fresh pwsh -NoProfile after choice_sessions.py prepare.
param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
$env:BYKIT_DAEMON_BIN = (Resolve-Path -LiteralPath $Binary).Path
$env:BYKIT_STATS = 'off'
$env:BYKIT_DAEMON_MEMORY_MIB = '1024'
Import-Module "$PSScriptRoot/../experiments/daemon/BykitDaemon.psm1" -Force
function Measure-ChoiceLookup([string[]]$Tokens, [bool]$Fast) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    if ($Fast) { $lines = @(Invoke-BykitFast @Tokens) }
    else { $lines = @(& $env:BYKIT_DAEMON_BIN @Tokens) }
    $clock.Stop()
    if ($LASTEXITCODE -ne 0 -or !$lines.Count) { throw "Failed lookup $Tokens" }
    [pscustomobject]@{ text = ($lines -join "`n").TrimEnd(); ms = $clock.Elapsed.TotalMilliseconds }
}
Push-Location "$PSScriptRoot/../target/agent-choice/fixture"
try {
    $cases = [ordered]@{
        schema = @('sql', 'ledger.db', '--schema', 'sales')
        aggregate = @('sql', 'ledger.db', 'SELECT store, count(*) FROM sales GROUP BY store ORDER BY store')
    }
    foreach ($entry in $cases.GetEnumerator()) {
        Stop-BykitDaemon
        $cold = Measure-ChoiceLookup $entry.Value $true
        $worker = (Get-BykitDaemonStatus).Pid
        $cli = @()
        $warm = @()
        foreach ($i in 1..21) {
            foreach ($fast in @([bool]($i % 2), !($i % 2))) {
                $sample = Measure-ChoiceLookup $entry.Value $fast
                if ($cold.text -cne $sample.text) { throw "Output mismatch for $($entry.Key)" }
                if ($fast) { $warm += $sample.ms } else { $cli += $sample.ms }
            }
        }
        $status = Get-BykitDaemonStatus
        if (!$worker -or $status.Pid -ne $worker -or $status.Requests -ne 22) { throw 'Worker restarted or CLI fallback' }
        [pscustomobject]@{
            task = $entry.Key
            rounds = 21
            cliMedianMs = [math]::Round(($cli | Sort-Object)[10], 3)
            warmMedianMs = [math]::Round(($warm | Sort-Object)[10], 3)
            firstRequestMs = [math]::Round($cold.ms, 3)
        } | ConvertTo-Json -Compress
    }
} finally {
    Stop-BykitDaemon
    Pop-Location
}
