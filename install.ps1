# One-command verified installer for `rulen` (Windows x86_64 PowerShell)
# Usage:
#   irm https://raw.githubusercontent.com/bary-lab/rulen/main/install.ps1 | iex
#   $env:RULEN_VERSION = "v4.4.0"; .\install.ps1
$ErrorActionPreference = "Stop"

$Repo = "bary-lab/rulen"
$InstallDir = if ($env:RULEN_INSTALL_DIR) { $env:RULEN_INSTALL_DIR } else { Join-Path $env:USERPROFILE ".local\bin" }

function Resolve-Tag {
    if ($env:RULEN_VERSION) {
        if ($env:RULEN_VERSION.StartsWith("v")) { return $env:RULEN_VERSION }
        return "v$($env:RULEN_VERSION)"
    }
    $resp = Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest" -MaximumRedirection 0 -ErrorAction SilentlyContinue -UseBasicParsing
    $loc = $null
    if ($resp -and $resp.Headers.Location) {
        $loc = $resp.Headers.Location
    } else {
        $full = Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest" -UseBasicParsing
        $loc = $full.BaseResponse.ResponseUri.AbsoluteUri
    }
    $tag = ($loc.TrimEnd('/') -split '/')[-1]
    if (-not $tag.StartsWith("v")) {
        throw "Failed to resolve latest release tag (got '$tag')"
    }
    return $tag
}

$Tag = Resolve-Tag
$Archive = "rulen-$Tag-windows-x86_64.zip"
$BaseUrl = if ($env:RULEN_VERSION) {
    "https://github.com/$Repo/releases/download/$Tag"
} else {
    "https://github.com/$Repo/releases/latest/download"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("rulen-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    Write-Host "Installing rulen $Tag (windows-x86_64)..."
    $ArchivePath = Join-Path $TmpDir $Archive
    $SumsPath = Join-Path $TmpDir "SHA256SUMS.txt"

    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath -UseBasicParsing
    Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath -UseBasicParsing

    $Expected = $null
    foreach ($line in Get-Content $SumsPath) {
        if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
            if ($Matches[2] -eq $Archive) {
                $Expected = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $Expected) {
        throw "Checksum entry for '$Archive' not found in SHA256SUMS.txt"
    }

    $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($Actual -ne $Expected) {
        throw "SHA-256 mismatch! expected=$Expected actual=$Actual"
    }
    Write-Host "Verified SHA-256 ($Expected)"

    $ExtractDir = Join-Path $TmpDir "extract"
    Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir -Force
    $BinSrc = Join-Path $ExtractDir "rulen-$Tag-windows-x86_64\rulen.exe"
    if (-not (Test-Path $BinSrc)) {
        throw "Expected binary not found inside archive: $BinSrc"
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $BinDst = Join-Path $InstallDir "rulen.exe"
    Copy-Item -Path $BinSrc -Destination $BinDst -Force

    Write-Host "Installed to $BinDst"
    & $BinDst --version

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $UserPath -or ($UserPath -split ';' | Where-Object { $_ -eq $InstallDir }).Count -eq 0) {
        Write-Host ""
        Write-Host "Note: add $InstallDir to your PATH:"
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', `$env:Path + ';$InstallDir', 'User')"
    }
} finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
