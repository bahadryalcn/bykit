#Requires -Version 5.1
# Install from a trusted checkout or verified Windows ZIP. No profile or alias changes.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Binary,
    [string] $ModuleDirectory = [IO.Path]::Combine([Environment]::GetFolderPath('MyDocuments'), 'PowerShell', 'Modules', 'BykitDaemon'),
    [string] $DirectGit,
    [switch] $UpdateOnly
)
$ErrorActionPreference = 'Stop'

function Get-BykitInstallExecutable([string] $File, [string] $Name) {
    $item = Get-Item -LiteralPath $File -ErrorAction Stop
    if ($item -isnot [IO.FileInfo] -or $item.Name -ine $Name) { throw "Expected $Name at $File" }
    $item.FullName
}

# Publish each complete file beside its destination, never a half-written module.
function Write-BykitModuleFile([string] $Name, [byte[]] $Bytes) {
    $dest = Join-Path $ModuleDirectory $Name
    $tmp = Join-Path $ModuleDirectory ([IO.Path]::GetRandomFileName())
    try {
        [IO.File]::WriteAllBytes($tmp, $Bytes)
        if ([IO.File]::Exists($dest)) {
            $backup = $tmp + '.previous'
            [IO.File]::Replace($tmp, $dest, $backup)
            [IO.File]::Delete($backup)
        } else {
            [IO.File]::Move($tmp, $dest)
        }
    } finally {
        if ([IO.File]::Exists($tmp)) { [IO.File]::Delete($tmp) }
    }
}

$scriptNames = 'BykitDaemon.psm1', 'bykit.ps1'
$bound = Join-Path $ModuleDirectory 'worker.json'
$legacy = Join-Path $ModuleDirectory 'bin\bykit.exe'
if ($UpdateOnly) {
    foreach ($name in $scriptNames) {
        if (!(Test-Path -LiteralPath (Join-Path $ModuleDirectory $name) -PathType Leaf)) { return }
    }
    if (![IO.File]::Exists($bound) -and ![IO.File]::Exists($legacy)) { return }
}
$cli = Get-BykitInstallExecutable $Binary 'bykit.exe'
$config = [ordered]@{cli=$cli}
if ([IO.File]::Exists($bound)) {
    $saved = [IO.File]::ReadAllText($bound) | ConvertFrom-Json
    if ($UpdateOnly -and $saved.cli -ine $cli) { return }
    if ($saved.git -and $saved.launcher) {
        $config.git = $saved.git
        $config.launcher = $saved.launcher
    }
}
if ($PSBoundParameters.ContainsKey('DirectGit')) {
    if ($DirectGit) {
        $config.git = Get-BykitInstallExecutable $DirectGit 'git.exe'
        $config.launcher = (Get-Command git -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    } else {
        $config.Remove('git')
        $config.Remove('launcher')
    }
}
$null = New-Item -ItemType Directory -Path $ModuleDirectory -Force
$ModuleDirectory = (Get-Item -LiteralPath $ModuleDirectory).FullName
foreach ($name in $scriptNames) {
    Write-BykitModuleFile $name ([IO.File]::ReadAllBytes((Join-Path $PSScriptRoot $name)))
}
Write-BykitModuleFile 'worker.json' ([Text.Encoding]::UTF8.GetBytes(($config | ConvertTo-Json -Compress)))
Write-Host "BykitDaemon linked to $cli"
