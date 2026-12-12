# Adds the Linux build of a release to the auto-updater.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release-linux.ps1 -Version 0.9.0
#
# Run it after scripts\release.ps1, once the GitHub Actions run for the tag v<Version> has
# finished and created the GitHub Release. The AppImage is far bigger than Cloudflare Pages'
# 25 MB file limit, so it stays on GitHub; latest.json only points there. The signature comes
# from the .AppImage.sig that CI made with the same updater key (GitHub secret), so nothing
# secret is needed here: the script only reads public release data.
# Then deploy website\ again (wrangler), so running Linux copies see the update.
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$Repo = "n3vada2812/kubiq-launcher"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
function Write-Plain($path, $text) { [IO.File]::WriteAllText($path, $text, (New-Object Text.UTF8Encoding $false)) }

$release = Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/tags/v$Version" -Headers @{ "User-Agent" = "kubiq-release" }
$image = $release.assets | Where-Object { $_.name -like "*.AppImage" } | Select-Object -First 1
$sigAsset = $release.assets | Where-Object { $_.name -like "*.AppImage.sig" } | Select-Object -First 1
if (-not $image -or -not $sigAsset) { throw "Release v$Version has no AppImage + .sig yet (is the GitHub Actions run done?)" }
$sig = (Invoke-WebRequest $sigAsset.browser_download_url -UseBasicParsing -Headers @{ "User-Agent" = "kubiq-release" }).Content
if ($sig -is [byte[]]) { $sig = [Text.Encoding]::UTF8.GetString($sig) }

$file = Join-Path $root "website\updates\latest.json"
$latest = Get-Content $file -Raw | ConvertFrom-Json
if ($latest.version -ne $Version) { throw "latest.json is for $($latest.version), not $Version (run release.ps1 first)" }
$entry = [pscustomobject]@{ signature = $sig.Trim(); url = $image.browser_download_url }
$latest.platforms | Add-Member -NotePropertyName "linux-x86_64" -NotePropertyValue $entry -Force
Write-Plain $file ($latest | ConvertTo-Json -Depth 5)
Write-Host "Linux $Version added to latest.json: $($image.browser_download_url)"
