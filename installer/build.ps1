# Builds dist\ThongKeThep.exe (portable) and dist\ThongKeThep_Setup.exe (installer).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root 'dist'

Push-Location $root
cargo build --release
Pop-Location
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

# IExpress mishandles spaces and non-ASCII in paths, so pack from a plain temp folder.
$stage = Join-Path $env:TEMP 'tke_pack'
New-Item -ItemType Directory -Force $stage, $dist | Out-Null
Copy-Item "$root\target\release\tool_excel.exe" "$stage\ThongKeThep.exe" -Force
Copy-Item "$PSScriptRoot\install.cmd", "$PSScriptRoot\uninstall.cmd" $stage -Force

$sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=0
HideExtractAnimation=0
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=$stage\ThongKeThep_Setup.exe
FriendlyName=Thong Ke Thep
AppLaunched=cmd /c install.cmd
PostInstallCmd=<None>
AdminQuietInstCmd=
UserQuietInstCmd=
SourceFiles=SourceFiles
[SourceFiles]
SourceFiles0=$stage\
[SourceFiles0]
ThongKeThep.exe=
install.cmd=
uninstall.cmd=
"@
Set-Content "$stage\setup.sed" $sed -Encoding ascii
Remove-Item "$stage\ThongKeThep_Setup.exe" -ErrorAction SilentlyContinue
Start-Process "$env:SystemRoot\System32\iexpress.exe" -ArgumentList '/N', '/Q', "$stage\setup.sed" -Wait
if (-not (Test-Path "$stage\ThongKeThep_Setup.exe")) { throw 'IExpress produced no installer' }

Copy-Item "$stage\ThongKeThep_Setup.exe", "$stage\ThongKeThep.exe" $dist -Force
Get-ChildItem $dist | Select-Object Name, Length
