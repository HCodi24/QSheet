@echo off
setlocal
set "DEST=%LOCALAPPDATA%\Programs\ThongKeThep"

taskkill /f /im ThongKeThep.exe >nul 2>&1 && ping -n 3 127.0.0.1 >nul
del /q "%DEST%\*.old" >nul 2>&1
del /q "%DEST%\ThongKeThep.exe" 2>nul
if exist "%DEST%\ThongKeThep.exe" (
    echo Hay dong ung dung roi go cai dat lai.
    pause
    exit /b 1
)
powershell -NoProfile -Command "foreach ($place in 'Desktop','Programs') { $link = Join-Path ([Environment]::GetFolderPath($place)) 'Thong Ke Thep.lnk'; if (Test-Path $link) { Remove-Item $link } }"
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\ThongKeThep" /f >nul 2>&1
echo Da go cai dat.
rem This script removes itself last; the folder goes only if nothing else is in it.
(del /q "%~f0" & rmdir "%DEST%") 2>nul
