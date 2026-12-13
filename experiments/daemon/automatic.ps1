#Requires -Version 7.2
# Exercise the same "bykit" spelling a user types, including PowerShell's
# treatment of -- and pipeline input. Run in a fresh PowerShell process.
param([switch] $Installed)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if (-not $Installed) {
    $env:BYKIT_DAEMON_BIN = (Resolve-Path ./target/debug/bykit.exe).Path
    $env:BYKIT_DAEMON_MEMORY_MIB = '1024'
    $env:PATH = "$(Split-Path $env:BYKIT_DAEMON_BIN);$env:PATH"
    Set-Alias -Name bykit -Value (Join-Path $PSScriptRoot 'bykit.ps1') -Scope Script
}
$env:BYKIT_STATS = 'off'
function Assert-BykitCheck([bool] $Pass, [string] $Name) {
    if (-not $Pass) { throw "Failed: $Name" }
    "ok $Name"
}
$root = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ('bykit-routing-' + [guid]::NewGuid().ToString('N')))).FullName
$env:LOCALAPPDATA = $env:APPDATA = $env:XDG_STATE_HOME = $root
Push-Location -LiteralPath $root
try {
    $file = Join-Path $root 'two words.txt'
    [IO.File]::WriteAllText($file, "İstanbul`nαβγ`n")
    [IO.File]::WriteAllText((Join-Path $root 'settings.json'), '{"n":1}')
    [IO.File]::WriteAllText((Join-Path $root 'main.rs'), "fn hello() {}`n")
    $normal = bykit.exe read 'two words.txt'
    $routed = bykit read 'two words.txt'
    $s = Get-BykitDaemonStatus
    Assert-BykitCheck ($s.Running -and $s.Requests -eq 1 -and ($normal -join "`n") -ceq ($routed -join "`n")) 'automatic read with Unicode and spaces'
    $before = $s.Pid
    $value = bykit json settings.json n
    $found = bykit find 'hello' main.rs
    $symbol = bykit symbol hello main.rs
    $s = Get-BykitDaemonStatus
    Assert-BykitCheck ($s.Pid -eq $before -and $s.Requests -eq 4 -and $value -eq '1' -and $found -match 'hello' -and $symbol -match 'hello') 'json, find and symbol reuse'
    $null = bykit json settings.json --set n=2
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and (Get-BykitDaemonStatus).Requests -eq 4 -and [IO.File]::ReadAllText((Join-Path $root 'settings.json')) -match '"n"\s*:\s*2') 'JSON mutation uses CLI'
    $value = bykit json settings.json n
    Assert-BykitCheck ($value -eq '2' -and (Get-BykitDaemonStatus).Requests -eq 5) 'fresh value after edit'
    $null = '{"settings.json":{"added":42}}' | bykit json . --set-each -
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and [IO.File]::ReadAllText((Join-Path $root 'settings.json')) -match '"added"\s*:\s*42') 'stdin reaches CLI'
    $jsonText = bykit --json read main.rs
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and ($jsonText | ConvertFrom-Json) -and "$jsonText" -match 'hello') 'global flags'
    $out = bykit run -- pwsh -NoProfile -NonInteractive -Command 'Write-Output bykit-test-marker'
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and "$out" -match 'bykit-test-marker') 'literal run separator'
    $seconds = 8
    $continued = $false
    $null = bykit run --timeout $seconds -- pwsh -NoProfile -NonInteractive -Command 'exit 7' 2>&1 && ($continued = $true)
    Assert-BykitCheck (-not $continued -and $LASTEXITCODE -eq 7) 'native failure stops conditional execution'
    $null = bykit read 'two words.txt' --changes --changes-reset
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and (Get-BykitDaemonStatus).Requests -eq 5) 'stateful read uses CLI'
    $normal = bykit.exe find -- hello main.rs
    $routed = bykit find -- hello main.rs
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and ($normal -join "`n") -ceq ($routed -join "`n")) 'literal separator'
    $errors = bykit read missing.txt 2>&1
    $succeeded = $?
    Assert-BykitCheck (-not $succeeded -and $LASTEXITCODE -eq 1 -and "$errors" -match 'missing.txt') 'daemon failure supports status and redirection'
    $arguments = @('run', '--', 'pwsh', '-NoProfile', '-NonInteractive', '-Command', 'Write-Output bykit-splat')
    $out = bykit @arguments
    Assert-BykitCheck ($LASTEXITCODE -eq 0 -and "$out" -match 'bykit-splat') 'argument array with explicit separator'
    $env:BYKIT_NO_DAEMON = '1'
    $value = bykit json settings.json n
    Assert-BykitCheck ($value -eq '2' -and -not (Get-BykitDaemonStatus).Running) 'opt out'
    Remove-Item Env:BYKIT_NO_DAEMON
    $env:BYKIT_DAEMON_MEMORY_MIB = '1'
    $a = bykit json settings.json n
    $p1 = (Get-BykitDaemonStatus).LastRecycledPid
    $b = bykit read main.rs
    $s = Get-BykitDaemonStatus
    Assert-BykitCheck ($a -eq '2' -and "$b" -match 'hello' -and -not $s.Running -and $s.RecycleCount -eq 2 -and $s.LastRecycledPid -ne $p1) 'two completed requests across memory recycling'
} finally {
    if (Get-Module BykitDaemon) { Stop-BykitDaemon }
    Pop-Location
    if ((Split-Path -Parent $root) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and (Split-Path -Leaf $root) -like 'bykit-routing-*') {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
