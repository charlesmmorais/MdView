# Instalador do MdView — baixa a última versão e integra ao Explorer.
#   irm https://raw.githubusercontent.com/charlesmmorais/MdView/main/install.ps1 | iex
# Não exige administrador: instala em %LOCALAPPDATA%\Programs\MdView.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$repo = 'charlesmmorais/MdView'
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$dest = Join-Path $env:LOCALAPPDATA 'Programs\MdView'

Write-Host "MdView: procurando a ultima versao ($arch)..." -ForegroundColor Cyan
$release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'mdview-installer' }
$asset = $release.assets | Where-Object { $_.name -like "*-windows-$arch.zip" } | Select-Object -First 1
if (-not $asset) { throw "Nenhum pacote para $arch na versao $($release.tag_name)." }

$zip = Join-Path $env:TEMP $asset.name
Invoke-WebRequest $asset.browser_download_url -OutFile $zip -UseBasicParsing

Get-Process mdview -ErrorAction SilentlyContinue | Stop-Process -Force
New-Item -ItemType Directory -Force $dest | Out-Null
Expand-Archive $zip -DestinationPath $dest -Force
Remove-Item $zip

$exe = Join-Path $dest 'mdview.exe'
Unblock-File $exe
Start-Process $exe '--register'

Write-Host "MdView $($release.tag_name) instalado em $dest" -ForegroundColor Green
