$ErrorActionPreference = "Stop"

$resourceDir = Join-Path $PSScriptRoot "resources"
New-Item -ItemType Directory -Force $resourceDir | Out-Null

$headers = @{ "User-Agent" = "MayKaraoke-Windows-Build" }
$release = Invoke-RestMethod -Uri "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest" -Headers $headers
$tag = [string]$release.tag_name
if ([string]::IsNullOrWhiteSpace($tag)) {
  throw "GitHub did not return the latest yt-dlp release tag."
}

$base = "https://github.com/yt-dlp/yt-dlp/releases/download/$tag"
$files = @(
  @{ Url = "$base/yt-dlp.exe"; Name = "yt-dlp.exe" },
  @{ Url = "$base/yt-dlp.tar.gz"; Name = "yt-dlp-source.tar.gz" },
  @{ Url = "https://www.gnu.org/licenses/gpl-3.0.txt"; Name = "GPL-3.0.txt" },
  @{ Url = "https://raw.githubusercontent.com/yt-dlp/yt-dlp/$tag/THIRD_PARTY_LICENSES.txt"; Name = "yt-dlp-THIRD_PARTY_LICENSES.txt" }
)

foreach ($file in $files) {
  $destination = Join-Path $resourceDir $file.Name
  Write-Host "Downloading $($file.Name) from $($file.Url)"
  Invoke-WebRequest -Uri $file.Url -OutFile $destination
  if (!(Test-Path $destination) -or (Get-Item $destination).Length -lt 100) {
    throw "Downloaded file is missing or unexpectedly small: $($file.Name)"
  }
}

$exe = Join-Path $resourceDir "yt-dlp.exe"
$version = & $exe --version
if ($LASTEXITCODE -ne 0) {
  throw "The downloaded yt-dlp.exe could not run."
}
Write-Host "yt-dlp version: $version"
Write-Host "yt-dlp and its source/license notices are ready in $resourceDir"
