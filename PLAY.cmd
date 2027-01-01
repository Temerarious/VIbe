@echo off
rem The one file to start. The first time it makes what the game needs, out of your own copy of the game and on this PC: its PC program
rem (bin\VIbe.exe) and its graphics programs (bin\render.pack). From Microsoft and NVIDIA themselves, after asking, it fetches the files of theirs.
rem Then it starts the game. When all of that is there already, it only starts the game.
rem Every time it asks which settings the game is to have: those for the Series X, or the lighter ones for the Series S; and with NVIDIA's files
rem whether Ray Reconstruction is to be on, and which of NVIDIA's models ("presets") makes the picture.
rem   PLAY.cmd                          makes what is missing, and plays
rem   PLAY.cmd setup                    asks all questions again (another folder of the game, NVIDIA's files after all), and plays
rem   PLAY.cmd "<folder of the game>"   the same for this folder
rem Closed half way, it goes on from there the next time. SHADER_THREADS=<n> sets how many programs it makes at a time.
setlocal
title VIbe-2.0 (test version)
rem What has to be made anew when a newer download of the port is unpacked over this one: then this number is another.
set "RELEASE=6"
set "HERE=%~dp0"
set "BIN=%HERE%bin"
set "MAKER=%HERE%bin\shadermaker.exe"
rem The program keeps nothing of the game inside the source tree, so from there the saves, the cache and the log go to a folder of their own.
set "KEEP=%HERE%"
if exist "%HERE%.VIbe-root" set "KEEP=%LOCALAPPDATA%\VIbe-2.0\"
set "GAME="
set "MADE="
set "FETCH="
set "RAYS="
set "SR="
set "RR="
if exist "%HERE%game-dir.txt" set /p GAME=<"%HERE%game-dir.txt"
if exist "%BIN%\made.txt" set /p MADE=<"%BIN%\made.txt"
if not "%~1"=="" goto make
if not "%MADE%"=="%RELEASE%" goto make
if not defined GAME goto make
if not exist "%GAME%\game_*_master.exe" goto make
if not exist "%BIN%\VIbe.exe" goto make
if not exist "%BIN%\render.pack" goto make
"%MAKER%" has "%BIN%" direct3d
if not "%errorlevel%"=="0" goto make
call :console
call :rays
call :preset
goto play

:make
if not exist "%MAKER%" goto nomaker
if not exist "%BIN%\VIbe-maker.exe" goto nomaker
if not exist "%BIN%\VIbe_runtime.dll" goto nomaker
for %%f in (vcruntime140.dll vcruntime140_1.dll msvcp140.dll) do if not exist "%SystemRoot%\System32\%%f" goto noruntime
echo Getting the game ready. This happens once: about ten minutes here, then the game says what else is to be prepared.
echo.
if "%~1"=="" goto known
if /i "%~1"=="setup" goto ask
set "GAME=%~1"
goto have
:known
rem (The folder of the last time is still right: no question.)
if defined GAME if exist "%GAME%\game_*_master.exe" goto have
:ask
if defined GAME echo Your game was in "%GAME%". Press Enter if it still is.
set /p "GAME=Folder of your game: "
if not defined GAME goto nogame
:have
set "GAME=%GAME:"=%"
if not defined GAME goto nogame
if "%GAME:~-1%"=="\" set "GAME=%GAME:~0,-1%"
if not exist "%GAME%\game_*_master.exe" goto nogame
if not exist "%GAME%\shaders.*" goto noshaders

rem All questions come before the work.
call :console

rem What is missing of other makers' files.
set "FETCH="
"%MAKER%" has "%BIN%" direct3d
if not "%errorlevel%"=="0" set "FETCH=direct3d"
"%MAKER%" has "%BIN%" nvidia
if "%errorlevel%"=="0" goto asked
echo.
echo DLSS, Ray Reconstruction, frame generation and Reflex work on NVIDIA RTX cards only. Their files are a download of 263 MB from NVIDIA.
call :yesno "Do you have an RTX card and want them (y or n, then Enter)? "
if "%YES%"=="1" set "FETCH=%FETCH% nvidia"
:asked
if not defined FETCH goto rayed
echo.
echo These files are not part of the port. They come from their makers, and their makers' licences count for them:
echo   Microsoft  https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2/License
echo   NVIDIA     https://github.com/NVIDIA-RTX/Streamline/blob/main/license.txt
echo              https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt
echo The licences are put beside the files too.
call :yesno "Do you accept them, and shall I fetch the files (y or n, then Enter)? "
if not "%YES%"=="1" goto notaken
:rayed
call :rays
call :preset
if not defined FETCH goto program
echo.
echo Files of Microsoft and NVIDIA
"%MAKER%" fetch "%BIN%" %FETCH%
if not "%errorlevel%"=="0" goto failed

:program
echo.
echo The game's PC program
for %%f in ("%GAME%\game_*_master.exe") do "%BIN%\VIbe-maker.exe" pc-program "%%f" "%BIN%\VIbe.exe" "d137"
if not "%errorlevel%"=="0" goto failed

echo.
echo The graphics programs
set "THREADS="
if defined SHADER_THREADS set "THREADS=--threads %SHADER_THREADS%"
"%MAKER%" make "%GAME%" "%BIN%\render.pack" --cache "%KEEP%cache" %THREADS%
if not "%errorlevel%"=="0" goto failed

rem (Not with echo: a folder's name may have an ampersand in it, and echo would end there. Between quotes it is only a name.)
<nul >"%HERE%game-dir.txt" set /p "=%GAME%"
>>"%HERE%game-dir.txt" echo.
>"%BIN%\made.txt" echo %RELEASE%
echo.
echo All is there. The game starts now.
echo The first time, it opens once to find out what it needs: go through its menu and start the story. It closes by itself when the world begins
echo to load. Then a window shows how everything is prepared, and behind that the game opens to be played.
echo.

:play
rem Each of the two has its own settings (F10 and the game's own) and its own saves: "data" is the Series X, "data-series-s" the Series S. What is in one
rem never changes the other. The cache is the same for both. (The number is the game's.)
set "HAS=data"
set "OTHER=data-series-s"
if "%SMALL%"=="1" set "HAS=data-series-s"
if "%SMALL%"=="1" set "OTHER=data"
set "MINE=%KEEP%%HAS%\7952987A"
set "THEIRS=%KEEP%%OTHER%\7952987A"
rem While the game runs, nobody else can delete the file "playing" of its folder.
if exist "%THEIRS%\playing" del "%THEIRS%\playing" >nul 2>nul
if exist "%THEIRS%\playing" goto running
if not exist "%MINE%" mkdir "%MINE%"
if not exist "%THEIRS%" mkdir "%THEIRS%"
rem The first time with one of the two, it gets a copy of the other one's saves. (Under another name until all of them are there: then half a copy is
rem never taken for a whole one.)
dir /s /b /a-d "%MINE%\saves" >nul 2>nul && goto saved
dir /s /b /a-d "%THEIRS%\saves" >nul 2>nul || goto saved
echo Copying your saves. The ones of the other console's settings stay as they are.
"%SystemRoot%\System32\robocopy.exe" "%THEIRS%\saves" "%MINE%\saves.new" /MIR /R:2 /W:1 /NP /NFL /NDL /NJH /NJS >nul
if errorlevel 8 goto nocopy
rem (There is no file in it, see above.)
if exist "%MINE%\saves" rd /s /q "%MINE%\saves"
ren "%MINE%\saves.new" saves
if not exist "%MINE%\saves" goto nocopy
:saved
rem (1920x1080 is the Series S's own size. F10 has the others.)
if not "%SMALL%"=="1" goto set
if exist "%MINE%\settings.ini" goto set
>"%MINE%\settings.ini" echo ; The settings with the Series S. F10 in the game changes them.
>>"%MINE%\settings.ini" echo [picture]
>>"%MINE%\settings.ini" echo resolution = 1920x1080
:set
for /f "delims==" %%v in ('set VIbe_ 2^>nul') do set "%%v="
set "VIbe_GAME_DIR=%GAME%"
if "%SMALL%"=="1" set "VIbe_CONSOLE=series-s"
set "VIbe_DATA_DIR=%KEEP%%HAS%"
set "VIbe_CACHE_DIR=%KEEP%cache"
set "VIbe_DSTORAGE_CACHE_GB=15"
rem (Only from CARD-TIMES.cmd: the card's own time for each program, in every third stretch of 300 frames.)
if defined CARD_TIMES set "VIbe_PC_RENDER_TIMES=%CARD_TIMES%"
if defined CARD_TIMES set "VIbe_PC_RENDER_TIMES_NAMED=60"
rem (To try the lighting recorded by two threads: LIGHTING=1, or turns for both ways by turns of ten seconds. docs/PC_SYSTEM.md has more.)
if defined LIGHTING set "VIbe_PC_JOB_HALVES=%LIGHTING%"
rem With NVIDIA's files there DLSS is on. F10 has the rest: the resolution, DLSS on or off and its mode, frame generation, Reflex, the frame rate and more.
if exist "%BIN%\dlss\nvngx_dlss.dll" set "VIbe_PC_DLSS=1"
if exist "%BIN%\streamline\sl.interposer.dll" set "VIbe_PC_STREAMLINE=1"
rem The INT8 package makes DLSS and Ray Reconstruction quicker on GeForce RTX 20 and 30. (int8.txt has another mode, or off.)
set "INT8=m-perf"
if exist "%HERE%int8.txt" set /p INT8=<"%HERE%int8.txt"
if exist "%BIN%\dlss-int8\dlssg_sm86.dll" set "VIbe_DLSS_INT8=%INT8%"
if defined RAYS if exist "%BIN%\dlss\nvngx_dlssd.dll" set "VIbe_RR=%RAYS%"
if defined SR if not "%SR%"=="a" set "VIbe_DLSS_PRESET=%SR%"
if defined RR if not "%RR%"=="a" set "VIbe_DLSS_RR_PRESET=%RR%"
if not exist "%KEEP%cache" mkdir "%KEEP%cache"
if not exist "%KEEP%logs" mkdir "%KEEP%logs"
rem (The log of the time before stays: after a crash one may start the game again before anybody has read it.)
if exist "%KEEP%logs\play.log" move /y "%KEEP%logs\play.log" "%KEEP%logs\play-before.log" >nul
echo Settings of the %CONSOLE%. Saves, cache and log: "%KEEP%"
if defined VIbe_RR echo Ray Reconstruction: %VIbe_RR%
if "%VIbe_RR%"=="on" echo Its preset: %RR%  (a: automatic)
if not "%VIbe_RR%"=="on" if defined VIbe_PC_DLSS echo DLSS preset: %SR%  (a: automatic)
echo The game's window comes up by itself.
cd /d "%HERE%"
rem (9: this window has the other folder's file "playing" meanwhile, so that the game does not open a second time with the other settings.)
9>"%THEIRS%\playing" "%BIN%\VIbe.exe" -skipToIIS > "%KEEP%logs\play.log" 2>&1
set "CODE=%errorlevel%"
del "%THEIRS%\playing" >nul 2>nul
if "%CODE%"=="0" exit /b 0
echo The game ended with code %CODE%. What it said is in "%KEEP%logs\play.log"
pause
exit /b %CODE%

:running
echo The game runs already. Close it first, then start this file again.
goto end
:nocopy
echo Your saves could not be copied, so the game was not started. Nothing was lost: they are in "%THEIRS%\saves". Is the disk full?
goto end
:nogame
echo The program of the game is not in that folder.
goto end
:noshaders
echo Its graphics programs are not in that folder: the game is not whole.
goto end
:nomaker
echo Files of the port are missing in the folder bin: unpack the whole download again.
goto end
:noruntime
echo Microsoft's Visual C++ runtime is missing on this PC, and the game needs it. Get it from Microsoft, install it, and start PLAY.cmd again:
echo   https://aka.ms/vs/17/release/vc_redist.x64.exe
goto end
:notaken
echo Nothing was fetched and nothing was made. Without Microsoft's files the game cannot start.
goto end
:failed
echo.
echo It did not get done. What it said last is above. PLAY.cmd goes on from there when you start it again.
:end
pause
exit /b 1

rem Which console's settings. Enter takes those of the last time; the first time, the Series X. (console.txt has one letter.)
:console
set "LAST="
if exist "%KEEP%console.txt" set /p LAST=<"%KEEP%console.txt"
if not "%LAST%"=="s" set "LAST=x"
set "LASTNAME=Series X"
if "%LAST%"=="s" set "LASTNAME=Series S"
echo.
echo Which settings shall the game have?
echo   x   Series X: the full picture
echo   s   Series S: lighter, for weaker graphics cards. New here and not much tried yet.
set "SMALL="
for /l %%i in (1,1,20) do if not defined SMALL call :whichone
if not defined SMALL set "SMALL=0"
set "CONSOLE=Series X"
set "LAST=x"
if "%SMALL%"=="1" set "CONSOLE=Series S"
if "%SMALL%"=="1" set "LAST=s"
>"%KEEP%console.txt" echo %LAST%
exit /b 0
:whichone
set "ANSWER="
set /p "ANSWER=x or s, then Enter (only Enter: %LASTNAME%): "
if not defined ANSWER set "ANSWER=%LAST%"
set "ANSWER=%ANSWER:"=%"
if /i "%ANSWER%"=="x" set "SMALL=0"
if /i "%ANSWER%"=="s" set "SMALL=1"
exit /b 0

rem Whether Ray Reconstruction is on. Enter takes the answer of the last time; the first time, off. Asked only if NVIDIA's file for it is there or
rem about to be fetched. (It has to be known before the game starts. rays.txt has one letter: echo with "on" or "off" would write nothing.)
:rays
set "RAYS="
if exist "%BIN%\dlss\nvngx_dlssd.dll" goto askrays
echo "%FETCH%"| "%SystemRoot%\System32\find.exe" "nvidia" >nul || exit /b 0
:askrays
set "LAST="
if exist "%KEEP%rays.txt" set /p LAST=<"%KEEP%rays.txt"
if not "%LAST%"=="y" set "LAST=n"
set "LASTNAME=off"
if "%LAST%"=="y" set "LASTNAME=on"
echo.
echo NVIDIA's Ray Reconstruction: cleaner reflections, shadows and light, for some speed. It works only while DLSS is on (F10).
echo   y   on. New here and not much tried yet: if something looks wrong, start again without it.
echo   n   off
for /l %%i in (1,1,20) do if not defined RAYS call :whichrays
if not defined RAYS set "RAYS=off"
set "LAST=n"
if "%RAYS%"=="on" set "LAST=y"
>"%KEEP%rays.txt" echo %LAST%
exit /b 0
:whichrays
set "ANSWER="
set /p "ANSWER=y or n, then Enter (only Enter: %LASTNAME%): "
if not defined ANSWER set "RAYS=%LASTNAME%"
if not defined ANSWER exit /b 0
set "ANSWER=%ANSWER:"=%"
if /i "%ANSWER%"=="y" set "RAYS=on"
if /i "%ANSWER%"=="yes" set "RAYS=on"
if /i "%ANSWER%"=="on" set "RAYS=on"
if /i "%ANSWER%"=="n" set "RAYS=off"
if /i "%ANSWER%"=="no" set "RAYS=off"
if /i "%ANSWER%"=="off" set "RAYS=off"
exit /b 0

rem Which of NVIDIA's models makes the picture: Ray Reconstruction's if that is on, else DLSS's. Enter takes the one of the last time; the first time, a.
rem (dlss-preset.txt and rr-preset.txt have one letter each. The other one's choice counts too: DLSS makes the menus' pictures with Ray Reconstruction on.)
:preset
call :kept SR dlss-preset.txt "a j k l m"
call :kept RR rr-preset.txt "a d e f"
if not defined RAYS if not exist "%BIN%\dlss\nvngx_dlss.dll" exit /b 0
set "PICKED="
if "%RAYS%"=="on" goto rrpreset
echo.
echo DLSS preset (NVIDIA's model that makes the picture):
echo   a   automatic: K from Balanced up, M for Performance and Ultra Performance; with the INT8 package M below DLAA
echo   j   k   l   m   always this one. J and K are the earlier ones, L and M the newer ones. L is made for the smallest pictures.
for /l %%i in (1,1,20) do if not defined PICKED call :whichpreset %SR% "a j k l m"
if defined PICKED set "SR=%PICKED%"
>"%KEEP%dlss-preset.txt" echo %SR%
exit /b 0
:rrpreset
echo.
echo Ray Reconstruction preset (NVIDIA's model that makes the picture):
echo   a   automatic: F
echo   d   e   f   always this one
for /l %%i in (1,1,20) do if not defined PICKED call :whichpreset %RR% "a d e f"
if defined PICKED set "RR=%PICKED%"
>"%KEEP%rr-preset.txt" echo %RR%
exit /b 0
:kept
set "LAST="
if exist "%KEEP%%~2" set /p LAST=<"%KEEP%%~2"
set "%~1=a"
for %%l in (%~3) do if "%LAST%"=="%%l" set "%~1=%%l"
exit /b 0
:whichpreset
set "ANSWER="
set /p "ANSWER=The letter, then Enter (only Enter: %1): "
if not defined ANSWER set "ANSWER=%1"
set "ANSWER=%ANSWER:"=%"
for %%l in (%~2) do if /i "%ANSWER%"=="%%l" set "PICKED=%%l"
exit /b 0

rem (Not with choice: that one beeps at every other key.)
:yesno
set "YES="
for /l %%i in (1,1,20) do if not defined YES call :asks %1
exit /b 0
:asks
set "ANSWER="
set /p "ANSWER=%~1"
if not defined ANSWER exit /b 0
set "ANSWER=%ANSWER:"=%"
if /i "%ANSWER%"=="y" set "YES=1"
if /i "%ANSWER%"=="yes" set "YES=1"
if /i "%ANSWER%"=="n" set "YES=0"
if /i "%ANSWER%"=="no" set "YES=0"
exit /b 0
