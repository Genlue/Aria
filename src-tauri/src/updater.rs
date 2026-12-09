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
    let user_agent = format!("Aria-Music-Player/{cur}");

    let api_err: Option<String>;

    // Tier 1: GitHub Releases REST API
    match resilient_get_text(
        client,
        &api_url,
        &[
            ("Accept", "application/vnd.github+json"),
            ("User-Agent", &user_agent),
        ],
        Duration::from_secs(12),
    )
    .await
    {
        Ok((status, _, body)) if (200..300).contains(&status) => {
            match serde_json::from_str::<Value>(&body) {
                Ok(data) => {
                    return Ok(build_update_info_from_api(
                        &cur,
                        &releases_html,
                        &data,
                    ));
                }
                Err(e) => {
                    api_err = Some(format!("解析 GitHub Release 数据失败: {e}"));
                }
            }
        }
        Ok((status, _, _)) => {
            api_err = Some(format!("GitHub Releases API 返回 HTTP {status}"));
        }
        Err(e) => {
            api_err = Some(format!("检查更新网络请求失败: {e}"));
        }
    }

    // Tier 2: GitHub Web endpoints (avoids api.github.com unauthenticated 403 rate limit)
    match check_via_github_web(client, &cur, &repo, &user_agent).await {
        Ok(info) => Ok(info),
        Err(web_err) => match api_err {
            Some(a) if !a.is_empty() && a != web_err => Err(format!("{a}；{web_err}")),
            _ => Err(web_err),
        },
    }
}

fn no_release_update_info(cur: &str, releases_html: &str) -> UpdateInfo {
    UpdateInfo {
        current_version: cur.to_string(),
        latest_version: cur.to_string(),
        has_update: false,
        release_name: String::new(),
        release_notes: "仓库暂未发布 Release 版本".to_string(),
        published_at: String::new(),
        html_url: releases_html.to_string(),
        asset_name: None,
        download_url: None,
        asset_size: 0,
    }
}

fn build_update_info_from_api(cur: &str, releases_html: &str, data: &Value) -> UpdateInfo {
    let raw_tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(cur)
        .trim();
    let latest_version = raw_tag
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    let has_update = is_newer_version(cur, &latest_version);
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
        .unwrap_or(releases_html)
        .to_string();

    let (asset_name, download_url, asset_size) = pick_best_installer_asset(data);

    UpdateInfo {
        current_version: cur.to_string(),
        latest_version,
        has_update,
        release_name,
        release_notes,
        published_at,
        html_url,
        asset_name,
        download_url,
        asset_size,
    }
}

async fn resilient_get_text(
    primary: &reqwest::Client,
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
) -> Result<(u16, String, String), String> {
    let clients = [
        primary,
        crate::http_utils::fallback_fresh_http1_client(),
        crate::http_utils::fallback_system_proxy_client(),
    ];
    let mut last_err = String::new();
    for c in clients {
        let mut req = c.get(url).timeout(timeout);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        match req.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let final_url = resp.url().to_string();
                let body = resp
                    .text()
                    .await
                    .map_err(|e| format!("读取响应内容失败: {e}"))?;
                return Ok((status, final_url, body));
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }
    Err(last_err)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomReleaseEntry {
    pub tag_name: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub html_url: String,
}

async fn check_via_github_web(
    client: &reqwest::Client,
    cur: &str,
    repo: &str,
    user_agent: &str,
) -> Result<UpdateInfo, String> {
    let releases_html = format!("https://github.com/{repo}/releases");
    let latest_web_url = format!("https://github.com/{repo}/releases/latest");
    let atom_url = format!("https://github.com/{repo}/releases.atom");

    let mut resolved_tag: Option<String> = None;
    let mut atom_entries: Option<Vec<AtomReleaseEntry>> = None;

    if let Ok((status, final_url, body)) = resilient_get_text(
        client,
        &latest_web_url,
        &[
            ("Accept", "application/json, text/html;q=0.9, */*;q=0.8"),
            ("User-Agent", user_agent),
        ],
        Duration::from_secs(12),
    )
    .await
    {
        if (200..300).contains(&status) {
            if is_no_releases_web_response(&body, &final_url) {
                return Ok(no_release_update_info(cur, &releases_html));
            }
            resolved_tag = extract_tag_from_web_latest(&body, &final_url, repo);
        }
    }

    if resolved_tag.as_deref().map(str::trim).unwrap_or("").is_empty() {
        let (status, _, atom_xml) = resilient_get_text(
            client,
            &atom_url,
            &[
                ("Accept", "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8"),
                ("User-Agent", user_agent),
            ],
            Duration::from_secs(10),
        )
        .await?;
        if !(200..300).contains(&status) {
            return Err(format!("GitHub Releases 页面返回 HTTP {status}"));
        }
        let entries = parse_releases_atom(&atom_xml, repo);
        let Some(first) = entries.first() else {
            return Ok(no_release_update_info(cur, &releases_html));
        };
        resolved_tag = Some(first.tag_name.clone());
        atom_entries = Some(entries);
    }

    let raw_tag = resolved_tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "未能解析最新版本标签".to_string())?
        .to_string();

    let encoded_tag = urlencoding::encode(&raw_tag);
    let tag_html_url = format!("https://github.com/{repo}/releases/tag/{encoded_tag}");
    let latest_version = raw_tag
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();
    let latest_version = if latest_version.is_empty() {
        cur.to_string()
    } else {
        latest_version
    };
    let has_update = is_newer_version(cur, &latest_version);

    let assets_url = format!("https://github.com/{repo}/releases/expanded_assets/{encoded_tag}");
    let parsed_assets = match resilient_get_text(
        client,
        &assets_url,
        &[
            ("Accept", "text/html, */*"),
            ("X-Requested-With", "XMLHttpRequest"),
            ("User-Agent", user_agent),
        ],
        Duration::from_secs(12),
    )
    .await
    {
        Ok((status, _, assets_html)) if (200..300).contains(&status) => {
            parse_expanded_assets_html(&assets_html, repo)
        }
        _ => Vec::new(),
    };

    let synthetic_release = serde_json::json!({
        "assets": parsed_assets
            .into_iter()
            .map(|(name, url, size)| serde_json::json!({
                "name": name,
                "browser_download_url": url,
                "size": size,
            }))
            .collect::<Vec<_>>()
    });
    let (asset_name, download_url, asset_size) = pick_best_installer_asset(&synthetic_release);

    if atom_entries.is_none() {
        if let Ok((status, _, atom_xml)) = resilient_get_text(
            client,
            &atom_url,
            &[
                ("Accept", "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8"),
                ("User-Agent", user_agent),
            ],
            Duration::from_secs(8),
        )
        .await
        {
            if (200..300).contains(&status) {
                atom_entries = Some(parse_releases_atom(&atom_xml, repo));
            }
        }
    }

    let matching_entry = atom_entries
        .as_deref()
        .and_then(|list| list.iter().find(|e| e.tag_name.eq_ignore_ascii_case(&raw_tag)));

    let release_name = matching_entry
        .map(|e| e.title.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(&raw_tag)
        .to_string();
    let release_notes = matching_entry.map(|e| e.notes.clone()).unwrap_or_default();
    let published_at = matching_entry
        .map(|e| e.published_at.clone())
        .unwrap_or_default();
    let html_url = matching_entry
        .map(|e| e.html_url.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(&tag_html_url)
        .to_string();

    Ok(UpdateInfo {
        current_version: cur.to_string(),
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

pub fn is_no_releases_web_response(body: &str, final_url: &str) -> bool {
    let trimmed = final_url.trim().trim_end_matches('/');
    if trimmed.to_ascii_lowercase().ends_with("/releases") {
        return true;
    }
    body.contains("releasesIndexRoute")
        || body.contains("There aren’t any releases here")
        || body.contains("There aren't any releases here")
}

pub fn extract_tag_from_web_latest(body: &str, final_url: &str, repo_slug: &str) -> Option<String> {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(tag) = val.get("tag_name").and_then(|v| v.as_str()).map(str::trim) {
            if !tag.is_empty() {
                return Some(tag.to_string());
            }
        }
        if let Some(update_url) = val.get("update_url").and_then(|v| v.as_str()) {
            if let Some(tag) = extract_tag_from_path(update_url, repo_slug) {
                return Some(tag);
            }
        }
    }
    if let Some(tag) = extract_tag_from_path(final_url, repo_slug) {
        return Some(tag);
    }
    for prefix in [
        format!("/{repo_slug}/releases/tag/"),
        format!("/{repo_slug}/releases/expanded_assets/"),
    ] {
        if let Some(tag) = extract_segment_after(body, &prefix) {
            return Some(tag);
        }
    }
    None
}

fn extract_tag_from_path(url_or_path: &str, repo_slug: &str) -> Option<String> {
    let needle = format!("/{repo_slug}/releases/tag/");
    let lower_hay = url_or_path.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let idx = lower_hay.find(&lower_needle)?;
    let rest = &url_or_path[idx + needle.len()..];
    let raw = rest
        .split(|c: char| matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '\\') || c.is_whitespace())
        .next()?
        .trim();
    if raw.is_empty() {
        return None;
    }
    Some(
        urlencoding::decode(raw)
            .map(|s| s.into_owned())
            .unwrap_or_else(|_| raw.to_string()),
    )
}

fn extract_segment_after(haystack: &str, prefix: &str) -> Option<String> {
    let idx = haystack.find(prefix)?;
    let rest = &haystack[idx + prefix.len()..];
    let raw = rest
        .split(|c: char| matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '\\') || c.is_whitespace())
        .next()?
        .trim();
    if raw.is_empty() {
        return None;
    }
    Some(
        urlencoding::decode(raw)
            .map(|s| s.into_owned())
            .unwrap_or_else(|_| raw.to_string()),
    )
}

pub fn parse_expanded_assets_html(html: &str, repo_slug: &str) -> Vec<(String, String, u64)> {
    let download_prefix = format!("/{repo_slug}/releases/download/");
    let mut results = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();

    let mut pos = 0usize;
    while let Some(li_rel) = html[pos..].find("<li") {
        let li_start = pos + li_rel;
        let Some(li_end_rel) = html[li_start..].find("</li>") else {
            break;
        };
        let block = &html[li_start..li_start + li_end_rel];
        pos = li_start + li_end_rel + 5;

        if let Some((raw_href, after_href_idx)) = find_download_href(block, &download_prefix) {
            let full_url = if raw_href.starts_with('/') {
                format!("https://github.com{raw_href}")
            } else {
                raw_href
            };
            if !seen_urls.insert(full_url.clone()) {
                continue;
            }
            let Some(name) = asset_name_from_url(&full_url) else {
                continue;
            };
            let size = find_human_size_in_html(&block[after_href_idx..]).unwrap_or(0);
            results.push((name, full_url, size));
        }
    }

    if results.is_empty() {
        let mut scan = 0usize;
        while let Some((raw_href, end_rel)) = find_download_href(&html[scan..], &download_prefix) {
            scan += end_rel;
            let full_url = if raw_href.starts_with('/') {
                format!("https://github.com{raw_href}")
            } else {
                raw_href
            };
            if !seen_urls.insert(full_url.clone()) {
                continue;
            }
            if let Some(name) = asset_name_from_url(&full_url) {
                results.push((name, full_url, 0));
            }
        }
    }

    results
}

fn find_download_href(block: &str, download_prefix: &str) -> Option<(String, usize)> {
    let mut search_from = 0usize;
    while let Some(rel) = block[search_from..].find("href=\"") {
        let val_start = search_from + rel + 6;
        let Some(val_end_rel) = block[val_start..].find('"') else {
            break;
        };
        let href = &block[val_start..val_start + val_end_rel];
        let val_end = val_start + val_end_rel;
        if href.starts_with(download_prefix)
            || href.starts_with(&format!("https://github.com{download_prefix}"))
        {
            return Some((href.trim().to_string(), val_end + 1));
        }
        search_from = val_end + 1;
    }
    None
}

fn asset_name_from_url(url: &str) -> Option<String> {
    let clean = url.split(['?', '#']).next()?;
    let raw = clean.rsplit('/').next()?.trim();
    if raw.is_empty() {
        return None;
    }
    let decoded = urlencoding::decode(raw)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| raw.to_string());
    let trimmed = decoded.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn find_human_size_in_html(html_tail: &str) -> Option<u64> {
    let mut pos = 0usize;
    while let Some(gt_rel) = html_tail[pos..].find('>') {
        let text_start = pos + gt_rel + 1;
        let Some(lt_rel) = html_tail[text_start..].find('<') else {
            break;
        };
        let text = html_tail[text_start..text_start + lt_rel].trim();
        if let Some(bytes) = parse_human_byte_size(text) {
            return Some(bytes);
        }
        pos = text_start + lt_rel;
    }
    None
}

pub fn parse_human_byte_size(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    let split_idx = trimmed.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let num_str = trimmed[..split_idx].trim();
    let unit_str = trimmed[split_idx..].trim();
    if num_str.is_empty() || unit_str.is_empty() {
        return None;
    }
    let val: f64 = num_str.parse().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    let mult = match unit_str.to_ascii_lowercase().as_str() {
        "b" | "bytes" => 1.0,
        "kb" | "kib" => 1024.0,
        "mb" | "mib" => 1024.0 * 1024.0,
        "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((val * mult) as u64)
}

pub fn parse_releases_atom(xml: &str, repo_slug: &str) -> Vec<AtomReleaseEntry> {
    let mut entries = Vec::new();
    let mut pos = 0usize;
    while let Some(start_rel) = xml[pos..].find("<entry") {
        let start = pos + start_rel;
        let Some(end_rel) = xml[start..].find("</entry>") else {
            break;
        };
        let block = &xml[start..start + end_rel];
        pos = start + end_rel + 8;

        let Some(href) = extract_xml_attr(block, "link", "href") else {
            continue;
        };
        let Some(tag) = extract_tag_from_path(&href, repo_slug) else {
            continue;
        };
        let title = extract_xml_tag_body(block, "title")
            .map(|s| unescape_html_entities(&s).trim().to_string())
            .unwrap_or_default();
        let published_at = extract_xml_tag_body(block, "updated")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let raw_content = extract_xml_tag_body(block, "content").unwrap_or_default();
        let notes = html_to_plain_text(&unescape_html_entities(&raw_content));
        let full_url = if href.starts_with('/') {
            format!("https://github.com{href}")
        } else {
            href
        };

        entries.push(AtomReleaseEntry {
            tag_name: tag,
            title,
            notes,
            published_at,
            html_url: full_url,
        });
    }
    entries
}

fn extract_xml_attr(block: &str, tag: &str, attr: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let tag_end_rel = block[start..].find('>')?;
    let tag_slice = &block[start..start + tag_end_rel];
    let attr_needle = format!("{attr}=\"");
    let attr_rel = tag_slice.find(&attr_needle)?;
    let val_start = attr_rel + attr_needle.len();
    let val_end_rel = tag_slice[val_start..].find('"')?;
    Some(tag_slice[val_start..val_start + val_end_rel].trim().to_string())
}

fn extract_xml_tag_body(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let gt_rel = block[start..].find('>')?;
    let body_start = start + gt_rel + 1;
    let close = format!("</{tag}>");
    let body_end_rel = block[body_start..].find(&close)?;
    Some(block[body_start..body_start + body_end_rel].to_string())
}

fn unescape_html_entities(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn html_to_plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for c in chars.by_ref() {
                if c == '>' {
                    break;
                }
                tag.push(c);
            }
            let lower = tag.trim().to_ascii_lowercase();
            if lower.starts_with("br")
                || lower.starts_with("/p")
                || lower.starts_with("/div")
                || lower.starts_with("/li")
                || lower.starts_with("/h")
                || lower.starts_with("/tr")
            {
                out.push('\n');
            } else if lower.starts_with("li") {
                out.push_str("• ");
            }
        } else {
            out.push(ch);
        }
    }
    let decoded = unescape_html_entities(&out);
    let mut cleaned_lines = Vec::new();
    let mut empty_run = 0usize;
    for line in decoded.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            empty_run += 1;
            if empty_run <= 1 {
                cleaned_lines.push("");
            }
        } else {
            empty_run = 0;
            cleaned_lines.push(trimmed_end);
        }
    }
    cleaned_lines.join("\n").trim().to_string()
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
    let user_agent = format!("Aria-Music-Player/{}", current_app_version());

    // Build dedicated download clients without a short 20s client-level timeout:
    // 1. System-proxy client first (honours Windows/macOS system proxy when configured, direct otherwise)
    // 2. Direct client (bypasses stale/broken system proxy)
    // 3. Fresh HTTP/1.1 client (avoids HTTP/2 or pooled-connection stalls)
    let mut download_clients: Vec<(&'static str, reqwest::Client)> = Vec::new();
    if let Ok(c) = crate::http_utils::build_system_proxy_client(Duration::from_secs(12), None) {
        download_clients.push(("system-proxy", c));
    }
    if let Ok(c) = crate::http_utils::build_direct_client(Duration::from_secs(12), None) {
        download_clients.push(("direct", c));
    }
    if let Ok(c) = crate::http_utils::build_fresh_http1_client(Duration::from_secs(12), None) {
        download_clients.push(("http1-direct", c));
    }
    if download_clients.is_empty() {
        download_clients.push(("primary", client.clone()));
    }

    let mut last_err = String::new();
    let mut downloaded = false;

    for (label, dl_client) in download_clients {
        let resp = match dl_client
            .get(url)
            .header("User-Agent", &user_agent)
            .header("Accept", "application/octet-stream, */*")
            .timeout(Duration::from_secs(300))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("下载更新安装包失败 ({label}): {e}");
                continue;
            }
        };

        if !resp.status().is_success() {
            last_err = format!("下载更新包返回 HTTP {} ({label})", resp.status());
            continue;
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
        let mut stream_err: Option<String> = None;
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
                    stream_err = Some(format!("下载流中断 ({label}): {e}"));
                    break;
                }
            }
        }

        if let Some(err) = stream_err {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            last_err = err;
            continue;
        }

        if let Err(e) = file.flush().await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("刷新安装包缓存失败: {e}"));
        }
        drop(file);

        if written < 32 * 1024 {
            let _ = tokio::fs::remove_file(&part_path).await;
            last_err = format!("下载的安装包体积异常 ({written} bytes, {label})");
            continue;
        }

        if let Some(exp) = expected_len {
            if exp > 0 && written != exp {
                let _ = tokio::fs::remove_file(&part_path).await;
                last_err = format!("安装包下载不完整 ({written} / {exp} bytes, {label})");
                continue;
            }
        }

        downloaded = true;
        break;
    }

    if !downloaded {
        return Err(if last_err.is_empty() {
            "下载更新安装包失败".to_string()
        } else {
            last_err
        });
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

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if is_msi {
            std::process::Command::new("msiexec")
                .arg("/i")
                .arg(path)
                .spawn()
                .map_err(|e| format!("启动 MSI 安装程序失败: {e}"))?;
        } else {
            // Use `cmd /C start "" <path>` so Windows launches via ShellExecute,
            // properly triggering UAC elevation instead of failing with os error 740.
            std::process::Command::new("cmd")
                .args(["/C", "start", ""])
                .arg(path)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("启动 Setup 安装程序失败: {e}"))?;
        }
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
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
