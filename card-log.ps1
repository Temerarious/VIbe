# Writes the graphics card's temperature, speed and fan every two seconds to a file, for as long as the marker file is there. Changes nothing on the card.
param([string]$Marker, [string]$Out)
$ErrorActionPreference = 'Stop'
$smi = "$env:SystemRoot\System32\nvidia-smi.exe"
if (-not (Test-Path -LiteralPath $smi)) { return }
$fields = 'timestamp,temperature.gpu,fan.speed,clocks.sm,clocks.mem,power.draw,power.limit,utilization.gpu,memory.used,clocks_throttle_reasons.sw_thermal_slowdown,clocks_throttle_reasons.hw_thermal_slowdown,clocks_throttle_reasons.sw_power_cap'
$p = Start-Process -FilePath $smi -ArgumentList "--query-gpu=$fields", '--format=csv', '-l', '2' -NoNewWindow -PassThru -RedirectStandardOutput $Out
$seen = Get-Date
try {
    # (If the window that started this was closed, nobody takes the marker away: then it ends some minutes after the game.)
    while ((Test-Path -LiteralPath $Marker) -and -not $p.HasExited) {
        if (Get-Process VIbe -ErrorAction SilentlyContinue) { $seen = Get-Date }
        if (((Get-Date) - $seen).TotalMinutes -gt 5) { break }
        Start-Sleep -Seconds 2
    }
} finally { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
