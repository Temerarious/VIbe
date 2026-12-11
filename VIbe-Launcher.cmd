@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0"
rem VIbe Launcher: builds the launcher (the first time takes a few minutes),
rem offers to install it as a program, and starts it. Its build log and the
rem answer to the install question are kept outside the repository.
set "ROOT=%~dp0"
set "ROOT=%ROOT:~0,-1%"
set "HOME_DIR=%LOCALAPPDATA%\VIbe\launcher"
set "LOG=%HOME_DIR%\build.txt"
set "DECLINED=%HOME_DIR%\install-declined.txt"
set "DEST=%LOCALAPPDATA%\Programs\VIbe Launcher"
set "EXE=%~dp0target\release\VIbe-launcher.exe"
if not exist "%HOME_DIR%" mkdir "%HOME_DIR%"
echo Building the VIbe Launcher...
cargo build --release --locked --manifest-path apps\VIbe-launcher\Cargo.toml --target-dir target > "%LOG%" 2>&1
if errorlevel 1 (
  echo The launcher build failed; see %LOG%
  timeout /t 15
  exit /b 1
)
if exist "%DEST%\VIbe-launcher.exe" (
  rem Installed already: brought up to date.
  call :install quiet
) else if not exist "%DECLINED%" (
  call :offer
)
start "" "%EXE%"
exit /b 0

:offer
echo.
echo The launcher can be installed as a program: a copy in %DEST%
echo with Start menu and desktop shortcuts named VIbe Launcher. It uses this
echo VIbe folder ^(%ROOT%^) and starts the newest launcher built here.
choice /c YN /m "Install it"
if errorlevel 2 (
  > "%DECLINED%" echo declined
  echo Not installed. Delete %DECLINED% to be asked again.
  exit /b 0
)
call :install
exit /b 0

:install
if not exist "%DEST%" mkdir "%DEST%"
copy /y "%EXE%" "%DEST%\VIbe-launcher.exe" >nul
> "%DEST%\VIbe-root.txt" echo %ROOT%
if /i "%~1"=="quiet" exit /b 0
rem The shortcuts take their icon from the program itself (its logo is built
rem into it), and get the paths from the environment, not from the command.
powershell -NoProfile -Command "$s = New-Object -ComObject WScript.Shell; $exe = Join-Path $env:DEST 'VIbe-launcher.exe'; foreach ($d in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) { $l = $s.CreateShortcut((Join-Path $d 'VIbe Launcher.lnk')); $l.TargetPath = $exe; $l.WorkingDirectory = $env:ROOT; $l.IconLocation = $exe + ',0'; $l.Description = 'VIbe Launcher'; $l.Save() }"
echo Installed: Start menu and desktop shortcuts named VIbe Launcher.
echo To remove it: delete %DEST% and the two shortcuts.
exit /b 0
