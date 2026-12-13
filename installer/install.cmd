@echo off
rem Installs for the current user only, so no administrator rights are needed.
setlocal
set "DEST=%LOCALAPPDATA%\Programs\ThongKeThep"
set "KEY=HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\ThongKeThep"

if not exist "%DEST%" mkdir "%DEST%"

rem Close a running copy: ask first, then force a hung one. ping is the wait that needs no console input.
taskkill /im ThongKeThep.exe >nul 2>&1 && ping -n 3 127.0.0.1 >nul
taskkill /f /im ThongKeThep.exe >nul 2>&1 && ping -n 3 127.0.0.1 >nul
rem A process stuck while closing still locks its file, but Windows lets the file be renamed.
if exist "%DEST%\ThongKeThep.exe" ren "%DEST%\ThongKeThep.exe" "%RANDOM%.old"
del /q "%DEST%\*.old" >nul 2>&1

copy /y "%~dp0ThongKeThep.exe" "%DEST%\" >nul || goto :failed
copy /y "%~dp0uninstall.cmd" "%DEST%\" >nul || goto :failed

powershell -NoProfile -Command "$shell = New-Object -ComObject WScript.Shell; foreach ($place in 'Desktop','Programs') { $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath($place)) 'Thong Ke Thep.lnk')); $link.TargetPath = Join-Path $env:DEST 'ThongKeThep.exe'; $link.Save() }" || goto :failed

reg add "%KEY%" /v DisplayName /d "Thong Ke Thep" /f >nul
reg add "%KEY%" /v UninstallString /d "\"%DEST%\uninstall.cmd\"" /f >nul

echo.
echo Da cai dat xong. Mo bang bieu tuong "Thong Ke Thep" tren man hinh.
pause
exit /b 0

:failed
echo.
echo Cai dat that bai. Hay dong ung dung neu dang mo roi chay lai.
pause
exit /b 1
