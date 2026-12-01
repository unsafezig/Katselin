# Synkkaa kuratoitu whitelist suljetusta reposta Kotisatama-kehitykseen.
#
# Käyttö (PowerShell, Kotisatama-repon juuressa):
#   .\scripts\sync-whitelist.ps1
#   $env:KOTISATAMA_WHITELIST_PATH = "index-data\cache\whitelist.json"

param(
    [string]$ClosedRepoRoot = (Join-Path (Split-Path $PSScriptRoot -Parent) "..\Kotisataman-suljetut-osat"),
    [string]$SourceFile = "whitelist-unified.json",
    [string]$DestFile = (Join-Path $PSScriptRoot "..\index-data\cache\whitelist.json")
)

$ErrorActionPreference = "Stop"
$source = Join-Path $ClosedRepoRoot "valkoiset-sivut\$SourceFile"
$cacheDir = Split-Path $DestFile -Parent

if (-not (Test-Path $source)) {
    Write-Error "Whitelist source not found: $source"
}

New-Item -ItemType Directory -Force -Path $cacheDir | Out-Null
Copy-Item $source $DestFile -Force

$json = Get-Content $DestFile -Raw | ConvertFrom-Json
$count = @($json.domains).Count
Write-Host "Synced $count curated domains -> $DestFile"

# KOTISATAMA-PATCH: työnantajan admin-lista (paikallinen, ei CDN:ää) — 雇主管理名单（本地，无CDN）。
# Työnantaja editoi employer-whitelist.json:ia suoraan laitteella; sync vain kopioi
# suljetusta reposta jos sellainen on, ei koskaan ylikirjoita laite-local muutoksia ilman -Force.
if ([string]::IsNullOrEmpty($env:KOTISATAMA_EMPLOYER_WHITELIST_PATH)) {
    $employerDest = Join-Path $cacheDir "employer-whitelist.json"
    $employerSrc = Join-Path $ClosedRepoRoot "valkoiset-sivut\export\tyonantaja-whitelist.json"
    if ((Test-Path $employerSrc) -and (-not (Test-Path $employerDest))) {
        Copy-Item $employerSrc $employerDest -Force
        Write-Host "Synced employer export -> $employerDest (vain jos puuttui)"
    } else {
        Write-Host "Employer-lista: laite-local ($employerDest) käytössä, ei ylikirjoitettu"
    }
}
# KOTISATAMA-PATCH: profiilikohtaiset exportit (Hopeakettu / Lapsi) — 按配置文件导出（Hopeakettu/Lapsi）。
$exports = @(
    @{ Src = "export\hopeakettu-whitelist.json"; Dest = "hopeakettu-whitelist.json" },
    @{ Src = "export\lapsi-whitelist.json"; Dest = "lapsi-whitelist.json" }
)
foreach ($item in $exports) {
    $exportSrc = Join-Path $ClosedRepoRoot "valkoiset-sivut\$($item.Src)"
    if (Test-Path $exportSrc) {
        $exportDest = Join-Path $cacheDir $item.Dest
        Copy-Item $exportSrc $exportDest -Force
        Write-Host "Synced profile export -> $exportDest"
    } else {
        Write-Warning "Profile export missing: $exportSrc"
    }
}
