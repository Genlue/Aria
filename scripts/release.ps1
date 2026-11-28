<#
.SYNOPSIS
    Aria 自动升版本号、全量重建（WASM + NSIS Setup 安装包）、Git 推送与全平台 GitHub Release 发布脚本。

.DESCRIPTION
    1. 默认自动递增小版本号（patch: 0.1.0 -> 0.1.1，也可传 -Bump minor 或 -Bump major，或 -NoBump 保持当前版本）。
    2. 同步写入 src-tauri/tauri.conf.json、src-tauri/Cargo.toml、ui/Cargo.toml、crates/aria-core/Cargo.toml、crates/aria-uniffi/Cargo.toml、android/app/build.gradle.kts。
    3. 调用 scripts/build.ps1 编译前端 WASM 与 Windows Tauri NSIS Setup 安装包（传 -SkipLocalBuild 可跳过本地编译，完全交由 GitHub Actions 全平台构建）。
    4. 自动提交 Git、打标签 v<version>、推送至 GitHub 远程仓库（触发 CI 构建 Windows / macOS / Linux / Android 全平台产物并上传到同一个 Release）。

.EXAMPLE
    .\scripts\release.ps1
    .\scripts\release.ps1 -Bump minor -Notes "新增功能与全平台发布"
#>
param(
    [ValidateSet("patch", "minor", "major")]
    [string]$Bump = "patch",
    [string]$Version = "",
    [switch]$NoBump,
    [switch]$SkipLocalBuild,
    [switch]$SkipGit,
    [switch]$SkipGitHubRelease,
    [string]$Notes = ""
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Push-Location $RootDir

function Update-CargoTomlVersion {
    param(
        [string]$FilePath,
        [string]$NewVer
    )
    $content = [System.IO.File]::ReadAllText($FilePath)
    $updated = [regex]::Replace(
        $content,
        '(?m)^version\s*=\s*"[^"]+"',
        "version = `"$NewVer`"",
        1
    )
    [System.IO.File]::WriteAllText($FilePath, $updated, (New-Object System.Text.UTF8Encoding($false)))
}

try {
    $TauriConfPath = Join-Path $RootDir "src-tauri\tauri.conf.json"
    $BackendCargoPath = Join-Path $RootDir "src-tauri\Cargo.toml"
    $UiCargoPath = Join-Path $RootDir "ui\Cargo.toml"
    $CoreCargoPath = Join-Path $RootDir "crates\aria-core\Cargo.toml"
    $UniffiCargoPath = Join-Path $RootDir "crates\aria-uniffi\Cargo.toml"
    $AndroidGradlePath = Join-Path $RootDir "android\app\build.gradle.kts"

    $TauriConfText = [System.IO.File]::ReadAllText($TauriConfPath)
    $verMatch = [regex]::Match($TauriConfText, '"version"\s*:\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $verMatch.Success) {
        throw "无法从 $TauriConfPath 解析当前版本号"
    }

    $major = [int]$verMatch.Groups[1].Value
    $minor = [int]$verMatch.Groups[2].Value
    $patch = [int]$verMatch.Groups[3].Value
    $OldVersion = "$major.$minor.$patch"

    if (-not [string]::IsNullOrWhiteSpace($Version)) {
        $NewVersion = $Version.Trim().TrimStart('v', 'V')
        $newMatch = [regex]::Match($NewVersion, '^(\d+)\.(\d+)\.(\d+)')
        if ($newMatch.Success) {
            $major = [int]$newMatch.Groups[1].Value
            $minor = [int]$newMatch.Groups[2].Value
            $patch = [int]$newMatch.Groups[3].Value
        }
    } elseif ($NoBump) {
        $NewVersion = $OldVersion
    } else {
        switch ($Bump) {
            "major" { $major++; $minor = 0; $patch = 0 }
            "minor" { $minor++; $patch = 0 }
            default { $patch++ }
        }
        $NewVersion = "$major.$minor.$patch"
    }

    Write-Host "====================================================" -ForegroundColor Cyan
    Write-Host " Aria Auto Rebuild & Release: v$OldVersion -> v$NewVersion" -ForegroundColor Cyan
    Write-Host "====================================================" -ForegroundColor Cyan

    # 1. Sync version across all platform manifests
    if ($NewVersion -ne $OldVersion) {
        Write-Host "[Step 1/4] Updating version to $NewVersion across all platform manifests..." -ForegroundColor Yellow
        $UpdatedConf = [regex]::Replace(
            $TauriConfText,
            '"version"\s*:\s*"[^"]+"',
            "`"version`": `"$NewVersion`"",
            1
        )
        [System.IO.File]::WriteAllText($TauriConfPath, $UpdatedConf, (New-Object System.Text.UTF8Encoding($false)))
        Update-CargoTomlVersion -FilePath $BackendCargoPath -NewVer $NewVersion
        Update-CargoTomlVersion -FilePath $UiCargoPath -NewVer $NewVersion
        if (Test-Path $CoreCargoPath) { Update-CargoTomlVersion -FilePath $CoreCargoPath -NewVer $NewVersion }
        if (Test-Path $UniffiCargoPath) { Update-CargoTomlVersion -FilePath $UniffiCargoPath -NewVer $NewVersion }
        if (Test-Path $AndroidGradlePath) {
            $gradleText = [System.IO.File]::ReadAllText($AndroidGradlePath)
            $oldCodeMatch = [regex]::Match($gradleText, '(?m)^\s*versionCode\s*=\s*(\d+)')
            $oldCode = if ($oldCodeMatch.Success) { [int]$oldCodeMatch.Groups[1].Value } else { 100 }
            $computedCode = $major * 10000 + $minor * 100 + $patch
            $newCode = [Math]::Max($oldCode + 1, $computedCode)
            $gradleText = [regex]::Replace($gradleText, '(?m)^(\s*versionCode\s*=\s*)\d+', "`${1}$newCode", 1)
            $gradleText = [regex]::Replace($gradleText, '(?m)^(\s*versionName\s*=\s*)"[^"]+"', "`${1}`"$NewVersion`"", 1)
            [System.IO.File]::WriteAllText($AndroidGradlePath, $gradleText, (New-Object System.Text.UTF8Encoding($false)))
        }
    } else {
        Write-Host "[Step 1/4] Keeping version v$NewVersion (NoBump)" -ForegroundColor Yellow
    }

    # 2. Build WASM + Tauri Release + NSIS Setup Installer
    $SetupFile = $null
    if (-not $SkipLocalBuild) {
        Write-Host "[Step 2/4] Running full WASM + NSIS Setup build..." -ForegroundColor Cyan
        $BuildScript = Join-Path $RootDir "scripts\build.ps1"
        & $BuildScript
        if ($LASTEXITCODE -ne 0) {
            throw "build.ps1 failed with exit code $LASTEXITCODE"
        }

        $NsisDir = Join-Path $RootDir "target\release\bundle\nsis"
        $SetupFile = Get-ChildItem -Path $NsisDir -Filter "*$NewVersion*-setup.exe" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
        if (-not $SetupFile) {
            throw "未找到生成的 NSIS Setup 安装包 (*$NewVersion*-setup.exe) 于 $NsisDir"
        }
        Write-Host "  -> Built NSIS Setup installer: $($SetupFile.FullName)" -ForegroundColor Green
    } else {
        Write-Host "[Step 2/4] Skipping local build (-SkipLocalBuild); GitHub Actions will build all platforms" -ForegroundColor Yellow
    }

    # 3. Git commit, tag & push
    if (-not $SkipGit) {
        Write-Host "[Step 3/4] Committing, tagging v$NewVersion, and pushing to GitHub..." -ForegroundColor Cyan
        git add -A
        $status = git status --porcelain
        if (-not [string]::IsNullOrWhiteSpace($status)) {
            git commit -m "chore(release): v$NewVersion"
            if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
        }

        git tag -f "v$NewVersion"
        if ($LASTEXITCODE -ne 0) { throw "git tag failed" }

        $remotes = git remote
        if ($remotes -contains "origin") {
            git push -u origin HEAD
            if ($LASTEXITCODE -ne 0) { throw "git push branch failed" }
            git push origin "refs/tags/v$NewVersion" --force
            if ($LASTEXITCODE -ne 0) { throw "git push tag failed" }
        } else {
            Write-Warning "尚未配置 git remote 'origin'，跳过 git push。"
        }
    } else {
        Write-Host "[Step 3/4] Skipping Git commit/push (-SkipGit)" -ForegroundColor Yellow
    }

    # 4. Publish GitHub Release (local Windows assets + CI all-platform assets on tag v*)
    if (-not $SkipGitHubRelease) {
        Write-Host "[Step 4/4] Publishing GitHub Release v$NewVersion..." -ForegroundColor Cyan
        $ReleaseNotes = if (-not [string]::IsNullOrWhiteSpace($Notes)) {
            $Notes
        } else {
            "Aria v$NewVersion 全平台发布（Windows / macOS / Linux / Android，含客户端安装包、便携程序与 CLI 工具）。"
        }

        $Assets = [System.Collections.Generic.List[string]]::new()
        if ($SetupFile) {
            $Assets.Add($SetupFile.FullName)
        }
        foreach ($extraAsset in @(
            (Join-Path $RootDir "dist\Aria.exe"),
            (Join-Path $RootDir "dist\aria-cli.exe"),
            (Join-Path $RootDir "docs\ARIA_CLI_SKILL.md")
        )) {
            if (Test-Path $extraAsset) {
                $Assets.Add($extraAsset)
            }
        }

        # Check if release tag already exists (temporarily relax ErrorActionPreference for native stderr in PS 5.1)
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        gh release view "v$NewVersion" *> $null
        $releaseExists = ($LASTEXITCODE -eq 0)
        $ErrorActionPreference = $prevEap

        if ($releaseExists) {
            if ($Assets.Count -gt 0) {
                gh release upload "v$NewVersion" @Assets --clobber
                if ($LASTEXITCODE -ne 0) { throw "gh release upload failed" }
            }
            gh release edit "v$NewVersion" --title "Aria v$NewVersion" --notes $ReleaseNotes
            if ($LASTEXITCODE -ne 0) { throw "gh release edit failed" }
        } else {
            if ($Assets.Count -gt 0) {
                gh release create "v$NewVersion" @Assets `
                    --title "Aria v$NewVersion" `
                    --notes $ReleaseNotes
            } else {
                gh release create "v$NewVersion" `
                    --title "Aria v$NewVersion" `
                    --notes $ReleaseNotes
            }
            if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }
        }
        Write-Host "  -> GitHub Release v$NewVersion created! CI is building Windows / macOS / Linux / Android assets." -ForegroundColor Green
    } else {
        Write-Host "[Step 4/4] Skipping GitHub Release (-SkipGitHubRelease)" -ForegroundColor Yellow
    }

    Write-Host "====================================================" -ForegroundColor Green
    if ($SetupFile) {
        Write-Host " Done! Aria v$NewVersion Setup: $($SetupFile.FullName)" -ForegroundColor Green
    } else {
        Write-Host " Done! Tag v$NewVersion pushed for all-platform CI release." -ForegroundColor Green
    }
    Write-Host "====================================================" -ForegroundColor Green
} finally {
    Pop-Location
}
