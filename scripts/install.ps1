# Installs pdfsift from a GitHub release (Windows).
#
#   irm https://github.com/vitorsilverio/pdfsift/releases/latest/download/install.ps1 | iex
#
# The release archive holds pdfsift.exe and pdfium\ (the PDFium library it loads at
# runtime), so the whole archive is unpacked into PDFSIFT_HOME, which goes on the user
# PATH. The archive's sha256 is checked against the release's .sha256 file.
#
# Environment:
#   PDFSIFT_VERSION   release to install, e.g. 0.1.0 (default: latest)
#   PDFSIFT_HOME      install directory (default: %LOCALAPPDATA%\pdfsift)
#   PDFSIFT_BASE_URL  download base URL, for mirrors and testing
#   PDFSIFT_NO_MODIFY_PATH=1  do not touch the user PATH

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$repo = 'https://github.com/vitorsilverio/pdfsift'
if ($env:PDFSIFT_BASE_URL) {
    $base = $env:PDFSIFT_BASE_URL
} elseif ($env:PDFSIFT_VERSION) {
    $base = "$repo/releases/download/v$($env:PDFSIFT_VERSION.TrimStart('v'))"
} else {
    $base = "$repo/releases/latest/download"
}
$home_ = if ($env:PDFSIFT_HOME) { $env:PDFSIFT_HOME } else { Join-Path $env:LOCALAPPDATA 'pdfsift' }

# PROCESSOR_ARCHITEW6432 is set when an x86 shell runs on a 64-bit OS.
$cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($cpu) {
    'AMD64' { 'x86_64' }
    'ARM64' { 'aarch64' }
    default { throw "pdfsift installer: unsupported architecture $cpu" }
}
$archive = "pdfsift-$arch-pc-windows-msvc.zip"

$tmp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "downloading $base/$archive"
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive" -OutFile (Join-Path $tmp $archive)
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive.sha256" -OutFile (Join-Path $tmp "$archive.sha256")

    $want = ((Get-Content (Join-Path $tmp "$archive.sha256") -Raw).Trim() -split '\s+')[0]
    $got = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $archive)).Hash
    if ($want -ne $got) {
        throw "pdfsift installer: sha256 mismatch for $archive (expected $want, got $got)"
    }

    $unpacked = Join-Path $tmp 'x'
    Expand-Archive -LiteralPath (Join-Path $tmp $archive) -DestinationPath $unpacked
    if (-not (Test-Path (Join-Path $unpacked 'pdfsift.exe'))) {
        throw "pdfsift installer: pdfsift.exe missing from $archive"
    }
    if (Test-Path $home_) { Remove-Item -Recurse -Force $home_ }
    New-Item -ItemType Directory -Force -Path (Split-Path $home_) | Out-Null
    Move-Item $unpacked $home_
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

$version = & (Join-Path $home_ 'pdfsift.exe') --version
Write-Host "installed $version in $home_"

if ($env:PDFSIFT_NO_MODIFY_PATH -ne '1') {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = if ($userPath) { $userPath -split ';' } else { @() }
    if ($parts -notcontains $home_) {
        [Environment]::SetEnvironmentVariable('Path', (($parts + $home_) -join ';').Trim(';'), 'User')
        Write-Host "added $home_ to the user PATH (restart the terminal to use it)"
    }
}
