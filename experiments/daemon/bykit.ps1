#Requires -Version 7.2
# Opt-in `bykit` entry point. Profile: Set-Alias -Name bykit -Value <absolute path>\bykit.ps1
# A script (not a function) so `exit` sets $? and `&&` / `||` see bykit's real exit code.
# No param block on purpose: $args stays raw and is passed on as one array, never splatted.

$bykitModulePath = [System.IO.Path]::Combine($PSScriptRoot, 'BykitDaemon.psm1')
# Always the sibling module, even if another BykitDaemon is loaded or installed.
$bykitModule = Get-Module BykitDaemon | Where-Object { $_.Path -eq $bykitModulePath } | Select-Object -First 1
if (-not $bykitModule) {
    $bykitModule = Import-Module -Name $bykitModulePath -Global -PassThru -ErrorAction Stop
}
$bykitRoute = $bykitModule.ExportedCommands['Invoke-BykitAuto']

if ($MyInvocation.ExpectingInput) {
    & $bykitRoute -Invocation $MyInvocation -Arguments $args -InputItems @($input) -ExpectingInput
} else {
    & $bykitRoute -Invocation $MyInvocation -Arguments $args
}
exit $LASTEXITCODE
