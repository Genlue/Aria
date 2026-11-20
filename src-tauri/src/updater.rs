use std::cmp::Ordering;
use std::path::PathBuf;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::models::UpdateInfo;

pub const DEFAULT_GITHUB_REPO: &str = "Genlue/Aria";

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn github_repo_slug() -> String {
    std::env::var("ARIA_GITHUB_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.contains('/'))
        .unwrap_or_else(|| DEFAULT_GITHUB_REPO.to_string())
}

pub fn github_repo_html_url() -> String {
    format!("https://github.com/{}", github_repo_slug())
}

/// Normalize version strings like `"v0.1.2"`, `"V0.1.2-beta.1"` into `(major, minor, patch)`.
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()?
        .trim();
    if cleaned.is_empty() {
        return None;
    }
    let mut parts = cleaned.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn compare_semver(current: &str, latest: &str) -> Ordering {
    match (parse_semver_tuple(current), parse_semver_tuple(latest)) {
        (Some(c), Some(l)) => c.cmp(&l),
        _ => current.trim().cmp(latest.trim()),
    }
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    compare_semver(current, latest) == Ordering::Less
}

pub async fn check_for_updates(client: &reqwest::Client) -> Result<UpdateInfo, String> {
    let cur = current_app_version().to_string();
    let repo = github_repo_slug();
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let releases_html = format!("https://github.com/{repo}/releases");

    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("Aria-Music-Player/{cur}"))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| format!("检查更新网络请求失败: {e}"))?;

    if resp.status().as_u16() == 404 {
        // No releases published yet in the repository
        return Ok(UpdateInfo {
            current_version: cur.clone(),
            latest_version: cur,
            has_update: false,
            release_name: String::new(),
            release_notes: "仓库暂未发布 Release 版本".to_string(),
            published_at: String::new(),
            html_url: releases_html,
            asset_name: None,
            download_url: None,
            asset_size: 0,
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub Releases API 返回 HTTP {}", resp.status()));
    }

    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 GitHub Release 数据失败: {e}"))?;

    let raw_tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(&cur)
        .trim();
    let latest_version = raw_tag
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    let has_update = is_newer_version(&cur, &latest_version);
    let release_name = data
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(raw_tag)
        .trim()
        .to_string();
    let release_notes = data
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let published_at = data
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let html_url = data
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&releases_html)
        .to_string();

    let (asset_name, download_url, asset_size) = pick_best_installer_asset(&data);

    Ok(UpdateInfo {
        current_version: cur,
        latest_version,
        has_update,
        release_name,
        release_notes,
        published_at,
        html_url,
        asset_name,
        download_url,
        asset_size,
    })
}

/// Select the preferred Windows setup installer from a GitHub Release JSON object.
/// Priority:
/// 1. `*-setup.exe` / `*setup*.exe` (NSIS Setup Installer)
/// 2. `*.msi` (Windows MSI Installer)
/// 3. Any `.exe` asset
pub fn pick_best_installer_asset(release_json: &Value) -> (Option<String>, Option<String>, u64) {
    let Some(assets) = release_json.get("assets").and_then(|v| v.as_array()) else {
        return (None, None, 0);
    };

    let mut best: Option<(u8, String, String, u64)> = None;

    for asset in assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()).map(str::trim) else {
            continue;
        };
        let Some(url) = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let lower = name.to_ascii_lowercase();

        let priority = if lower.ends_with("-setup.exe") || (lower.contains("setup") && lower.ends_with(".exe")) {
            3u8
        } else if lower.ends_with(".msi") {
            2u8
        } else if lower.ends_with(".exe") {
            1u8
        } else {
            continue;
        };

        let should_replace = match &best {
            None => true,
            Some((best_p, _, _, _)) => priority > *best_p,
        };
        if should_replace {
            best = Some((priority, name.to_string(), url.to_string(), size));
        }
    }

    match best {
        Some((_, name, url, size)) => (Some(name), Some(url), size),
        None => (None, None, 0),
    }
}

pub async fn download_and_install_update(
    client: &reqwest::Client,
    download_url: &str,
    asset_name: Option<&str>,
) -> Result<String, String> {
    let url = download_url.trim();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("无效的更新安装包下载链接".to_string());
    }

    let update_dir = std::env::temp_dir().join("AriaUpdate");
    tokio::fs::create_dir_all(&update_dir)
        .await
        .map_err(|e| format!("无法创建更新临时目录 {}: {e}", update_dir.display()))?;

    let raw_name = asset_name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| url.rsplit('/').next())
        .unwrap_or("Aria-setup.exe");
    let safe_name: String = raw_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let final_name = if safe_name.to_ascii_lowercase().ends_with(".exe")
        || safe_name.to_ascii_lowercase().ends_with(".msi")
    {
        safe_name
    } else {
        format!("{safe_name}.exe")
    };

    let target_path: PathBuf = update_dir.join(&final_name);
    let part_path: PathBuf = update_dir.join(format!("{final_name}.part"));

    let dl_client = client.clone();
    let resp = dl_client
        .get(url)
        .header(
            "User-Agent",
            format!("Aria-Music-Player/{}", current_app_version()),
        )
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("下载更新安装包失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("下载更新包返回 HTTP {}", resp.status()));
    }

    let expected_len = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("创建临时安装包文件失败: {e}"))?;

    let mut written: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes).await {
                    drop(file);
                    let _ = tokio::fs::remove_file(&part_path).await;
                    return Err(format!("写入更新安装包失败: {e}"));
                }
                written += bytes.len() as u64;
            }
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!("下载流中断: {e}"));
            }
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    if written < 32 * 1024 {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(format!("下载的安装包体积异常 ({written} bytes)"));
    }

    if let Some(exp) = expected_len {
        if exp > 0 && written != exp {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("安装包下载不完整 ({written} / {exp} bytes)"));
        }
    }

    if target_path.exists() {
        let _ = tokio::fs::remove_file(&target_path).await;
    }
    tokio::fs::rename(&part_path, &target_path)
        .await
        .map_err(|e| format!("保存安装包失败: {e}"))?;

    launch_installer(&target_path)?;

    // Allow the Tauri IPC response to reach the WebView before exiting the current process
    // so the NSIS setup installer can overwrite Aria.exe cleanly without a file lock.
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(650)).await;
        std::process::exit(0);
    });

    Ok(target_path.to_string_lossy().to_string())
}

fn launch_installer(path: &PathBuf) -> Result<(), String> {
    let is_msi = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.eq_ignore_ascii_case("msi"))
        .unwrap_or(false);

    if is_msi {
        std::process::Command::new("msiexec")
            .arg("/i")
            .arg(path)
            .spawn()
            .map_err(|e| format!("启动 MSI 安装程序失败: {e}"))?;
    } else {
        std::process::Command::new(path)
            .spawn()
            .map_err(|e| format!("启动 Setup 安装程序失败: {e}"))?;
    }
    Ok(())
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("仅支持打开 HTTP/HTTPS 链接".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .map_err(|e| format!("无法打开浏览器: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("无法打开浏览器: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("无法打开浏览器: {e}"))?;
    }
    Ok(())
}
