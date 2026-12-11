# Starts the title with the settings this fork is played with (README.md, "How to run it").
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{VIbe_PANEL='1'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    VIbe_TEXTURE_NO_WAIT = '1'; VIbe_RELAY = '2'; VIbe_WIDE_BACK = '1'; VIbe_CARD_REHASH_RUNS = '1'
    VIbe_JOIN_COPIES = '1'; VIbe_INDIRECT_WINDOW = '1'; VIbe_RELAY_COPY = '1'; VIbe_CARD_STEPS = '2'
    VIbe_INDIRECT_BATCH = '2'; VIbe_MAP_THREADS = '1'; VIbe_TITLE_PRIORITIES = '0'; VIbe_CARD_AWAKE = '1'
    VIbe_SHOW_AFTER = '1'; VIbe_AMBIENT = '0.8'; VIbe_D3D12_DRED = 'light'; VIbe_SKIP_PIPELINES = 'none'
}
if ($Safe) {
    $settings.VIbe_UNDER_WIDE = '0'; $settings.VIbe_LAND_ECHO = '0'
} else {
    $settings.VIbe_THIN = '1'; $settings.VIbe_JOIN_PARTS = '16'; $settings.VIbe_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.VIbe_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$VIbe = Join-Path $PSScriptRoot "..\target\$Build\VIbe.exe"
if (-not (Test-Path $VIbe)) { Write-Host "No $VIbe. Build it first (README.md)."; return }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; return }
# (Other settings left over in this window go; where your files are stays.)
$paths = 'VIbe_CONFIG', 'VIbe_GAME_DIR', 'VIbe_CACHE_DIR', 'VIbe_DATA_DIR'
Get-ChildItem Env:VIbe_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # VIbe.toml is looked for here
try { & $VIbe run $Exe --execute } finally { Pop-Location }
