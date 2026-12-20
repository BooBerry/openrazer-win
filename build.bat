@echo off
rem Builds the daemon, the Chroma DLLs, Studio and the installer: see build.ps1.
rem Options pass through, e.g.  build.bat -SkipDaemon
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
set code=%errorlevel%
rem Keep the window open when started by double-click, so the result can be read.
echo %cmdcmdline% | find /i "%~0" >nul && pause
exit /b %code%
