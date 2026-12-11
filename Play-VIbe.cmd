@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" if /i not "%~1"=="pareto-residency" (
  echo Usage: Play-VIbe.cmd pareto-residency 1>&2
  exit /b 2
)
if not exist "%VIbe_GAME_EXE%" (
  echo Set VIbe_GAME_EXE to the title's executable in your own dump folder. 1>&2
  exit /b 2
)
set "runner=%~dp0VIbe-3d-rtx-pareto-residency.exe"
if not exist "%runner%" set "runner=%~dp0target\release\VIbe.exe"
if not exist "%runner%" (
  echo Extract the Windows release or run cargo build --release --locked -p VIbe. 1>&2
  exit /b 2
)
if not defined VIbe_AMBIENT_AIR set "VIbe_AMBIENT_AIR=1.5"
if not defined VIbe_CACHE_DIR set "VIbe_CACHE_DIR=%LOCALAPPDATA%\VIbe\cache-pareto"
if not defined VIbe_TEXTURE_NO_WAIT set "VIbe_TEXTURE_NO_WAIT=1"
if not defined VIbe_RELAY set "VIbe_RELAY=2"
if not defined VIbe_WIDE_BACK set "VIbe_WIDE_BACK=1"
if not defined VIbe_CARD_REHASH_RUNS set "VIbe_CARD_REHASH_RUNS=1"
if not defined VIbe_JOIN_COPIES set "VIbe_JOIN_COPIES=1"
if not defined VIbe_INDIRECT_WINDOW set "VIbe_INDIRECT_WINDOW=1"
if not defined VIbe_RELAY_COPY set "VIbe_RELAY_COPY=1"
if not defined VIbe_CARD_STEPS set "VIbe_CARD_STEPS=2"
if not defined VIbe_INDIRECT_BATCH set "VIbe_INDIRECT_BATCH=2"
if not defined VIbe_MAP_THREADS set "VIbe_MAP_THREADS=1"
if not defined VIbe_CARD_AWAKE set "VIbe_CARD_AWAKE=1"
if not defined VIbe_SHOW_AFTER set "VIbe_SHOW_AFTER=1"
if not defined VIbe_AMBIENT set "VIbe_AMBIENT=0.8"
if not defined VIbe_THIN set "VIbe_THIN=1"
if not defined VIbe_JOIN_PARTS set "VIbe_JOIN_PARTS=8"
if not defined VIbe_UPLOAD_AHEAD set "VIbe_UPLOAD_AHEAD=1"
if not defined VIbe_LEVELS_ON_DEMAND set "VIbe_LEVELS_ON_DEMAND=1"
if not defined VIbe_CARD_BUFFERS_MIN_KB set "VIbe_CARD_BUFFERS_MIN_KB=64"
if not defined VIbe_LOG if not defined RUST_LOG set "VIbe_LOG=warn"
"%runner%" run "%VIbe_GAME_EXE%" --console model-s --execute
exit /b %errorlevel%
