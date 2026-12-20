@echo off
setlocal
set "pid=%~1"
set "pending=%~2"
set "target=%~3"
if "%pid%"=="" exit /b 1
if "%pending%"=="" exit /b 1
if "%target%"=="" exit /b 1
:wait
tasklist /NH /FI "PID eq %pid%" 2>nul | find "%pid%" >nul
if not errorlevel 1 (
  timeout /t 1 /nobreak >nul
  goto wait
)
:retry
move /Y "%pending%" "%target%" >nul 2>&1
if errorlevel 1 (
  timeout /t 1 /nobreak >nul
  goto retry
)
start "" "%target%"
