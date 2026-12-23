param(
    [switch]$Portable,
    [string]$Tag = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

    $Version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    if ([string]::IsNullOrWhiteSpace($Tag)) {
        $Tag = "v$Version"
    }

    $DistDir = Join-Path $Root "dist"
    if (-not (Test-Path $DistDir)) { New-Item -ItemType Directory -Force -Path $DistDir | Out-Null }

    $StageDir = Join-Path $DistDir "CosmicLauncher-$Tag-win64"
    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

    $ExeSrc = "target\release\cosmiclauncher.exe"
    $ExeDist = Join-Path $DistDir "cosmiclauncher.exe"
    Copy-Item $ExeSrc $StageDir -Force
    Copy-Item $ExeSrc $ExeDist -Force
    if (Test-Path "assets") { Copy-Item -Recurse "assets" (Join-Path $StageDir "assets") }
    if ($Portable) { New-Item -ItemType File -Path (Join-Path $StageDir "portable.flag") | Out-Null }

    $ZipName = "CosmicLauncher-$Tag-win64.zip"
    $ZipPath = Join-Path $DistDir $ZipName
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath

    $ZipHash = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $ExeHash = (Get-FileHash $ExeDist -Algorithm SHA256).Hash.ToLowerInvariant()
    $ZipSize = (Get-Item $ZipPath).Length
    $ExeSize = (Get-Item $ExeDist).Length

    @(
        "$ZipHash  $ZipName"
        "$ExeHash  cosmiclauncher.exe"
    ) | Set-Content (Join-Path $DistDir "SHA256SUMS.txt") -Encoding ascii

    Write-Output "Built $ZipPath ($ZipSize bytes)"
    Write-Output "ZIP_SHA256=$ZipHash"
    Write-Output "Built $ExeDist ($ExeSize bytes)"
    Write-Output "EXE_SHA256=$ExeHash"
} finally {
    Pop-Location
}
