# Builds the programs and the launcher without this PC's folders in them (neither the user's name nor where the source lies), and puts the
# release together in `dist`: the folder, its zip and checksums, and with NSIS on this PC VIbe-Setup.exe too.
#   powershell -ExecutionPolicy Bypass -File build-release.ps1 [<folder for what is built>]
param([string]$Target = (Join-Path $PSScriptRoot 'target'))
$version = (Get-Content -Raw (Join-Path $PSScriptRoot 'launcher\package.json') | ConvertFrom-Json).version
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
# (The last one that fits counts.)
$flags = @("--remap-path-prefix=$env:USERPROFILE=/home", "--remap-path-prefix=$rustup=/rustup", "--remap-path-prefix=$cargo=/cargo",
    "--remap-path-prefix=$Target=/target", "--remap-path-prefix=$PSScriptRoot=/src", '-Clink-arg=/PDBALTPATH:%_PDB%')
# (The titles themselves need a processor with AVX2. The launcher does not, so that it can say so.)
$env:CARGO_ENCODED_RUSTFLAGS = ($flags + '-Ctarget-cpu=x86-64-v3') -join [char]0x1f
$env:CARGO_TARGET_DIR = $Target
# What C and C++ sources say of their own places.
$env:CL = "/d1trimfile:$cargo\ /d1trimfile:$PSScriptRoot\"
Push-Location $PSScriptRoot
try { cargo build --release --locked --offline -j6 -p VIbe-runtime -p VIbe-shadermaker; $code = $LASTEXITCODE } finally { Pop-Location }
if ($code) { exit $code }

# The Translation method's program is a workspace of its own.
$env:CARGO_TARGET_DIR = Join-Path $Target 'translation'
Push-Location (Join-Path $PSScriptRoot 'translation')
try { cargo build --release --locked --offline -j6 -p VIbe; $code = $LASTEXITCODE } finally { Pop-Location }
if ($code) { exit $code }

# The launcher: its page, then its program with the page in it.
Push-Location (Join-Path $PSScriptRoot 'launcher')
try {
    if (-not (Test-Path 'node_modules')) { throw 'Packages are missing: run "pnpm install --frozen-lockfile" in the folder launcher first.' }
    node node_modules/typescript/bin/tsc --noEmit
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    node node_modules/vite/bin/vite.js build
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $env:CARGO_TARGET_DIR = Join-Path $Target 'launcher'
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
    $env:VIbe_BUILD_ID = "$version-" + (Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss')
    Push-Location src-tauri
    try { cargo build --release --locked --offline -j6; $code = $LASTEXITCODE } finally { Pop-Location }
} finally { Pop-Location }
if ($code) { exit $code }

# Only what is named here is in a release: nothing that was made from a title can get into it.
$dist = Join-Path $PSScriptRoot 'dist'
$all = Join-Path $dist 'vibe-win64'
if (Test-Path $all) { Remove-Item -Recurse -Force $all }
$base = Join-Path $all 'bases\vibe-2.0'
New-Item -ItemType Directory -Force $base | Out-Null
foreach ($name in 'VIbe-maker.exe', 'shadermaker.exe', 'VIbe_runtime.dll') { Copy-Item -ErrorAction Stop (Join-Path $Target "release\$name") $base }
$translation = Join-Path $all 'bases\translation'
New-Item -ItemType Directory -Force $translation | Out-Null
# (Its name in a release: launchers up to 2.0.1 refuse one with a VIbe.exe in it, as only a player's PC made those.)
Copy-Item -ErrorAction Stop (Join-Path $Target 'translation\release\VIbe.exe') (Join-Path $translation 'VIbe-translation.exe')
Copy-Item -ErrorAction Stop (Join-Path $Target 'release\shadermaker.exe') $translation
Copy-Item -ErrorAction Stop (Join-Path $Target 'launcher\release\VIbe-launcher.exe') $all
foreach ($name in 'LICENSE', 'LEGAL.md', 'README.md', 'CHANGELOG.md', 'THIRD-PARTY-LICENSES.txt') { Copy-Item -ErrorAction Stop (Join-Path $PSScriptRoot $name) $all }

$made = @(Join-Path $dist 'vibe-win64.zip')
if (Test-Path $made[0]) { Remove-Item $made[0] }
# (Names with forward slashes, as zips have them; Compress-Archive of Windows PowerShell writes others.)
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open($made[0], 'Create')
try {
    foreach ($file in Get-ChildItem -Recurse -File $all) {
        $name = $file.FullName.Substring($all.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $name)
    }
} finally { $zip.Dispose() }

$setup = Join-Path $dist 'VIbe-Setup.exe'
if (Test-Path $setup) { Remove-Item $setup }
$nsis = @($env:MAKENSIS, (Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'), (Join-Path $env:ProgramFiles 'NSIS\makensis.exe')) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($nsis) {
    & $nsis "/DVERSION=$version" "/DPAYLOAD=$all" "/DOUTFILE=$setup" "/DICON=$(Join-Path $PSScriptRoot 'launcher\src-tauri\icons\icon.ico')" (Join-Path $PSScriptRoot 'installer\VIbe-setup.nsi')
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $made += $setup
} else { Write-Warning 'NSIS is not on this PC: no VIbe-Setup.exe was made.' }
$sums = $made | ForEach-Object { (Get-FileHash -Algorithm SHA256 $_).Hash.ToLower() + '  ' + (Split-Path -Leaf $_) }
[IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), ($sums -join "`n") + "`n")
$sums
