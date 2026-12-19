# Builds a new Kubiq release and prepares it for the auto-updater.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Version 0.2.0 -Notes "Was ist neu"
#
# What it does:
#  1. writes the version into tauri.conf.json, Cargo.toml and package.json
#  2. builds the installer, signed with the updater key (src-tauri\.keys, never in git!)
#  3. copies installer + signature into website\updates\ and writes latest.json there
#  4. packs website\ as website-upload.zip (forward-slash paths, Cloudflare needs those)
# Then, in the project folder: npx wrangler@4 pages deploy website --project-name kubiq-launcher --branch main
# (not the zip: that leaves out functions/, which count downloads and launchers).
# Every Kubiq that is running checks https://kubiq-launcher.pages.dev/updates/latest.json
# and offers the update. Without the key file no update can ever be published: back it up!
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$Notes = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$key = Join-Path $root "src-tauri\.keys\kubiq-updater.key"
if (-not (Test-Path $key)) { throw "Signatur-Schlüssel fehlt: $key" }
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version muss so aussehen: 1.2.3" }

# PowerShell 5.1 would put a BOM in front of the text, which JSON readers may reject.
function Write-Plain($path, $text) { [IO.File]::WriteAllText($path, $text, (New-Object Text.UTF8Encoding $false)) }

# 1. Version everywhere (the updater compares it with latest.json).
$conf = Join-Path $root "src-tauri\tauri.conf.json"
Write-Plain $conf ((Get-Content $conf -Raw) -replace '"version": "[^"]+"', "`"version`": `"$Version`"")
$cargo = Join-Path $root "src-tauri\Cargo.toml"
Write-Plain $cargo ((Get-Content $cargo -Raw) -replace '(?m)^version = "[^"]+"', "version = `"$Version`"")
$pkg = Join-Path $root "package.json"
Write-Plain $pkg ((Get-Content $pkg -Raw) -replace '"version": "[^"]+"', "`"version`": `"$Version`"")

# 2. Build, signed.
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
Push-Location $root
try { npx tauri build --bundles nsis; if ($LASTEXITCODE -ne 0) { throw "Build fehlgeschlagen" } }
finally { Pop-Location; Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY }

# 3. Installer + signature + latest.json into the website.
$nsis = Join-Path $root "src-tauri\target\release\bundle\nsis"
$exe = Get-Item (Join-Path $nsis "Kubiq_${Version}_x64-setup.exe")
$sig = Get-Content "$($exe.FullName).sig" -Raw
$out = Join-Path $root "website\updates"
New-Item -ItemType Directory -Force $out | Out-Null
Get-ChildItem $out -Filter "*.exe" | Remove-Item   # only the newest installer, Pages has a size limit
Copy-Item $exe.FullName $out
# Same installer under a fixed name for the website's download button.
Copy-Item $exe.FullName (Join-Path $root "website\Kubiq-Setup.exe") -Force
$latest = [ordered]@{
  version  = $Version
  notes    = $Notes
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = @{ "windows-x86_64" = @{ signature = $sig.Trim(); url = "https://kubiq-launcher.pages.dev/updates/$($exe.Name)" } }
}
Write-Plain (Join-Path $out "latest.json") ($latest | ConvertTo-Json -Depth 5)

# 4. Zip for the Cloudflare upload (forward slashes, otherwise Pages ignores subfolders).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
# No website changelog page any more (owner 2026-12-13). The Kubiq Client as .mrpack for other launchers (needs internet: asks Modrinth for the mod files).
Push-Location $root; node scripts/make-client-mrpack.mjs; Pop-Location
$zipPath = Join-Path $root "website-upload.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath }
$site = Join-Path $root "website"
$zip = [System.IO.Compression.ZipFile]::Open($zipPath, "Create")
try {
  Get-ChildItem $site -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($site.Length + 1).Replace('\', '/')
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, $rel) | Out-Null
  }
} finally { $zip.Dispose() }

Write-Host ""
Write-Host "Kubiq $Version fertig. Jetzt: npx wrangler@4 pages deploy website --project-name kubiq-launcher --branch main"
