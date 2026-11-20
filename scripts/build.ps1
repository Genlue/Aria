param(
    [switch]$Debug,
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Push-Location $RootDir

try {
    # Ensure cached Tauri NSIS toolchain is in PATH so makensis.exe works without re-downloading
    $NsisDir = Join-Path $env:LOCALAPPDATA "tauri\NSIS"
    $NsisBinDir = Join-Path $NsisDir "Bin"
    if (Test-Path $NsisDir) {
        $env:PATH = "$NsisDir;$NsisBinDir;$env:PATH"
    }

    $PkgDir = Join-Path $RootDir "ui/pkg"
    New-Item -ItemType Directory -Force -Path $PkgDir | Out-Null

    # Remove legacy aira_ui* artifacts if present
    Get-ChildItem -Path $PkgDir -Filter "aira_ui*" -ErrorAction SilentlyContinue | Remove-Item -Force

    Write-Host "[1/5] Building aria-ui WASM (release)..." -ForegroundColor Cyan
    cargo build -p aria-ui --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build aria-ui failed with exit code $LASTEXITCODE" }

    $WasmPath = Join-Path $RootDir "target/wasm32-unknown-unknown/release/aria_ui.wasm"

    Write-Host "[2/5] Running wasm-bindgen..." -ForegroundColor Cyan
    wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section `
        --out-dir $PkgDir $WasmPath
    if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed with exit code $LASTEXITCODE" }

    Write-Host "[3/5] Verifying UI static assets..." -ForegroundColor Cyan
    $UiIndex = Join-Path $RootDir "ui\index.html"
    if (-not (Test-Path $UiIndex)) {
        throw "UI entry not found at $UiIndex"
    }

    if ($Debug) {
        Write-Host "[4/5] Building Tauri backend & CLI (aria + aria-cli, debug)..." -ForegroundColor Cyan
        cargo build -p aria --bin aria --bin aria-cli
        if ($LASTEXITCODE -ne 0) { throw "cargo build aria failed with exit code $LASTEXITCODE" }
        Write-Host "[5/5] Debug binaries ready at target\debug\aria.exe and target\debug\aria-cli.exe" -ForegroundColor Green
    } else {
        $TauriConfPath = Join-Path $RootDir "src-tauri\tauri.conf.json"
        $TauriConf = Get-Content $TauriConfPath -Raw | ConvertFrom-Json
        $Version = $TauriConf.version

        Write-Host "[4/5] Building aria-cli (release)..." -ForegroundColor Cyan
        cargo build -p aria --bin aria-cli --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build aria-cli --release failed with exit code $LASTEXITCODE" }

        if ($SkipInstaller) {
            Write-Host "[4/5] Building Tauri backend (aria v$Version, release)..." -ForegroundColor Cyan
            cargo build -p aria --bin aria --release
            if ($LASTEXITCODE -ne 0) { throw "cargo build aria --release failed with exit code $LASTEXITCODE" }
        } else {
            Write-Host "[4/5] Building Tauri release binary & NSIS Setup installer (v$Version)..." -ForegroundColor Cyan
            cargo tauri build --bundles nsis
            if ($LASTEXITCODE -ne 0) { throw "cargo tauri build --bundles nsis failed with exit code $LASTEXITCODE" }
        }

        Write-Host "[5/5] Copying release artifacts to dist\..." -ForegroundColor Cyan
        $DistDir = Join-Path $RootDir "dist"
        New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

        $ReleaseExe = Join-Path $RootDir "target\release\aria.exe"
        if (Test-Path $ReleaseExe) {
            $DistExe = Join-Path $DistDir "Aria.exe"
            Copy-Item -Path $ReleaseExe -Destination $DistExe -Force
            Write-Host "  -> Standalone executable: $DistExe" -ForegroundColor Green
        }

        $ReleaseCliExe = Join-Path $RootDir "target\release\aria-cli.exe"
        if (Test-Path $ReleaseCliExe) {
            $DistCliExe = Join-Path $DistDir "aria-cli.exe"
            Copy-Item -Path $ReleaseCliExe -Destination $DistCliExe -Force
            Write-Host "  -> CLI executable: $DistCliExe" -ForegroundColor Green
        }

        $NsisOutDir = Join-Path $RootDir "target\release\bundle\nsis"
        $SetupFile = Get-ChildItem -Path $NsisOutDir -Filter "*$Version*-setup.exe" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
        if (-not $SetupFile) {
            $SetupFile = Get-ChildItem -Path $NsisOutDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue |
                Sort-Object LastWriteTime -Descending |
                Select-Object -First 1
        }
        if ($SetupFile) {
            $DistSetup = Join-Path $DistDir $SetupFile.Name
            Copy-Item -Path $SetupFile.FullName -Destination $DistSetup -Force
            Write-Host "  -> NSIS Setup installer: $DistSetup" -ForegroundColor Green
        }
    }
} finally {
    Pop-Location
}
