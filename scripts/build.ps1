param(
    [switch]$Debug
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Push-Location $RootDir

try {
    Write-Host "[1/5] Building aira-ui WASM (release)..." -ForegroundColor Cyan
    cargo build -p aira-ui --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build aira-ui failed with exit code $LASTEXITCODE" }

    $WasmPath = Join-Path $RootDir "target/wasm32-unknown-unknown/release/aira_ui.wasm"
    $PkgDir = Join-Path $RootDir "ui/pkg"
    New-Item -ItemType Directory -Force -Path $PkgDir | Out-Null

    Write-Host "[2/5] Running wasm-bindgen..." -ForegroundColor Cyan
    wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section `
        --out-dir $PkgDir $WasmPath
    if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed with exit code $LASTEXITCODE" }

    Write-Host "[3/5] Syncing wallpaper.js from GlassDesign host..." -ForegroundColor Cyan
    $HostWallpaper = Join-Path $RootDir "..\GlassDesign\host\assets\wallpaper.js"
    $UiWallpaper = Join-Path $RootDir "ui\wallpaper.js"
    if (Test-Path $HostWallpaper) {
        Copy-Item -Path $HostWallpaper -Destination $UiWallpaper -Force
    } else {
        Write-Warning "Host wallpaper.js not found at $HostWallpaper"
    }

    if ($Debug) {
        Write-Host "[4/5] Building Tauri backend (aira, debug)..." -ForegroundColor Cyan
        cargo build -p aira
        if ($LASTEXITCODE -ne 0) { throw "cargo build aira failed with exit code $LASTEXITCODE" }
        Write-Host "[5/5] Debug binary ready at target\debug\aira.exe" -ForegroundColor Green
    } else {
        Write-Host "[4/5] Building Tauri backend (aira, release)..." -ForegroundColor Cyan
        cargo build -p aira --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build aira --release failed with exit code $LASTEXITCODE" }

        Write-Host "[5/5] Copying standalone release executable to dist\Aira.exe..." -ForegroundColor Cyan
        $ReleaseExe = Join-Path $RootDir "target\release\aira.exe"
        if (-not (Test-Path $ReleaseExe)) {
            throw "Release binary not found at $ReleaseExe"
        }
        $DistDir = Join-Path $RootDir "dist"
        New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
        $DistExe = Join-Path $DistDir "Aira.exe"
        Copy-Item -Path $ReleaseExe -Destination $DistExe -Force
        Write-Host "Build complete! Standalone executable: $DistExe" -ForegroundColor Green
    }
} finally {
    Pop-Location
}
