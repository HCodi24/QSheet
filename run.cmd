@echo off
cd /d "%~dp0"
rem A running copy locks the exe and makes the build fail.
taskkill /f /im tool_excel.exe >nul 2>&1
rem A hung copy cannot be killed, but its exe can still be renamed out of the way.
del /q target\release\*.old >nul 2>&1
move target\release\tool_excel.exe target\release\%random%.old >nul 2>&1
cargo run --release
if errorlevel 1 pause
