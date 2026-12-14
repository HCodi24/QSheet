<# :
@echo off
rem Bam dup file nay de phat hanh ban moi: tang so phien ban, commit, tao tag, day len GitHub.
set "SELF=%~f0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "Invoke-Expression (Get-Content -Raw -LiteralPath $env:SELF)"
pause
exit /b
#>
Set-Location -LiteralPath (Split-Path $env:SELF)
function Stop-Release($why) { Write-Host "DUNG: $why" -ForegroundColor Red; exit 1 }

if ((git branch --show-current) -ne 'main') { Stop-Release 'Khong o nhanh main.' }
git fetch --tags --quiet
if ($LASTEXITCODE) { Stop-Release 'Khong ket noi duoc GitHub.' }
if ([int](git rev-list --count 'HEAD..origin/main')) { Stop-Release 'GitHub co thay doi moi hon. Chay "git pull" truoc.' }

$conf = Join-Path $PWD 'src-tauri\tauri.conf.json'
$text = [IO.File]::ReadAllText($conf)
if ($text -notmatch '"version":\s*"(\d+)\.(\d+)\.(\d+)"') { Stop-Release 'Khong doc duoc version trong tauri.conf.json.' }
$version = "$($Matches[1]).$($Matches[2]).$($Matches[3])"
# A version that has no tag yet was bumped by hand or by a failed run: release it as it is.
if (git tag -l "v$version") { $version = "$($Matches[1]).$($Matches[2]).$([int]$Matches[3] + 1)" }

Write-Host 'Cac thay doi se duoc dua len (kho CONG KHAI):'
git status --short
if ((Read-Host "Phat hanh v$version ? (y/n)") -ne 'y') { Stop-Release 'Da huy, chua thay doi gi.' }

[IO.File]::WriteAllText($conf, ($text -replace '("version":\s*")[\d.]+(")', "`${1}$version`${2}"))
git add -A
git diff --cached --quiet
if ($LASTEXITCODE) {
    git commit -q -m "Ban $version"
    if ($LASTEXITCODE) { Stop-Release 'Commit loi.' }
}
git tag "v$version"
git push --atomic origin main "v$version"
if ($LASTEXITCODE) {
    git tag -d "v$version" | Out-Null
    Stop-Release 'Day len loi. Sua xong thi bam lai file nay.'
}
Write-Host "Xong. GitHub dang build v$version" -ForegroundColor Green
Write-Host 'https://github.com/HCodi24/QSheet/actions'
