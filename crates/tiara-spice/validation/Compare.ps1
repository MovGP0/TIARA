# Run in a separate pwsh process so build settings are local to the check.
#Requires -Version 7.3
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$work = Join-Path $root '.temp/spicesharp-dotnet'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$env:TEMP = $env:TMP = $env:TMPDIR = $work
$env:DOTNET_CLI_HOME = $work
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$env:DOTNET_NOLOGO = '1'
$env:DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE = '1'
$env:NUGET_PACKAGES = Join-Path $work 'packages'
$env:NUGET_HTTP_CACHE_PATH = Join-Path $work 'http'
$env:NUGET_PLUGINS_CACHE_PATH = Join-Path $work 'plugins'
$env:NUGET_SCRATCH = Join-Path $work 'scratch'
$env:SPICESHARP_REFERENCE = Join-Path $work "results-$PID.txt"
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path $root 'target'
}
$project = Join-Path $PSScriptRoot 'Reference.csproj'
$output = Join-Path $work 'out'
dotnet restore $project --artifacts-path $output --source https://api.nuget.org/v3/index.json
dotnet build $project --no-restore --artifacts-path $output -p:UseSharedCompilation=false
$runner = Join-Path $output 'bin/Reference/debug/Reference.dll'
$baseline = Join-Path $work "unadjusted-$PID.txt"
dotnet $runner $baseline --legacy-temperature
dotnet $runner $env:SPICESHARP_REFERENCE
Write-Output "Unadjusted 300.15 K reference saved to $baseline"
cargo test --manifest-path (Join-Path $root 'Cargo.toml') --locked -p tiara-spice --test reference -- --include-ignored
