@echo off
cd /d "%~dp0"
ui\node_modules\.bin\tauri.cmd dev
if errorlevel 1 pause
