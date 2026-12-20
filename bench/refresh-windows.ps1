# Run from the repository root with the comparison tools installed.
param(
    [Parameter(Mandatory)][string]$Browser,
    [Parameter(Mandatory)][string]$AgentBrowser,
    [Parameter(Mandatory)][string]$PlaywrightCli,
    [Parameter(Mandatory)][string]$WindowsTools,
    [string]$Rtk = (Get-Command rtk.exe).Source,
    [string]$Bgrep = (Get-Command bgrep.exe).Source,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$ExpectedSha256
)
$ErrorActionPreference = 'Stop'
$env:PYTHONUTF8 = '1'
$gitTools = "$env:ProgramFiles\Git\usr\bin"
Resolve-Path -LiteralPath "$gitTools\bash.exe" | Out-Null
$env:PATH = "$gitTools;$env:PATH"
function Invoke-Benchmark([string]$Script, [string[]]$Options) {
    bykit run --timeout 1800 -- python "bench/$Script.py" @Options
    if ($LASTEXITCODE) { throw "$Script failed" }
}
$tools = @($Browser, $AgentBrowser, $PlaywrightCli, $Rtk, $Bgrep, $WindowsTools)
foreach ($tool in $tools) { Resolve-Path -LiteralPath $tool | Out-Null }
Get-Command python, node, git, rg, sqlite3, jq | Out-Null
if (!$ExpectedSha256) {
    bykit run --timeout 900 -- cargo build --release --locked
    if ($LASTEXITCODE) { throw "Release build failed" }
}
$exe = (Resolve-Path target/release/bykit.exe).Path
$digest = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ($ExpectedSha256 -and $digest -ne $ExpectedSha256) { throw "Release binary digest mismatch" }
$package = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw "Cannot check release version" }
$version = ($package.packages | Where-Object name -eq 'bykit').version
if (!$version -or (& $exe --version) -ne "bykit $version") { throw "Release binary version mismatch" }
$out = "bench/results/current/windows"
New-Item -ItemType Directory -Force $out | Out-Null
$common = @('--bykit', $exe, '--browser', $Browser, '--label', 'Windows x64, local host',
            '--runs', '7', '--warmup', '2', '--new-modes')
Invoke-Benchmark compare ($common + @('--out', "$out/usual.md", '--json', "$out/usual.json"))
Invoke-Benchmark compare_rivals ($common + @('--rtk', $Rtk, '--agent-browser', $AgentBrowser, '--out', "$out/agents.md", '--json', "$out/agents.json"))
Invoke-Benchmark check_log @('--bykit', $exe, '--out', "$out/log.json")
Invoke-Benchmark compare_extra @('--bykit', $exe, '--bgrep', $Bgrep, '--suite', 'bgrep', '--runs', '15', '--out', "$out/bgrep.json")
Invoke-Benchmark perf_suite @('--bykit', $exe, '--fixtures-only', '--json', "$out/perf.json")
Invoke-Benchmark compare_extra @('--bykit', $exe, '--windows-tools', $WindowsTools, '--runs', '7', '--out', "$out/special.json")
Invoke-Benchmark compare_extra @('--bykit', $exe, '--playwright-cli', $PlaywrightCli, '--browser', $Browser, '--runs', '5', '--out', "$out/playwright.json")
Invoke-Benchmark session_results @('--bykit', $exe, '--browser', $Browser, '--out', "$out/sessions.json")
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $digest -or
    (Get-Content -Raw "$out/bgrep.json" | ConvertFrom-Json).sha256.bykit -ne $digest) {
    throw "Release binary changed during measurement"
}
