$ErrorActionPreference = "Stop"
$RootDir = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path))
$AndroidDir = Join-Path $RootDir "android"
$JniDir = Join-Path $AndroidDir "app\src\main\jniLibs"
$KotlinOut = Join-Path $AndroidDir "app\src\main\java"

Push-Location $RootDir
try {
    Write-Host "[1/3] Building aria-uniffi for Android ABIs..." -ForegroundColor Cyan
    cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o $JniDir build -p aria-uniffi --release
    if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed" }

    Write-Host "[2/3] Building host aria-uniffi DLL for bindgen..." -ForegroundColor Cyan
    cargo build -p aria-uniffi --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build host aria-uniffi failed" }

    $HostLib = Join-Path $RootDir "target\release\aria_uniffi.dll"
    Write-Host "[3/3] Generating Kotlin UniFFI bindings..." -ForegroundColor Cyan
    cargo run -p aria-uniffi --bin uniffi-bindgen -- generate --library $HostLib --language kotlin --out-dir $KotlinOut
    if ($LASTEXITCODE -ne 0) { throw "uniffi-bindgen failed" }

    Write-Host "Done!" -ForegroundColor Green
} finally {
    Pop-Location
}
