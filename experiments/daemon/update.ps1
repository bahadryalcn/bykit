#Requires -Version 7.2
# Run in a fresh process. Only files inside the temporary installation change.
param([string] $Bin = './target/debug/bykit.exe')
$ErrorActionPreference = 'Stop'
$binary = (Resolve-Path -LiteralPath $Bin).ProviderPath
$root = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ("bykit-update-" + [guid]::NewGuid().ToString('N')))).FullName
$module = Join-Path $root 'BykitDaemon'
$cli = Join-Path $root 'bykit.exe'
$setup = Join-Path $PSScriptRoot 'install.ps1'
$env:BYKIT_STATS = 'off'
$env:BYKIT_DAEMON_BIN = $env:BYKIT_NO_DAEMON = $env:BYKIT_GIT = $null
$env:BYKIT_DAEMON_MEMORY_MIB = '1024'

function Assert-BykitUpdate([bool] $Pass, [string] $Name) {
    if (!$Pass) { throw "Failed: $Name" }
    Write-Output "ok $Name"
}
try {
    Copy-Item -LiteralPath $binary -Destination $cli
    $env:PATH = "$root;$env:PATH"
    $options = @{ Binary=$cli; ModuleDirectory=$module }
    & $setup @options -UpdateOnly
    Assert-BykitUpdate (!(Test-Path -LiteralPath $module)) 'no implicit opt-in'
    $null = New-Item -ItemType Directory -Path (Join-Path $module 'bin') -Force
    foreach ($name in 'BykitDaemon.psm1','bykit.ps1') {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $module
    }
    $private = Join-Path $module 'bin/bykit.exe'
    Copy-Item -LiteralPath $binary -Destination $private
    $git = (Get-Command git.exe -CommandType Application | Select-Object -First 1).Source
    & $setup @options -UpdateOnly -DirectGit $git
    & $setup @options -UpdateOnly
    Import-Module (Join-Path $module 'BykitDaemon.psm1') -Force
    $file = Join-Path $root 'test.txt'
    [IO.File]::WriteAllText($file,'before')
    $answer = Invoke-BykitFast read $file
    $first = Get-BykitDaemonStatus
    Assert-BykitUpdate ($first.Running -and $answer -match 'before' -and $first.Bin -eq $cli) 'legacy module follows selected CLI'
    Assert-BykitUpdate ($first.Git -eq $git -and !$env:BYKIT_GIT) 'Git selection stays in worker'
    $null = Invoke-BykitFast read $file
    Assert-BykitUpdate ((Get-BykitDaemonStatus).Pid -eq $first.Pid) 'stable worker when unchanged'
    Move-Item -LiteralPath $cli -Destination (Join-Path $root 'old.exe')
    Copy-Item -LiteralPath $binary -Destination $cli
    [IO.File]::SetLastWriteTimeUtc($cli, [datetime]::UtcNow.AddMinutes(1))
    [IO.File]::WriteAllText($file,'after')
    $answer = Invoke-BykitFast read $file
    $second = Get-BykitDaemonStatus
    Assert-BykitUpdate ($second.Running -and $second.Pid -ne $first.Pid -and $second.Requests -eq 1 -and $answer -match 'after') 'next request replaces stale worker exactly once'
    $env:BYKIT_DAEMON_BIN = $private
    $env:BYKIT_GIT = Join-Path $root 'explicit.exe'
    $null = Invoke-BykitFast read $file
    $custom = Get-BykitDaemonStatus
    Assert-BykitUpdate ($custom.Bin -eq $private -and $custom.Git -eq $env:BYKIT_GIT) 'explicit binary and Git override win'
    $env:BYKIT_DAEMON_BIN = $env:BYKIT_GIT = $null
    & $setup -Binary $private -ModuleDirectory $module -UpdateOnly
    $null = Invoke-BykitFast read $file
    Assert-BykitUpdate ((Get-BykitDaemonStatus).Bin -eq $cli) 'other CLI install cannot retarget worker'
    $binding = Join-Path $module 'worker.json'
    $saved = [IO.File]::ReadAllText($binding)
    $changed = $saved | ConvertFrom-Json
    $changed.launcher = Join-Path $root 'another-launcher.exe'
    [IO.File]::WriteAllText($binding, ($changed | ConvertTo-Json))
    $null = Invoke-BykitFast read $file
    $state = Get-BykitDaemonStatus
    Assert-BykitUpdate ($state.Running -and !$state.Git) 'different Git launcher disables shortcut'
    [IO.File]::WriteAllText($binding, '{')
    $answer = Invoke-BykitFast read $file
    $state = Get-BykitDaemonStatus
    Assert-BykitUpdate (!$state.Running -and !$state.Bin -and $answer -match 'after') 'broken binding never launches legacy copy'
    [IO.File]::WriteAllText($binding, $saved)
    & $setup @options -DirectGit ''
    $null = Invoke-BykitFast read $file
    $state = Get-BykitDaemonStatus
    Assert-BykitUpdate ($state.Running -and $state.Bin -eq $cli -and !$state.Git) 'clear direct Git choice'
} finally {
    Remove-Module BykitDaemon -ErrorAction Ignore
    if ([IO.Path]::GetDirectoryName($root) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath([IO.Path]::GetTempPath())) -and
        [IO.Path]::GetFileName($root) -match '^bykit-update-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
