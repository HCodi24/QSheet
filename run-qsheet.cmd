@echo off
cd /d "%~dp0"
rem First run on a fresh clone: fetch the UI packages.
if not exist ui\node_modules\.bin\tauri.cmd call npm install --prefix ui
ui\node_modules\.bin\tauri.cmd dev
if errorlevel 1 pause
