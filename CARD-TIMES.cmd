@echo off
rem Starts the game as PLAY.cmd does, and has the graphics card time each of its programs meanwhile. Changes no settings.
rem The card's temperature, speed and fan go to logs\card.csv.
setlocal
set "CARD_TIMES=2/3"
set "CARDLOG=%~dp0logs\card.csv"
set "CARDON=%~dp0logs\card-log.on"
if not exist "%~dp0logs" mkdir "%~dp0logs"
if exist "%CARDLOG%" move /y "%CARDLOG%" "%~dp0logs\card-before.csv" >nul
>"%CARDON%" echo logging
start "" /b powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0card-log.ps1" -Marker "%CARDON%" -Out "%CARDLOG%"
call "%~dp0PLAY.cmd" %*
set "CODE=%errorlevel%"
del "%CARDON%" >nul 2>nul
exit /b %CODE%
