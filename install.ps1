# MdView installer — downloads the latest release and integrates it with File Explorer.
#   irm https://raw.githubusercontent.com/charlesmmorais/MdView/main/install.ps1 | iex
# No admin rights needed: installs to %LOCALAPPDATA%\Programs\MdView.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$pt = (Get-UICulture).Name -like 'pt*'
function Say($en, $ptText) { if ($pt) { $ptText } else { $en } }

$repo = 'charlesmmorais/MdView'
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$dest = Join-Path $env:LOCALAPPDATA 'Programs\MdView'

Write-Host (Say "MdView: looking for the latest release ($arch)..." "MdView: procurando a ultima versao ($arch)...") -ForegroundColor Cyan
$release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'mdview-installer' }
$asset = $release.assets | Where-Object { $_.name -like "*-windows-$arch.zip" } | Select-Object -First 1
if (-not $asset) {
    throw (Say "No $arch package in $($release.tag_name) yet. If it was just published, try again in a few minutes." `
               "Ainda nao ha pacote $arch na versao $($release.tag_name). Se acabou de ser publicada, tente de novo em alguns minutos.")
}

$zip = Join-Path $env:TEMP $asset.name
Invoke-WebRequest $asset.browser_download_url -OutFile $zip -UseBasicParsing

# Release files in use: the app and the preview host (a dllhost.exe with our DLL loaded).
Get-Process mdview -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process dllhost, prevhost -ErrorAction SilentlyContinue |
    Where-Object { $_.Modules.FileName -like '*mdview_preview.dll' } | Stop-Process -Force
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force $dest | Out-Null
Expand-Archive $zip -DestinationPath $dest -Force
Remove-Item $zip
Get-ChildItem $dest -Include *.exe, *.dll -Recurse | Unblock-File

Start-Process (Join-Path $dest 'mdview.exe') '--register'

Write-Host (Say "MdView $($release.tag_name) installed to $dest" "MdView $($release.tag_name) instalado em $dest") -ForegroundColor Green
Write-Host (Say "Tip: select a .md file in File Explorer and press Alt+P for the preview pane." `
                "Dica: selecione um .md no Explorer e pressione Alt+P para ver o painel de visualizacao.")
