# Starts your own copy of the title on the base with the settings tested on an RTX 4070 SUPER and, since
# 8 December 2026, an RTX 3060 (model X profile, 2560x1440 output, DLSS Quality when NVIDIA Streamline is set up).
#
#   .\scripts\play-base.ps1 -Exe 'D:\Games\MyDump\<the title's executable>'
#   .\scripts\play-base.ps1 -Exe ... -Dlss off            the title's own upscaling, no DLSS
#   .\scripts\play-base.ps1 -Exe ... -Dlss balanced -FrameGen
#   .\scripts\play-base.ps1 -Exe ... -ModelS             model S profile (1280x720 inside, faster, softer)
#   .\scripts\play-base.ps1 -Exe ... -Build diag          diagnostics build (slower; captures, timelines)
#   .\scripts\play-base.ps1 -Exe ... -More @{VIbe_AMBIENT_SPECULAR='0'}   add or override switches
#
# In the game, F1 opens a settings menu (arrow keys pick and change, Enter does it). What it saves goes to
# VIbe-settings.txt in the repository's folder and is applied here at every start, over the options above;
# delete that file to go back to them.
#
# Build first (README). Run from a normal window, not as administrator. Each run writes a log to
# %LOCALAPPDATA%\VIbe\logs. Every VIbe_... switch is described in a comment where the code reads it.
param(
    [Parameter(Mandatory)][string]$Exe,
    [ValidateSet('diag', 'release')][string]$Build = 'release',
    [switch]$ModelS,
    # 1440: output and scene 2560x1440 (model X, the image is patched); 1080to1440: scene 1920x1080 upscaled by
    # the title; 4k: the stock model X output (3840x2160).
    [ValidateSet('1440', '1080to1440', '4k')][string]$Res = '1440',
    # DLSS Super Resolution in place of the title's upscaling; needs NVIDIA Streamline (README).
    [ValidateSet('off', 'dlaa', 'quality', 'balanced', 'performance')][string]$Dlss = 'quality',
    # DLSS Frame Generation (RTX 40 or later, hardware-accelerated GPU scheduling on); needs DLSS.
    [switch]$FrameGen,
    # Frames shown for each one rendered with -FrameGen: 2 to 6 (more than 2 needs an RTX 50; the layer asks the
    # driver how many this card does and gives no more).
    [ValidateRange(2, 6)][int]$FrameGenX = 2,
    # Frame generation is made ready at every start with Streamline, on or off, so that the F1 menu switches it
    # and changes its amount while playing. -NoFrameGenReady: only with -FrameGen, as before.
    [switch]$NoFrameGenReady,
    # Frames begin every 1/Fps s whatever the title asks (it asks 1/30). 1000, the default: no cap, a frame
    # begins as soon as the last is done. 30: the title's own rate.
    [ValidateRange(1, 1000)][int]$Fps = 1000,
    [hashtable]$More = @{}
)
$repo = Split-Path $PSScriptRoot -Parent
# What the F1 menu saved: its own choices (VIbe_MENU_...) stand in for this script's options, and its
# switches go over the settings below. An empty value unsets a switch.
$menuFile = Join-Path $repo 'VIbe-settings.txt'
$menu = [ordered]@{}
if (Test-Path -LiteralPath $menuFile) {
    foreach ($line in Get-Content -LiteralPath $menuFile) {
        if ($line -match '^\s*(VIbe_[A-Z0-9_]+)\s*=(.*)$') { $menu[$Matches[1]] = $Matches[2].Trim() }
    }
}
$fpsWanted = $Fps
if ($menu.Contains('VIbe_MENU_CONSOLE')) { $ModelS = $menu['VIbe_MENU_CONSOLE'] -eq 'model-s' }
if ($menu['VIbe_MENU_RES'] -in '1440', '1080to1440', '4k') { $Res = $menu['VIbe_MENU_RES'] }
if ($menu['VIbe_MENU_DLSS'] -in 'off', 'dlaa', 'quality', 'balanced', 'performance') { $Dlss = $menu['VIbe_MENU_DLSS'] }
$timesWanted = $FrameGenX
if ($menu.Contains('VIbe_MENU_FRAMEGEN')) {
    # 0: off; 2 to 6: that many frames shown for each one rendered (1, from an older file: 2).
    $FrameGen = $menu['VIbe_MENU_FRAMEGEN'] -match '^[1-6]$'
    if ($menu['VIbe_MENU_FRAMEGEN'] -match '^[2-6]$') { $timesWanted = [int]$menu['VIbe_MENU_FRAMEGEN'] }
}
if ($menu['VIbe_MENU_FPS'] -match '^\d+$' -and [int]$menu['VIbe_MENU_FPS'] -ge 1 -and [int]$menu['VIbe_MENU_FPS'] -le 1000) { $fpsWanted = [int]$menu['VIbe_MENU_FPS'] }
$settings = @{
    # Submission and copy machinery
    VIbe_THIN = '1'; VIbe_JOIN_PARTS = '16'; VIbe_RELAY = '2'; VIbe_RELAY_COPY = '1'; VIbe_WIDE_BACK = '1'
    VIbe_CARD_REHASH_RUNS = '1'; VIbe_JOIN_COPIES = '1'; VIbe_CARD_STEPS = '2'; VIbe_CARD_AWAKE = '1'
    VIbe_CARD_BUFFERS_MIN_KB = '64'; VIbe_INDIRECT_WINDOW = '1'; VIbe_INDIRECT_BATCH = '2'
    VIbe_UPLOAD_AHEAD = '1'; VIbe_SHOW_AFTER = '1'; VIbe_MAP_THREADS = '1'
    # Shader writes into big write-combined copies stay on the card (-5 ms a frame)
    VIbe_WC_NO_BACK = '1'; VIbe_WC_NO_BACK_MIN_KB = '1024'
    # The title's page-mapping copies kept without Windows views (no cutscene freezes at scene cuts)
    VIbe_SOFT_VIEWS = 'copies'
    # Textures: pool with no blocks made ahead, 16 ms a pass (three times that with 1,024 or more due:
    # 1.8 frames late against 6.5, the night of 7 December), levels not on demand (sharp)
    VIbe_TEXTURE_POOL = '1'; VIbe_RIPE_BLOCKS = '0'; VIbe_TEXTURE_NO_WAIT = '1'; VIbe_TEXTURE_CATCHUP = '1'
    VIbe_TEXTURE_STAGE_MS = '16'; VIbe_LEVELS_ON_DEMAND = '0'
    VIbe_PRELUDE_UPLOADS = '1'; VIbe_SHOW_NEW_LATER = '1'; VIbe_POOL_SMALL = '0'; VIbe_TABLED_REREAD = '1'
    VIbe_QUEUE_HOST_TEXTURES = '0'
    # Windows of title memory: the tiles of heaps half full or less are moved and those heaps freed, so the
    # heaps give back the room of their busiest minute (the card no longer runs out of room for textures)
    VIbe_SPARSE_COMPACT = '1'
    # Descriptor heaps' records
    VIbe_HEAP_SYNC_FIRST = '1'; VIbe_SYNC_IN_PLACE = '1'; VIbe_SPANS_QUICK = '1'; VIbe_SYNC_FINE = '1'
    VIbe_HEAP_SYNC_AT_SUBMIT = '1'
    # The card's work per draw: a texture only read stays in the read state it is in, draw constants
    # the list already holds are not sent again, and the guards of written title views are asked on one
    # thread before refreshes go to several (heavy scenes 7.9 -> 8.6 fps with these, 9 December; on in
    # every run since without a fault; from the launcher's test switches, 11 December)
    VIbe_KEEP_READ_STATES = '1'; VIbe_SAME_USER_DATA = '1'; VIbe_GUARD_FIRST = '1'
    # A table that finds its slots full waits up to 10 ms a frame for slots given back, not dropping
    # the draw (with the title's rays: 8.0 fps against 5.8, 22 times fewer draws dropped)
    VIbe_TABLE_WAIT = '10'
    # An estimate of indirect light and of reflections, first for light without the title's ray tracing
    VIbe_AMBIENT = '0.8'; VIbe_AMBIENT_AIR = '1.5'; VIbe_AMBIENT_SPECULAR = '1'
    # The title's own ray tracing, its walks answered by the PC's ray queries, with the estimate above beside
    # it as run (the baseline of 8 December 2026 in docs\findings.md)
    VIbe_ACTIVATE_RAYS = '1'; VIbe_RT_NATIVE = '1'; VIbe_RT_RESOLVE = '1'
    # Pixel programs keep the console's early depth test
    VIbe_EARLY_DEPTH = '1'
    # Left out: the decal heap's defragmentation (5.6 ms of GPU a frame) and the heat-haze pass (smeared blocks)
    VIbe_LEAVE_OUT = '02384a60fda6f2d0,731a39171b568298'
    # Pipelines the title makes are written down, so `VIbe warm` can make them ahead
    VIbe_PIPELINE_BOOK = '1'
    # The title's own Graphics tab in its settings menu, which the console build hides (11 December)
    VIbe_TITLE_MENU = '1'
    # The warm-up also makes the pipelines earlier runs drew with (none left to make 10 s into a run)
    VIbe_WARM_PIPELINES = '1'
}
if (-not $ModelS) {
    if ($Res -eq '1440') { $settings.VIbe_NATIVE_1440P = '1' }
    elseif ($Res -eq '1080to1440') { $settings.VIbe_RENDER_1080P = '1' }
}
if ($Dlss -ne 'off') {
    # NVIDIA's files: where VIbe_STREAMLINE_DIR says, else where Get-NVIDIA-DLSS.cmd puts them.
    $sl = if ($env:VIbe_STREAMLINE_DIR) { $env:VIbe_STREAMLINE_DIR } else { Join-Path $repo 'nvidia-sdk\Streamline\bin\x64' }
    if (Test-Path (Join-Path $sl 'sl.interposer.dll')) {
        $settings.VIbe_DLSS = '1'; $settings.VIbe_DLSS_MODE = $Dlss; $settings.VIbe_STREAMLINE_DIR = $sl
        if ($FrameGen) { $settings.VIbe_FRAMEGEN = '1'; $settings.VIbe_FRAMEGEN_X = [string]$timesWanted }
        elseif (-not $NoFrameGenReady) { $settings.VIbe_FRAMEGEN = '1'; $settings.VIbe_FRAMEGEN_X = '0' }   # ready, off
        # Frame generation takes 1.5 to 2 GB of the card's memory, which the layer otherwise fills with textures up
        # to nine tenths of its budget (on a 12 GB card it then ran out: no generated frames). On from the start, it
        # is left a fifth of the budget; ready but off, a little less is held back. The layer holds it back only on a
        # card that runs frame generation (an RTX 3060 does not, and keeps the room for textures).
        if ($settings.VIbe_FRAMEGEN -eq '1') { $settings.VIbe_FRAMEGEN_ROOM_PERCENT = if ($FrameGen) { '80' } else { '86' } }
    } else {
        Write-Host "No NVIDIA files in ${sl}: running without DLSS and frame generation. Get-NVIDIA-DLSS.cmd in the"
        Write-Host "repository folder fetches them from NVIDIA once (about 70 MB); VIbe_STREAMLINE_DIR names another folder."
    }
}
if ($fpsWanted -gt 0) { $settings.VIbe_FRAME_INTERVAL_US = [string][int][math]::Round(1000000 / $fpsWanted) }
foreach ($k in $menu.Keys) {
    if ($k -like 'VIbe_MENU_*') { continue }
    if ($menu[$k]) { $settings[$k] = $menu[$k] } else { $settings.Remove($k) }
}
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }
$console = if ($ModelS) { 'model-s' } else { 'model-x' }
# For the menu: what it shows as the current choices, where it saves, and how it starts the game again
# (-More is not carried over a restart from the menu).
$settings.VIbe_MENU_CONSOLE = $console
$settings.VIbe_MENU_RES = $Res
$settings.VIbe_MENU_DLSS = if ($settings.VIbe_DLSS -eq '1') { $Dlss } else { 'off' }
$settings.VIbe_MENU_FRAMEGEN = if ($settings.VIbe_FRAMEGEN -eq '1') { [string]$settings.VIbe_FRAMEGEN_X } else { '0' }
$settings.VIbe_MENU_FPS = [string]$fpsWanted
$settings.VIbe_MENU_FILE = $menuFile
$settings.VIbe_MENU_PLAY = $MyInvocation.MyCommand.Path
$settings.VIbe_MENU_ARGS = "-Exe '$($Exe -replace "'", "''")' -Build $Build$(if ($NoFrameGenReady) { ' -NoFrameGenReady' })"

$VIbe = Join-Path $repo "target\$Build\VIbe.exe"
if (-not (Test-Path $VIbe)) {
    # Not built yet: built here, once.
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Write-Host "No $VIbe, and no cargo to build it with: install Rust (README), then start this again."; return }
    Write-Host 'Building the layer (a few minutes the first time) ...'
    Push-Location $repo
    try {
        if ($Build -eq 'diag') { cargo build --locked --profile diag -p VIbe --features diagnostics }
        else { cargo build --release --locked -p VIbe }
    } finally { Pop-Location }
    if (-not (Test-Path $VIbe)) { Write-Host "The build did not make $VIbe."; return }
}
if (-not (Test-Path -LiteralPath $Exe)) { Write-Host "No $Exe."; return }
# Switches left over in this window are cleared; path settings stay (VIbe.toml gives them otherwise).
$paths = 'VIbe_CONFIG', 'VIbe_GAME_DIR', 'VIbe_CACHE_DIR', 'VIbe_DATA_DIR', 'VIbe_STREAMLINE_DIR'
Get-ChildItem Env:VIbe_* -ErrorAction SilentlyContinue | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }

$logs = Join-Path $env:LOCALAPPDATA 'VIbe\logs'; New-Item -ItemType Directory -Force $logs | Out-Null
$log = Join-Path $logs ('the base-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date))
$writer = [IO.StreamWriter]::new($log, $false, [Text.UTF8Encoding]::new($false)); $writer.AutoFlush = $true
$writer.WriteLine("# console=$console build=$Build switches: " + (($settings.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ' '))
Write-Host "Log: $log"
Push-Location $repo   # VIbe.toml is read from here
try { & $VIbe run $Exe --console $console --execute 2>&1 | ForEach-Object { $line = "$_"; $writer.WriteLine($line); $line } }
finally { Pop-Location; $writer.Dispose() }
