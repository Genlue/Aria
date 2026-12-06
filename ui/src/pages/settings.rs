use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen_futures::JsFuture;

use crate::components::pagination_bar::{page_bounds, ListPaginationBar};
use crate::state::{accent_label_static, normalize_accent_static, PlayerState, ACCENT_PRESETS};
use crate::tauri_bridge;
use crate::types::{
    default_lyric_active_scale, default_lyric_align, default_lyric_blur_strength,
    default_lyric_dim_strength, default_lyric_font_size, default_lyric_line_gap,
    default_webdav_remote_path, default_webdav_url, format_bytes, source_label,
    BackupApplySummary, BackupImportMode, BackupInspectResult, BackupScopeSelection,
    CachedAudioEntry, WebDavConfig,
};

fn format_epoch_ts(secs: u64) -> String {
    if secs == 0 {
        return "未知时间".to_string();
    }
    let d = js_sys::Date::new(&(secs as f64 * 1000.0).into());
    let y = d.get_full_year();
    let m = d.get_month() + 1;
    let day = d.get_date();
    let hh = d.get_hours();
    let mm = d.get_minutes();
    format!("{y:04}-{m:02}-{day:02} {hh:02}:{mm:02}")
}

fn backup_download_filename() -> String {
    let d = js_sys::Date::new_0();
    let y = d.get_full_year();
    let m = d.get_month() + 1;
    let day = d.get_date();
    format!("aria-backup-{y:04}{m:02}{day:02}.json")
}

fn format_inspect_summary(info: &BackupInspectResult) -> String {
    let mut parts = Vec::new();
    if info.has_sources {
        parts.push(format!("自定义音源 {} 个", info.sources_count));
    }
    if info.has_settings {
        if info.has_webdav_credentials {
            parts.push("配置文件（含 WebDAV 凭证）".to_string());
        } else {
            parts.push("配置文件".to_string());
        }
    }
    if info.has_playlists {
        parts.push(format!(
            "自建歌单 {} 个（共 {} 首）",
            info.playlists_count, info.playlist_tracks_count
        ));
    }
    if info.has_quick_playlists {
        parts.push(format!("快捷歌单 {} 个", info.quick_playlists_count));
    }
    if info.has_favorites {
        parts.push(format!("我的收藏 {} 首", info.favorites_count));
    }
    let content = if parts.is_empty() {
        "未检测到有效数据".to_string()
    } else {
        parts.join(" · ")
    };
    let time_str = if info.exported_at > 0 {
        format!("导出时间：{}", format_epoch_ts(info.exported_at))
    } else {
        String::new()
    };
    let ver_str = if !info.app_version.is_empty() {
        format!("来自 Aria v{}", info.app_version)
    } else {
        String::new()
    };
    let meta = [ver_str, time_str]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ｜ ");
    if meta.is_empty() {
        content
    } else {
        format!("{content}\n{meta}")
    }
}

fn format_apply_summary(summary: &BackupApplySummary, mode: BackupImportMode) -> String {
    let mode_label = match mode {
        BackupImportMode::Merge => "合并去重",
        BackupImportMode::Replace => "覆盖替换",
    };
    let mut parts = Vec::new();
    if summary.imported_sources > 0 || summary.total_sources > 0 {
        parts.push(format!(
            "自定义音源：处理 {} 个（当前共 {} 个）",
            summary.imported_sources, summary.total_sources
        ));
    }
    if summary.applied_settings {
        parts.push("配置文件：已应用".to_string());
    }
    if summary.imported_playlists > 0 || summary.total_playlists > 0 {
        parts.push(format!(
            "歌单：更新/导入 {} 个（当前共 {} 个）",
            summary.imported_playlists, summary.total_playlists
        ));
    }
    if summary.imported_quick_playlists > 0 || summary.total_quick_playlists > 0 {
        parts.push(format!(
            "快捷歌单：同步 {} 个（当前共 {} 个）",
            summary.imported_quick_playlists, summary.total_quick_playlists
        ));
    }
    if summary.imported_favorites > 0 || summary.total_favorites > 0 {
        parts.push(format!(
            "收藏：导入 {} 首（当前共 {} 首）",
            summary.imported_favorites, summary.total_favorites
        ));
    }
    if parts.is_empty() {
        format!("已完成{mode_label}恢复（无新增变更）")
    } else {
        format!("已完成{mode_label}恢复：{}", parts.join(" · "))
    }
}

#[derive(Clone, Copy)]
struct BackupTabSignals {
    scope_sources: RwSignal<bool>,
    scope_settings: RwSignal<bool>,
    scope_playlists: RwSignal<bool>,
    scope_quick_playlists: RwSignal<bool>,
    scope_favorites: RwSignal<bool>,
    import_mode: RwSignal<String>,
    include_credentials: RwSignal<bool>,
    preserve_credentials: RwSignal<bool>,
    local_path: RwSignal<String>,
    path_disclosure_open: RwSignal<bool>,
    picked_file: RwSignal<Option<(String, String, BackupInspectResult)>>,
    local_feedback: RwSignal<Option<(Tone, String, String)>>,
    local_busy: RwSignal<bool>,
    webdav_url: RwSignal<String>,
    webdav_username: RwSignal<String>,
    webdav_password: RwSignal<String>,
    webdav_remote_path: RwSignal<String>,
    show_password: RwSignal<bool>,
    webdav_feedback: RwSignal<Option<(Tone, String, String)>>,
    webdav_busy: RwSignal<Option<&'static str>>,
}

impl BackupTabSignals {
    fn new(state: PlayerState) -> Self {
        let s = state.settings.get_untracked();
        let url = if s.webdav_url.trim().is_empty() {
            default_webdav_url()
        } else {
            s.webdav_url
        };
        let remote = if s.webdav_remote_path.trim().is_empty() {
            default_webdav_remote_path()
        } else {
            s.webdav_remote_path
        };
        Self {
            scope_sources: RwSignal::new(true),
            scope_settings: RwSignal::new(true),
            scope_playlists: RwSignal::new(true),
            scope_quick_playlists: RwSignal::new(true),
            scope_favorites: RwSignal::new(true),
            import_mode: RwSignal::new("merge".to_string()),
            include_credentials: RwSignal::new(false),
            preserve_credentials: RwSignal::new(true),
            local_path: RwSignal::new(String::new()),
            path_disclosure_open: RwSignal::new(false),
            picked_file: RwSignal::new(None),
            local_feedback: RwSignal::new(None),
            local_busy: RwSignal::new(false),
            webdav_url: RwSignal::new(url),
            webdav_username: RwSignal::new(s.webdav_username),
            webdav_password: RwSignal::new(s.webdav_password),
            webdav_remote_path: RwSignal::new(remote),
            show_password: RwSignal::new(false),
            webdav_feedback: RwSignal::new(None),
            webdav_busy: RwSignal::new(None),
        }
    }

    fn current_scopes(self) -> BackupScopeSelection {
        BackupScopeSelection {
            sources: self.scope_sources.get_untracked(),
            settings: self.scope_settings.get_untracked(),
            playlists: self.scope_playlists.get_untracked(),
            quick_playlists: self.scope_quick_playlists.get_untracked(),
            favorites: self.scope_favorites.get_untracked(),
        }
    }

    fn any_scope_selected(self) -> bool {
        self.scope_sources.get()
            || self.scope_settings.get()
            || self.scope_playlists.get()
            || self.scope_quick_playlists.get()
            || self.scope_favorites.get()
    }

    fn current_mode(self) -> BackupImportMode {
        if self.import_mode.get_untracked() == "replace" {
            BackupImportMode::Replace
        } else {
            BackupImportMode::Merge
        }
    }

    fn current_webdav_config(self) -> WebDavConfig {
        WebDavConfig {
            url: self.webdav_url.get_untracked(),
            username: self.webdav_username.get_untracked(),
            password: self.webdav_password.get_untracked(),
            remote_path: self.webdav_remote_path.get_untracked(),
        }
    }

    fn sync_webdav_from_settings(self, s: &crate::types::AppSettings) {
        self.webdav_url.set(if s.webdav_url.trim().is_empty() {
            default_webdav_url()
        } else {
            s.webdav_url.clone()
        });
        self.webdav_username.set(s.webdav_username.clone());
        self.webdav_password.set(s.webdav_password.clone());
        self.webdav_remote_path
            .set(if s.webdav_remote_path.trim().is_empty() {
                default_webdav_remote_path()
            } else {
                s.webdav_remote_path.clone()
            });
    }
}

const SETTINGS_SEARCH_INDEX: &[(&str, &str, &str, &str)] = &[
    ("general", "常规与音频", "首选音质", "在线播放与下载默认音质 128k 320k flac 无损 Hi-Res flac24bit 24bit"),
    ("general", "常规与音频", "均衡器", "10段 EQ 音效 频段 增益 音频调节"),
    ("general", "常规与音频", "默认搜索音源", "聚合搜索 网易云 酷我 酷狗 QQ音乐 平台"),
    ("general", "常规与音频", "列表每页数量", "列表分页每页曲目数 分页 每页 曲目 数量 搜索结果 收藏 歌单 防卡顿 50"),
    ("general", "常规与音频", "下载目录", "下载路径 本地目录 保存路径 文件夹"),
    ("storage", "缓存与存储", "缓存存放目录", "缓存目录 缓存路径 存放位置 默认应用数据目录 迁移 恢复默认 选择文件夹"),
    ("storage", "缓存与存储", "收藏与歌单下载缓存", "独立下载缓存 无上限 歌曲文件 免解析 取消收藏自动清理 同步未缓存 打开目录"),
    ("storage", "缓存与存储", "自动缓存听过的歌曲", "普通缓存 音频缓存 自动缓存 瞬时起播"),
    ("storage", "缓存与存储", "预缓存队列下一首", "预缓存 切歌零等待 队列下一首"),
    ("storage", "缓存与存储", "清理与淘汰时保留收藏/歌单", "缓存保护 LRU 淘汰 保留收藏"),
    ("storage", "缓存与存储", "普通音频缓存容量上限", "音频缓存上限 普通缓存 MB GB 不限制 LRU"),
    ("storage", "缓存与存储", "空间占用与清理", "音频缓存 歌词缓存 接口缓存 列表缓存 最近播放 清理 打开缓存目录 一键清空"),
    ("appearance", "外观与歌词", "主题外观", "浅色 深色 跟随系统 明暗模式"),
    ("appearance", "外观与歌词", "强调色", "高亮 选中状态 主色 调色板"),
    ("appearance", "外观与歌词", "侧边栏背景", "导航栏 侧栏 随强调色 纯净中性 磨砂渐变"),
    ("appearance", "外观与歌词", "窗口控件样式", "红绿灯 右上角 Windows 三控件 胶囊 最小化 最大化 关闭"),
    ("appearance", "外观与歌词", "玻璃效果", "完整效果 仅模糊 性能优先 折射 毛玻璃 低配 流畅 卡顿"),
    ("appearance", "外观与歌词", "沉浸播放动态背景", "流体弥散 极光潮汐 星云旋涡 声波律动 棱镜折光 动效 背景流动速度 背景动效强度"),
    ("appearance", "外观与歌词", "沉浸播放封面形态", "正方形封面 黑胶唱片 碟片 封面 持久化 重启保持"),
    ("appearance", "外观与歌词", "显示双语歌词翻译", "歌词翻译 双语 外文歌词"),
    ("appearance", "外观与歌词", "歌词字号", "字体大小 16 40 px 翻译缩放"),
    ("appearance", "外观与歌词", "歌词行间距", "行距 纵向留白 8 44 px"),
    ("appearance", "外观与歌词", "当前行放大", "当前歌词 缩放 1.0 1.36"),
    ("appearance", "外观与歌词", "非当前行压暗", "远景歌词 变暗 强度 0 1.5"),
    ("appearance", "外观与歌词", "远景渐进柔焦", "歌词模糊 景深 强度 0 1.5"),
    ("appearance", "外观与歌词", "当前行高度", "歌词垂直位置 封面中心 偏高 偏低 锚点 -0.20 0.30"),
    ("appearance", "外观与歌词", "歌词对齐方式", "左对齐 居中 排版 恢复默认"),
    ("backup", "备份与云同步", "本地备份与恢复", "导出 导入 JSON 歌单 收藏 音源 配置 文件路径 合并去重 覆盖替换"),
    ("backup", "备份与云同步", "备份范围与凭证策略", "自定义音源 配置文件 自建歌单 快捷歌单 我的收藏 WebDAV 账号 密码 包含凭证 保留凭证"),
    ("backup", "备份与云同步", "WebDAV 服务器地址", "坚果云 云端同步 服务地址 URL dav"),
    ("backup", "备份与云同步", "WebDAV 用户名", "坚果云 邮箱 账号 登录"),
    ("backup", "备份与云同步", "WebDAV 应用专用密码", "坚果云 密码 第三方应用 显示密码 凭证"),
    ("backup", "备份与云同步", "WebDAV 云端备份路径", "远程目录 云端文件 Aria aria-backup.json"),
    ("backup", "备份与云同步", "WebDAV 云端同步", "坚果云 WebDAV 保存配置 测试连接 查看云端备份 上传 拉取 同步"),
    ("about", "快捷键与关于", "全局快捷键", "空格 方向键 静音 上一曲 下一曲 音量"),
    ("about", "快捷键与关于", "检查更新与版本", "软件更新 版本号 GitHub Release 一键安装"),
];

const SETTINGS_ACTIVE_TAB_KEY: &str = "aria:settings:active-tab";

fn restore_settings_tab() -> String {
    web_sys::window()
        .and_then(|window| window.session_storage().ok().flatten())
        .and_then(|storage| storage.get_item(SETTINGS_ACTIVE_TAB_KEY).ok().flatten())
        .filter(|tab| {
            matches!(
                tab.as_str(),
                "general" | "storage" | "appearance" | "backup" | "about"
            )
        })
        .unwrap_or_else(|| "general".to_string())
}

fn persist_settings_tab(tab: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.session_storage().ok().flatten())
    {
        let _ = storage.set_item(SETTINGS_ACTIVE_TAB_KEY, tab);
    }
}

fn reset_settings_detail_scroll() {
    if let Some(doc) = web_sys::window().and_then(|window| window.document()) {
        if let Ok(Some(element)) = doc.query_selector(".aria-settings-detail > .l-column__scroll") {
            element.set_scroll_top(0);
        }
    }
}

#[derive(Clone)]
struct SettingsConfirmation {
    description: &'static str,
    confirm_label: &'static str,
    on_confirm: Callback<()>,
}

fn request_settings_confirmation(
    pending: RwSignal<Option<SettingsConfirmation>>,
    description: &'static str,
    confirm_label: &'static str,
    on_confirm: Callback<()>,
) {
    pending.set(Some(SettingsConfirmation {
        description,
        confirm_label,
        on_confirm,
    }));
}

#[component]
fn SettingsConfirmationDialog(pending: RwSignal<Option<SettingsConfirmation>>) -> impl IntoView {
    view! {
        <Dialog
            open=Signal::derive(move || pending.get().is_some())
            title="确认执行此操作？"
            description="此操作可能删除本地数据，请检查操作范围后再确认。"
            width=420
            dismissible=true
            on_close=Callback::new(move |_| pending.set(None))
            actions=Box::new(move || {
                let Some(confirmation) = pending.get() else {
                    return view! { <div></div> }.into_any();
                };
                view! {
                    <Cluster class="aria-settings-actions" end=true>
                        <Button
                            label="取消"
                            variant=ButtonVariant::Plain
                            on_click=Callback::new(move |_| pending.set(None))
                        />
                        <Button
                            label=confirmation.confirm_label
                            variant=ButtonVariant::Danger
                            on_click=Callback::new(move |_| {
                                pending.set(None);
                                confirmation.on_confirm.run(());
                            })
                        />
                    </Cluster>
                }
                .into_any()
            })
        >
            <Stack>
                {move || {
                    pending.get().map(|confirmation| {
                        view! { <div class="aria-muted">{confirmation.description}</div> }
                    })
                }}
            </Stack>
        </Dialog>
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let active_tab = RwSignal::new(restore_settings_tab());
    Effect::new(move |_| {
        persist_settings_tab(&active_tab.get());
    });
    let dl_dir = RwSignal::new(state.settings.get_untracked().download_dir);
    let busy_clearing = RwSignal::new(false);
    let cache_dialog_open = RwSignal::new(false);
    let confirmation = RwSignal::new(None);
    let cache_dialog_tab = RwSignal::new("regular".to_string());
    let cached_entries = RwSignal::new(Vec::<CachedAudioEntry>::new());
    let lib_cached_entries = RwSignal::new(Vec::<CachedAudioEntry>::new());
    let cache_filter = RwSignal::new(String::new());
    let cache_page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());
    let loading_entries = RwSignal::new(false);
    let backup = BackupTabSignals::new(state);
    let webdav_hydrated = RwSignal::new(!state.settings.get_untracked().webdav_username.is_empty());

    // Keep download_dir & WebDAV inputs in sync if settings load asynchronously
    Effect::new(move |_| {
        let s = state.settings.get();
        if dl_dir.get_untracked().is_empty() && !s.download_dir.is_empty() {
            dl_dir.set(s.download_dir.clone());
        }
        if !webdav_hydrated.get_untracked()
            && (!s.webdav_username.is_empty() || !s.webdav_password.is_empty())
        {
            backup.sync_webdav_from_settings(&s);
            webdav_hydrated.set(true);
        }
    });

    // Fetch default local export path once when Settings mounts
    Effect::new(move |_| {
        if backup.local_path.get_untracked().is_empty() {
            spawn_local(async move {
                if let Ok(path) = tauri_bridge::backup_default_export_path().await {
                    if backup.local_path.get_untracked().is_empty() {
                        backup.local_path.set(path);
                    }
                }
            });
        }
    });

    // Refresh cache stats whenever Settings page mounts
    Effect::new(move |_| {
        state.refresh_cache_stats();
    });

    let load_cached_entries = move || {
        loading_entries.set(true);
        spawn_local(async move {
            if let Ok(list) = tauri_bridge::cache_list_entries().await {
                cached_entries.set(list);
            }
            if let Ok(lib_list) = tauri_bridge::cache_library_list_entries().await {
                lib_cached_entries.set(lib_list);
            }
            loading_entries.set(false);
        });
    };

    let filtered_entries = Signal::derive(move || {
        let q = cache_filter.get().trim().to_ascii_lowercase();
        let all = if cache_dialog_tab.get() == "library" {
            lib_cached_entries.get()
        } else {
            cached_entries.get()
        };
        if q.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|e| {
                e.track.name.to_ascii_lowercase().contains(&q)
                    || e.track.artist.to_ascii_lowercase().contains(&q)
                    || e.track.album.to_ascii_lowercase().contains(&q)
                    || e.file_name.to_ascii_lowercase().contains(&q)
            })
            .collect()
    });

    Effect::new(move |_| {
        let _ = cache_dialog_tab.get();
        let _ = cache_filter.get();
        cache_page.set(1);
    });

    let cache_total_items = Signal::derive(move || filtered_entries.with(|v| v.len()));

    let categories = [
        ("general", "常规与音频", "播放音质、默认音源、分页与下载目录", IconName::SLIDERS),
        ("storage", "缓存与存储", "下载缓存、普通音频缓存与空间清理", IconName::HARD_DRIVE),
        ("appearance", "外观与歌词", "主题外观、玻璃效果、背景动效与歌词排版", IconName::PALETTE),
        ("backup", "备份与云同步", "本地 JSON 导入导出与 WebDAV 同步", IconName::CLOUD),
        ("about", "快捷键与关于", "客户端更新与全局快捷键一览", IconName::INFO),
    ];

    view! {
        <Columns>
            <Column width=216 tone=ColumnTone::Subtle aria_label="设置分类">
                <NavGroup>
                    <NavSection label="设置" />
                    {categories.into_iter().map(|(id, label, _, icon)| {
                        let id_sel = id.to_string();
                        let id_click = id.to_string();
                        view! {
                            <NavItem
                                icon=icon
                                label=label
                                selected=Signal::derive(move || active_tab.get() == id_sel)
                                on_click=Callback::new(move |_| {
                                    active_tab.set(id_click.clone());
                                    reset_settings_detail_scroll();
                                })
                            />
                        }
                    }).collect_view()}
                </NavGroup>
            </Column>

            <Column tone=ColumnTone::Plain class="aria-settings-detail" aria_label="设置详情">
                <Stack>
                    {move || {
                        let cur = active_tab.get();
                        let (title, hint) = match cur.as_str() {
                            "storage" => ("缓存与存储", "管理独立下载缓存、试听缓存容量与清理策略"),
                            "appearance" => ("外观与歌词", "主题模式、强调色、液态玻璃效果与沉浸播放排版"),
                            "backup" => ("备份与云同步", "本地 JSON 备份恢复与坚果云 WebDAV 云同步"),
                            "about" => ("快捷键与关于", "软件版本更新检查与全局快捷键说明"),
                            _ => ("常规与音频", "默认播放音质、搜索音源、分页数量与下载目录"),
                        };
                        view! {
                            <div class="aria-column-head">
                                <h1 class="aria-column-head__title">{title}</h1>
                                <p class="aria-column-head__hint">{hint}</p>
                            </div>
                        }
                    }}

                    {move || {
                        let q = state.page_search_query.get();
                        let trimmed = q.trim().to_lowercase();
                        if trimmed.is_empty() {
                            return None;
                        }
                        let matches: Vec<_> = SETTINGS_SEARCH_INDEX
                            .iter()
                            .filter(|(_, cat, title, kw)| {
                                cat.to_lowercase().contains(&trimmed)
                                    || title.to_lowercase().contains(&trimmed)
                                    || kw.to_lowercase().contains(&trimmed)
                            })
                            .copied()
                            .collect();
                        let match_count = matches.len();
                        let badge_label = format!("设置搜索「{}」：{match_count} 项匹配", q.trim());
                        Some(view! {
                            <Card>
                                <Pad>
                                    <Stack>
                                        <Cluster class="aria-settings-actions" between=true>
                                            <Badge
                                                label=badge_label
                                                variant=BadgeVariant::Accent
                                            />
                                            <Chip
                                                label="清除搜索"
                                                icon=IconName::X
                                                size=Size::Sm
                                                on_click=Callback::new(move |_| state.page_search_query.set(String::new()))
                                            />
                                        </Cluster>
                                        {if matches.is_empty() {
                                            view! {
                                                <div class="aria-muted">"未找到匹配的设置项，可尝试搜索「缓存」「音质」「歌词」「WebDAV」等关键词"</div>
                                            }.into_any()
                                        } else {
                                            view! {
                                                <div class="aria-chips">
                                                    {matches.into_iter().map(|(tab_id, cat, title, _)| {
                                                        let tid = tab_id.to_string();
                                                        view! {
                                                            <Chip
                                                                label=format!("{cat} · {title}")
                                                                size=Size::Sm
                                                                selected=active_tab.get() == tab_id
                                                                on_click=Callback::new(move |_| {
                                                                    active_tab.set(tid.clone());
                                                                    reset_settings_detail_scroll();
                                                                })
                                                            />
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </Stack>
                                </Pad>
                            </Card>
                        })
                    }}

                    <Show when=move || active_tab.get() == "general">
                        <GeneralSettingsTab state=state dl_dir=dl_dir />
                    </Show>

                    <Show when=move || active_tab.get() == "storage">
                        <StorageSettingsTab
                            state=state
                            busy_clearing=busy_clearing
                            cache_dialog_open=cache_dialog_open
                            confirmation=confirmation
                            cached_entries=cached_entries
                            lib_cached_entries=lib_cached_entries
                            on_open_cache_dialog=Callback::new(move |tab_name: String| {
                                cache_dialog_tab.set(tab_name);
                                cache_dialog_open.set(true);
                                load_cached_entries();
                            })
                            on_refresh_cache_dialog=Callback::new(move |_| {
                                load_cached_entries();
                            })
                        />
                    </Show>

                    <Show when=move || active_tab.get() == "appearance">
                        <AppearanceSettingsTab state=state />
                    </Show>

                    <Show when=move || active_tab.get() == "backup">
                        <BackupSettingsTab state=state backup=backup dl_dir=dl_dir confirmation=confirmation />
                    </Show>

                    <Show when=move || active_tab.get() == "about">
                        <AboutSettingsTab state=state />
                    </Show>
                </Stack>
            </Column>
        </Columns>

        <Dialog
            open=Signal::derive(move || cache_dialog_open.get())
            title="已缓存歌曲管理"
            description="管理「收藏/歌单下载缓存（独立歌曲文件、无上限）」与「普通音频缓存」"
            width=620
            dismissible=true
            on_close=Callback::new(move |_| cache_dialog_open.set(false))
        >
            <Stack>
                <Tabs
                    tabs=vec![
                        TabItem::new("library", "收藏/歌单下载缓存"),
                        TabItem::new("regular", "普通音频缓存"),
                    ]
                    value=Signal::derive(move || cache_dialog_tab.get())
                    label="缓存类型"
                    on_change=Callback::new(move |t| cache_dialog_tab.set(t))
                />

                <Cluster class="aria-settings-actions">
                    <Fill>
                        <Field
                            value=cache_filter
                            placeholder="筛选歌名、歌手、专辑或文件名..."
                            icon=IconName::SEARCH
                            label="筛选已缓存歌曲"
                            on_input=Callback::new(move |v| cache_filter.set(v))
                        />
                    </Fill>
                    <Button
                        label="全部播放"
                        icon=IconName::PLAY
                        variant=ButtonVariant::Tonal
                        size=Size::Sm
                        disabled=Signal::derive(move || filtered_entries.with(|v| v.is_empty()))
                        on_click=Callback::new(move |_| {
                            let tracks: Vec<_> = filtered_entries
                                .get_untracked()
                                .into_iter()
                                .map(|e| e.track)
                                .collect();
                            state.play_tracks(tracks, 0);
                            cache_dialog_open.set(false);
                        })
                    />
                </Cluster>

                <div class="aria-cache-list">
                    {move || {
                        let is_lib_tab = cache_dialog_tab.get() == "library";
                        if loading_entries.get() {
                            view! {
                                <Center>
                                    <Cluster class="aria-settings-actions">
                                        <Spinner label="加载缓存列表" />
                                        <span class="aria-muted">"正在读取缓存索引..."</span>
                                    </Cluster>
                                </Center>
                            }.into_any()
                        } else {
                            let list = filtered_entries.get();
                            if list.is_empty() {
                                view! {
                                    <Empty
                                        icon=IconName::HARD_DRIVE
                                        title=if is_lib_tab { "暂无下载缓存曲目" } else { "暂无普通缓存曲目" }
                                        desc=if is_lib_tab {
                                            "收藏歌曲或加入歌单后，将自动以独立歌曲文件缓存在此"
                                        } else {
                                            "播放任意在线歌曲后将自动出现在这里"
                                        }
                                    />
                                }.into_any()
                            } else {
                                let ps = page_size.get();
                                let (start, end, _, _) = page_bounds(list.len(), cache_page.get(), ps);
                                let slice: Vec<_> = list[start..end].to_vec();
                                view! {
                                    <div class="l-stack l-stack--2">
                                        {slice.into_iter().map(|entry| {
                                            let track_for_play = entry.track.clone();
                                            let key_for_del = entry.cache_key.clone();
                                            let track_key_for_del = entry.track_key.clone();
                                            let meta_text = if is_lib_tab {
                                                format!(
                                                    "{} · {} · {} · {} · {}",
                                                    entry.track.artist,
                                                    source_label(&entry.track.source),
                                                    entry.actual_quality.to_ascii_uppercase(),
                                                    format_bytes(entry.size_bytes),
                                                    entry.file_name
                                                )
                                            } else {
                                                format!(
                                                    "{} · {} · {} · {} · 已播 {} 次",
                                                    entry.track.artist,
                                                    source_label(&entry.track.source),
                                                    entry.actual_quality.to_ascii_uppercase(),
                                                    format_bytes(entry.size_bytes),
                                                    entry.play_count
                                                )
                                            };
                                            view! {
                                                <div class="aria-queue-item">
                                                    <CoverArt
                                                        src=entry.track.cover_url.clone().unwrap_or_default()
                                                        size=CoverArtSize::Xs
                                                        alt=entry.track.name.clone()
                                                    />
                                                    <div class="aria-queue-item__info">
                                                        <div class="aria-queue-item__name">{entry.track.name.clone()}</div>
                                                        <div class="aria-queue-item__artist">{meta_text}</div>
                                                    </div>
                                                    <Cluster class="aria-settings-actions">
                                                        <IconButton
                                                            icon=IconName::PLAY
                                                            label="播放此缓存曲目"
                                                            size=Size::Sm
                                                            on_click=Callback::new(move |_| {
                                                                state.play_single_track(track_for_play.clone());
                                                            })
                                                        />
                                                        <IconButton
                                                            icon=IconName::TRASH
                                                            label="删除此条缓存"
                                                            size=Size::Sm
                                                            on_click=Callback::new(move |_| {
                                                                let ck = key_for_del.clone();
                                                                let tk = track_key_for_del.clone();
                                                                spawn_local(async move {
                                                                    if is_lib_tab {
                                                                        match tauri_bridge::cache_library_remove_entry(&tk).await {
                                                                            Ok(stats) => {
                                                                                state.cache_stats.set(stats);
                                                                                lib_cached_entries.update(|all| all.retain(|x| x.track_key != tk));
                                                                                state.library_cached_keys.update(|k| { k.remove(&tk); });
                                                                                state.refresh_cache_stats();
                                                                                toast("已删除该曲目下载缓存");
                                                                            }
                                                                            Err(e) => {
                                                                                toast_with(format!("删除失败：{e}"), Tone::Danger, None);
                                                                            }
                                                                        }
                                                                    } else {
                                                                        match tauri_bridge::cache_remove_entry(&ck).await {
                                                                            Ok(stats) => {
                                                                                state.cache_stats.set(stats);
                                                                                cached_entries.update(|all| all.retain(|x| x.cache_key != ck));
                                                                                state.cached_keys.update(|k| { k.remove(&tk); });
                                                                                state.refresh_cache_stats();
                                                                                toast("已删除该曲目缓存");
                                                                            }
                                                                            Err(e) => {
                                                                                toast_with(format!("删除失败：{e}"), Tone::Danger, None);
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                            })
                                                        />
                                                    </Cluster>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }
                        }
                    }}
                </div>

                <ListPaginationBar
                    page=cache_page
                    total_items=cache_total_items
                    page_size=page_size
                />

                <div class="c-dialog__actions">
                    <Button
                        label="关闭"
                        variant=ButtonVariant::Primary
                        on_click=Callback::new(move |_| cache_dialog_open.set(false))
                    />
                </div>
            </Stack>
        </Dialog>

        <SettingsConfirmationDialog pending=confirmation />
    }
}

#[component]
fn GeneralSettingsTab(state: PlayerState, dl_dir: RwSignal<String>) -> impl IntoView {
    let quality_opts = vec![
        SelectOption::new("128k", "标准音质 (128 kbps)"),
        SelectOption::new("320k", "高品质 (320 kbps)"),
        SelectOption::new("flac", "无损音质 (FLAC)"),
        SelectOption::new("flac24bit", "Hi-Res 音质 (FLAC 24bit)"),
    ];

    let source_opts = vec![
        SelectOption::new("all", "聚合搜索 (全部平台)"),
        SelectOption::new("wy", "网易云音乐"),
        SelectOption::new("kw", "酷我音乐"),
        SelectOption::new("kg", "酷狗音乐"),
        SelectOption::new("tx", "QQ音乐"),
    ];

    view! {
        <Stack>
            <SectionTitle>"播放与音源"</SectionTitle>
            <Card>
                <Row label="首选音质" hint="在线播放与下载默认音质">
                    <Select
                        options=quality_opts
                        value=Signal::derive(move || state.settings.get().quality)
                        label="首选音质"
                        width=210
                        on_change=Callback::new(move |q| {
                            let mut next = state.settings.get_untracked();
                            next.quality = q;
                            state.apply_settings(next);
                            toast("已更新默认音质");
                        })
                    />
                </Row>
                <Row label="均衡器" hint="使用 10 段均衡器实时调整各频段增益">
                    <Button
                        label="打开均衡器"
                        icon=IconName::SLIDERS
                        variant=ButtonVariant::Tonal
                        on_click=Callback::new(move |_| state.eq_open.set(true))
                    />
                </Row>
                <Row label="默认搜索音源" hint="聚合搜索或指定单一平台">
                    <Select
                        options=source_opts
                        value=Signal::derive(move || state.settings.get().default_source)
                        label="默认搜索音源"
                        width=210
                        on_change=Callback::new(move |s| {
                            let mut next = state.settings.get_untracked();
                            next.default_source = s;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row
                    label="列表每页数量"
                    hint="用于搜索结果及支持分页的列表（默认 50 曲，范围 10–500）"
                >
                    <Cluster class="aria-settings-actions">
                        <div class="aria-chips">
                            {[20u32, 50, 100, 200].into_iter().map(|preset| {
                                view! {
                                    {move || {
                                        let cur = state.settings.get().effective_page_size() as u32;
                                        view! {
                                            <Chip
                                                label=format!("{preset}")
                                                size=Size::Sm
                                                selected=cur == preset
                                                on_click=Callback::new(move |_| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.page_size = preset;
                                                    state.apply_settings(next);
                                                    toast(format!("列表分页已调整为每页 {preset} 曲"));
                                                })
                                            />
                                        }
                                    }}
                                }
                            }).collect_view()}
                        </div>
                        <NumberField
                            value=Signal::derive(move || state.settings.get().effective_page_size() as f64)
                            min=10.0
                            max=500.0
                            step=1.0
                            label="列表每页数量"
                            on_change=Callback::new(move |val: f64| {
                                let clamped = (val.round() as i64).clamp(10, 500) as u32;
                                let mut next = state.settings.get_untracked();
                                if next.page_size != clamped {
                                    next.page_size = clamped;
                                    state.apply_settings(next);
                                    toast(format!("列表分页已调整为每页 {clamped} 曲"));
                                }
                            })
                        />
                        <span class="aria-muted">"曲 / 页"</span>
                    </Cluster>
                </Row>
            </Card>

            <SectionTitle>"下载路径"</SectionTitle>
            <Card>
                <Row label="下载目录" hint="留空使用系统音乐/下载默认目录" wide=true>
                    <Cluster class="aria-settings-actions">
                        <Fill>
                            <Field
                                value=dl_dir
                                placeholder="默认应用下载目录"
                                icon=IconName::FOLDER
                                label="下载目录"
                                on_input=Callback::new(move |v| dl_dir.set(v))
                                on_enter=Callback::new(move |v| {
                                    let mut next = state.settings.get_untracked();
                                    next.download_dir = v;
                                    state.apply_settings(next);
                                    toast_with("下载目录已保存", Tone::Success, None);
                                })
                            />
                        </Fill>
                        <Button
                            label="保存"
                            variant=ButtonVariant::Tonal
                            size=Size::Sm
                            on_click=Callback::new(move |_| {
                                let mut next = state.settings.get_untracked();
                                next.download_dir = dl_dir.get_untracked();
                                state.apply_settings(next);
                                toast_with("下载目录已保存", Tone::Success, None);
                            })
                        />
                    </Cluster>
                </Row>
            </Card>
        </Stack>
    }
}

#[component]
fn StorageSettingsTab(
    state: PlayerState,
    busy_clearing: RwSignal<bool>,
    cache_dialog_open: RwSignal<bool>,
    confirmation: RwSignal<Option<SettingsConfirmation>>,
    cached_entries: RwSignal<Vec<CachedAudioEntry>>,
    lib_cached_entries: RwSignal<Vec<CachedAudioEntry>>,
    on_open_cache_dialog: Callback<String>,
    on_refresh_cache_dialog: Callback<()>,
) -> impl IntoView {
    let cache_limit_opts = vec![
        SelectOption::new("256", "256 MB"),
        SelectOption::new("512", "512 MB"),
        SelectOption::new("1024", "1 GB (推荐)"),
        SelectOption::new("2048", "2 GB"),
        SelectOption::new("5120", "5 GB"),
        SelectOption::new("0", "不限制容量"),
    ];

    let cache_dir_input = RwSignal::new(state.settings.get_untracked().cache_dir);
    let cache_relocating = RwSignal::new(false);

    // Fill in the saved custom root once settings finish loading asynchronously.
    Effect::new(move |_| {
        let saved = state.settings.get().cache_dir;
        if cache_dir_input.get_untracked().is_empty() && !saved.is_empty() {
            cache_dir_input.set(saved);
        }
    });

    let apply_cache_location = Callback::new(move |target: Option<String>| {
        if cache_relocating.get_untracked() {
            return;
        }
        let target = target
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        cache_relocating.set(true);
        spawn_local(async move {
            match tauri_bridge::cache_set_location(target.as_deref()).await {
                Ok(res) => {
                    state.settings.update(|s| s.cache_dir = res.custom_cache_dir.clone());
                    cache_dir_input.set(res.custom_cache_dir.clone());
                    state.refresh_cache_stats();
                    if res.failed_files > 0 {
                        toast_with(
                            format!(
                                "已切换缓存位置：迁移 {} 个文件，{} 个失败（可能在占用中，下次启动会自动识别）",
                                res.moved_files, res.failed_files
                            ),
                            Tone::Warning,
                            None,
                        );
                    } else if res.custom_cache_dir.is_empty() {
                        toast_with(
                            format!("已恢复默认缓存位置，迁移 {} 个文件", res.moved_files),
                            Tone::Success,
                            None,
                        );
                    } else {
                        toast_with(
                            format!("缓存位置已更新，已迁移 {} 个文件", res.moved_files),
                            Tone::Success,
                            None,
                        );
                    }
                }
                Err(e) => {
                    toast_with(format!("切换缓存位置失败：{e}"), Tone::Danger, None);
                }
            }
            cache_relocating.set(false);
        });
    });

    let run_clear = move |scope: &'static str, ok_msg: &'static str| {
        if busy_clearing.get_untracked() {
            return;
        }
        busy_clearing.set(true);
        let protect = state.settings.get_untracked().protect_favorite_cache;
        spawn_local(async move {
            match tauri_bridge::cache_clear(scope, Some(protect)).await {
                Ok(stats) => {
                    let kept_audio = stats.audio_count;
                    state.cache_stats.set(stats);
                    if scope == "library_downloads" {
                        lib_cached_entries.set(Vec::new());
                        state.library_cached_keys.update(|k| k.clear());
                        state.refresh_cache_stats();
                        toast_with(ok_msg, Tone::Success, None);
                    } else {
                        if scope == "audio" || scope == "all" {
                            if kept_audio == 0 {
                                cached_entries.set(Vec::new());
                            }
                            state.refresh_cache_stats();
                            if cache_dialog_open.get_untracked() {
                                on_refresh_cache_dialog.run(());
                            }
                        }
                        if protect && (scope == "audio" || scope == "all") && kept_audio > 0 {
                            toast_with(
                                format!("{ok_msg}（已保留 {kept_audio} 首收藏/歌单普通缓存）"),
                                Tone::Success,
                                None,
                            );
                        } else {
                            toast_with(ok_msg, Tone::Success, None);
                        }
                    }
                }
                Err(e) => {
                    toast_with(format!("清理失败：{e}"), Tone::Danger, None);
                }
            }
            busy_clearing.set(false);
        });
    };

    view! {
        <Stack>
            <SectionTitle>"缓存位置"</SectionTitle>
            <Card>
                <Row
                    label="缓存存放目录"
                    hint="更换位置时会把普通缓存与收藏/歌单下载缓存整体迁移过去，无需重新下载；留空表示使用默认应用数据目录"
                    wide=true
                >
                    <Cluster class="aria-settings-actions">
                        <Fill>
                            <Field
                                value=cache_dir_input
                                placeholder="默认应用数据目录"
                                icon=IconName::FOLDER
                                label="缓存存放目录"
                                disabled=Signal::derive(move || cache_relocating.get())
                                on_input=Callback::new(move |v| cache_dir_input.set(v))
                                on_enter=Callback::new(move |v| apply_cache_location.run(Some(v)))
                            />
                        </Fill>
                        <Button
                            label="选择文件夹"
                            icon=IconName::FOLDER_OPEN
                            variant=ButtonVariant::Secondary
                            size=Size::Sm
                            disabled=Signal::derive(move || cache_relocating.get())
                            on_click=Callback::new(move |_| {
                                spawn_local(async move {
                                    match tauri_bridge::cache_pick_location().await {
                                        Ok(Some(path)) => cache_dir_input.set(path),
                                        Ok(None) => {}
                                        Err(e) => {
                                            toast_with(
                                                format!("无法打开文件夹选择器：{e}"),
                                                Tone::Warning,
                                                None,
                                            );
                                        }
                                    }
                                });
                            })
                        />
                        {move || {
                            let busy = cache_relocating.get();
                            view! {
                                <Button
                                    label=if busy { "迁移中..." } else { "应用" }
                                    variant=ButtonVariant::Tonal
                                    size=Size::Sm
                                    disabled=busy
                                    on_click=Callback::new(move |_| {
                                        apply_cache_location.run(Some(cache_dir_input.get_untracked()));
                                    })
                                />
                            }
                        }}
                        <Button
                            label="恢复默认"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            disabled=Signal::derive(move || cache_relocating.get())
                            on_click=Callback::new(move |_| apply_cache_location.run(None))
                        />
                    </Cluster>
                </Row>
                {move || {
                    let stats = state.cache_stats.get();
                    let dir = stats.cache_dir.clone();
                    let lib_dir = stats.library_download_dir.clone();
                    (!dir.is_empty()).then(|| view! {
                        <Pad>
                            <div class="aria-muted aria-cache-dir" title=dir.clone()>
                                {format!("普通缓存：{dir}")}
                            </div>
                            {(!lib_dir.is_empty()).then(|| view! {
                                <div class="aria-muted aria-cache-dir" title=lib_dir.clone()>
                                    {format!("收藏/歌单缓存：{lib_dir}")}
                                </div>
                            })}
                        </Pad>
                    })
                }}
            </Card>

            <SectionTitle>"收藏与歌单下载缓存（独立无上限）"</SectionTitle>
            <Card>
                <Row
                    label="开启收藏/歌单下载缓存"
                    hint="收藏或加入歌单的歌曲以独立歌曲文件缓存在本地，无容量上限、不自动清理，播放时直接调用文件免解析；仅在取消收藏且不在任何歌单时自动删除"
                >
                    <Switch
                        checked=Signal::derive(move || state.settings.get().library_download_cache_enabled)
                        label="开启收藏/歌单下载缓存"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.library_download_cache_enabled = v;
                            state.apply_settings(next);
                            state.refresh_cache_stats();
                            toast(if v {
                                "已开启收藏/歌单下载缓存"
                            } else {
                                "已关闭收藏/歌单下载缓存"
                            });
                        })
                    />
                </Row>
                <Row
                    label="下载缓存歌曲文件"
                    hint="独立于普通音频缓存，不受缓存容量上限与一键清理影响"
                >
                    <Cluster class="aria-settings-actions">
                        {move || {
                            let s = state.cache_stats.get();
                            view! {
                                <Badge
                                    label=format!("{} 首 · {}（无上限）", s.library_download_count, format_bytes(s.library_download_bytes))
                                    variant=BadgeVariant::Accent
                                />
                            }
                        }}
                        {move || {
                            let syncing = state.syncing_library_cache.get();
                            let enabled = state.settings.get().library_download_cache_enabled;
                            view! {
                                <Button
                                    label=if syncing { "同步中..." } else { "同步未缓存" }
                                    icon=IconName::DOWNLOAD
                                    variant=ButtonVariant::Tonal
                                    size=Size::Sm
                                    disabled=syncing || !enabled
                                    on_click=Callback::new(move |_| state.sync_all_library_download_cache())
                                />
                            }
                        }}
                        <Button
                            label="管理"
                            icon=IconName::LIST
                            variant=ButtonVariant::Secondary
                            size=Size::Sm
                            on_click=Callback::new(move |_| on_open_cache_dialog.run("library".to_string()))
                        />
                        <Button
                            label="打开目录"
                            icon=IconName::FOLDER_OPEN
                            variant=ButtonVariant::Secondary
                            size=Size::Sm
                            on_click=Callback::new(move |_| {
                                spawn_local(async move {
                                    if let Err(e) = tauri_bridge::cache_library_open_dir().await {
                                        toast_with(format!("无法打开目录：{e}"), Tone::Warning, None);
                                    }
                                });
                            })
                        />
                    </Cluster>
                </Row>
                {move || {
                    let dir = state.cache_stats.get().library_download_dir;
                    (!dir.is_empty()).then(|| view! {
                        <Pad>
                            <Cluster class="aria-settings-actions" between=true>
                                <div class="aria-muted aria-cache-dir" title=dir.clone()>
                                    {format!("歌曲文件目录：{dir}")}
                                </div>
                                <Button
                                    label="手动清空下载缓存"
                                    variant=ButtonVariant::Plain
                                    size=Size::Sm
                                    disabled=Signal::derive(move || {
                                        busy_clearing.get()
                                            || state.cache_stats.with(|s| s.library_download_count == 0)
                                    })
                                    on_click=Callback::new(move |_| {
                                        request_settings_confirmation(
                                            confirmation,
                                            "将删除全部收藏与歌单下载缓存，之后播放时需要重新下载。此操作无法撤销。",
                                            "清空下载缓存",
                                            Callback::new(move |_| {
                                                run_clear("library_downloads", "已手动清空收藏/歌单下载缓存");
                                            }),
                                        );
                                    })
                                />
                            </Cluster>
                        </Pad>
                    })
                }}
            </Card>

            <SectionTitle>"普通缓存策略"</SectionTitle>
            <Card>
                <Row
                    label="自动缓存听过的歌曲"
                    hint="普通在线试听的歌曲与歌词自动保存到本地缓存，再次播放免重新解析、瞬时起播"
                >
                    <Switch
                        checked=Signal::derive(move || state.settings.get().cache_enabled)
                        label="自动缓存听过的歌曲"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.cache_enabled = v;
                            state.apply_settings(next);
                            state.refresh_cache_stats();
                            toast(if v { "已开启自动缓存" } else { "已暂停自动缓存" });
                        })
                    />
                </Row>
                <Row
                    label="预缓存队列下一首"
                    hint="当前歌曲播放时静默缓存队列下一首音频与歌词，切歌零等待"
                >
                    <Switch
                        checked=Signal::derive(move || state.settings.get().prefetch_next)
                        label="预缓存队列下一首"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.prefetch_next = v;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row
                    label="清理与淘汰时保留收藏/歌单"
                    hint="开启后，清理普通音频缓存或触发容量淘汰时优先保护「我喜欢的音乐」和自建歌单的普通缓存"
                >
                    <Switch
                        checked=Signal::derive(move || state.settings.get().protect_favorite_cache)
                        label="清理与淘汰时保留收藏/歌单"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.protect_favorite_cache = v;
                            state.apply_settings(next);
                            toast(if v {
                                "已开启收藏与歌单缓存保护"
                            } else {
                                "已关闭收藏缓存保护"
                            });
                        })
                    />
                </Row>
                <Row
                    label="普通音频缓存容量上限"
                    hint="超出上限时仅按最近最少播放 (LRU) 淘汰普通缓存，不影响收藏/歌单下载缓存"
                >
                    <Select
                        options=cache_limit_opts
                        value=Signal::derive(move || state.settings.get().cache_max_mb.to_string())
                        label="普通音频缓存容量上限"
                        width=210
                        on_change=Callback::new(move |val: String| {
                            if let Ok(mb) = val.parse::<u64>() {
                                let mut next = state.settings.get_untracked();
                                next.cache_max_mb = mb;
                                state.apply_settings(next);
                                state.refresh_cache_stats();
                                toast("已更新缓存容量上限");
                            }
                        })
                    />
                </Row>
            </Card>

            <SectionTitle>"普通缓存占用与清理"</SectionTitle>
            <Card>
                <Pad>
                    <Stack>
                        {move || {
                            let stats = state.cache_stats.get();
                            let pct = if stats.max_bytes > 0 {
                                ((stats.audio_bytes as f64 / stats.max_bytes as f64) * 100.0)
                                    .clamp(0.0, 100.0)
                            } else {
                                0.0
                            };
                            let cap_label = if stats.max_bytes > 0 {
                                format!("{} / {}", format_bytes(stats.total_bytes), format_bytes(stats.max_bytes))
                            } else {
                                format!("{}（无上限）", format_bytes(stats.total_bytes))
                            };
                            view! {
                                <div class="aria-cache-meter">
                                    <Cluster class="aria-settings-actions" between=true>
                                        <Cluster class="aria-settings-actions">
                                            <Icon name=IconName::HARD_DRIVE size=16 />
                                            <strong>"当前普通缓存占用"</strong>
                                        </Cluster>
                                        <span class="aria-mono">{cap_label}</span>
                                    </Cluster>
                                    {(stats.max_bytes > 0).then(|| view! {
                                        <Progress
                                            value=pct
                                            max=100.0
                                            label="普通缓存空间占用"
                                        />
                                    })}
                                    {(!stats.cache_dir.is_empty()).then(|| view! {
                                        <div class="aria-muted aria-cache-dir" title=stats.cache_dir.clone()>
                                            {format!("普通缓存路径：{}", stats.cache_dir)}
                                        </div>
                                    })}
                                </div>
                            }
                        }}
                    </Stack>
                </Pad>

                <Row
                    label="普通音频缓存"
                    hint="包含普通试听自动缓存的音频文件（受容量上限限制）"
                >
                    <Cluster class="aria-settings-actions">
                        {move || {
                            let s = state.cache_stats.get();
                            view! {
                                <Badge
                                    label=format!("{} 首 · {}", s.audio_count, format_bytes(s.audio_bytes))
                                    variant=BadgeVariant::Neutral
                                />
                            }
                        }}
                        <Button
                            label="管理"
                            icon=IconName::LIST
                            variant=ButtonVariant::Secondary
                            size=Size::Sm
                            on_click=Callback::new(move |_| on_open_cache_dialog.run("regular".to_string()))
                        />
                        <Button
                            label="清理"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            disabled=Signal::derive(move || {
                                busy_clearing.get() || state.cache_stats.with(|s| s.audio_count == 0)
                            })
                            on_click=Callback::new(move |_| {
                                request_settings_confirmation(
                                    confirmation,
                                    "将清空全部普通音频缓存，已开启缓存保护时会保留收藏与歌单对应的普通缓存。此操作无法撤销。",
                                    "清空音频缓存",
                                    Callback::new(move |_| run_clear("audio", "已清理普通音频缓存")),
                                );
                            })
                        />
                    </Cluster>
                </Row>

                <Row
                    label="歌词缓存"
                    hint="已缓存的逐行歌词与双语翻译文件"
                >
                    <Cluster class="aria-settings-actions">
                        {move || {
                            let s = state.cache_stats.get();
                            view! {
                                <Badge
                                    label=format!("{} 份 · {}", s.lyric_count, format_bytes(s.lyric_bytes))
                                    variant=BadgeVariant::Neutral
                                />
                            }
                        }}
                        <Button
                            label="清理"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            disabled=Signal::derive(move || {
                                busy_clearing.get() || state.cache_stats.with(|s| s.lyric_count == 0)
                            })
                            on_click=Callback::new(move |_| {
                                request_settings_confirmation(
                                    confirmation,
                                    "将清空全部已缓存歌词，之后查看歌词时需要重新获取。此操作无法撤销。",
                                    "清空歌词缓存",
                                    Callback::new(move |_| run_clear("lyrics", "已清理歌词缓存")),
                                );
                            })
                        />
                    </Cluster>
                </Row>

                <Row
                    label="接口与列表缓存"
                    hint="榜单、热门歌单与搜索结果的内存加速缓存（刷新后可获取最新榜单）"
                >
                    <Cluster class="aria-settings-actions">
                        {move || {
                            let s = state.cache_stats.get();
                            view! {
                                <Badge
                                    label=format!("{} 项", s.api_entry_count)
                                    variant=BadgeVariant::Neutral
                                />
                            }
                        }}
                        <Button
                            label="清理"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            disabled=Signal::derive(move || {
                                busy_clearing.get() || state.cache_stats.with(|s| s.api_entry_count == 0)
                            })
                            on_click=Callback::new(move |_| run_clear("api", "已清理接口与列表缓存"))
                        />
                    </Cluster>
                </Row>

                <Row
                    label="最近播放记录"
                    hint="清理最近播放历史列表（不影响收藏与自建歌单）"
                >
                    <Cluster class="aria-settings-actions">
                        {move || view! {
                            <Badge
                                label=format!("{} 条记录", state.history.with(|h| h.len()))
                                variant=BadgeVariant::Neutral
                            />
                        }}
                        <Button
                            label="清空历史"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            disabled=Signal::derive(move || state.history.with(|h| h.is_empty()))
                            on_click=Callback::new(move |_| {
                                request_settings_confirmation(
                                    confirmation,
                                    "将清空全部最近播放记录，收藏与自建歌单不会受到影响。此操作无法撤销。",
                                    "清空历史",
                                    Callback::new(move |_| state.clear_history()),
                                );
                            })
                        />
                    </Cluster>
                </Row>

                <Pad>
                    <Cluster class="aria-settings-actions" between=true>
                        <Cluster class="aria-settings-actions">
                            <Button
                                label="刷新统计"
                                icon=IconName::REFRESH_CW
                                variant=ButtonVariant::Secondary
                                size=Size::Sm
                                on_click=Callback::new(move |_| {
                                    state.refresh_cache_stats();
                                    toast("缓存统计已刷新");
                                })
                            />
                            <Button
                                label="打开缓存目录"
                                icon=IconName::FOLDER_OPEN
                                variant=ButtonVariant::Secondary
                                size=Size::Sm
                                on_click=Callback::new(move |_| {
                                    spawn_local(async move {
                                        if let Err(e) = tauri_bridge::cache_open_dir().await {
                                            toast_with(format!("无法打开目录：{e}"), Tone::Warning, None);
                                        }
                                    });
                                })
                            />
                        </Cluster>
                        <Button
                            label="一键清理全部缓存"
                            icon=IconName::TRASH
                            variant=ButtonVariant::Danger
                            size=Size::Sm
                            disabled=Signal::derive(move || {
                                busy_clearing.get()
                                    || state.cache_stats.with(|s| {
                                        s.audio_count == 0
                                            && s.lyric_count == 0
                                            && s.api_entry_count == 0
                                    })
                            })
                            on_click=Callback::new(move |_| {
                                request_settings_confirmation(
                                    confirmation,
                                    "将清空普通音频、歌词、接口与列表缓存；收藏与歌单下载缓存不会被删除，受保护的普通缓存也会保留。此操作无法撤销。",
                                    "清空全部缓存",
                                    Callback::new(move |_| run_clear("all", "已清空全部缓存")),
                                );
                            })
                        />
                    </Cluster>
                </Pad>
            </Card>
        </Stack>
    }
}

#[component]
fn AppearanceSettingsTab(state: PlayerState) -> impl IntoView {
    let theme_opts = vec![
        SegmentedOption::new("light", "浅色").icon(IconName::SUN),
        SegmentedOption::new("dark", "深色").icon(IconName::MOON),
        SegmentedOption::new("system", "跟随系统").icon(IconName::MONITOR),
    ];

    let swatches: Vec<SwatchItem> = ACCENT_PRESETS
        .iter()
        .map(|&(label, hex)| SwatchItem::new(hex, label))
        .collect();

    // 玻璃效果档位由 GlassDesign 存在 localStorage（glass-design:effects），
    // 这里只维护一份镜像信号驱动 Segmented，刷新时用 effects() 回读。
    let glass_effect = RwSignal::new(effects());

    view! {
        <Stack>
            <SectionTitle>"主题与侧栏"</SectionTitle>
            <Card>
                <Row label="主题外观" hint="自适应 Liquid Glass 折射与调色板">
                    <Segmented
                        options=theme_opts
                        value=Signal::derive(move || state.settings.get().theme_mode)
                        label="主题外观"
                        on_change=Callback::new(move |m| {
                            let mut next = state.settings.get_untracked();
                            next.theme_mode = m;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="强调色" hint="全局高亮与选中状态主色">
                    <Cluster class="aria-settings-actions">
                        <Swatches
                            items=swatches
                            selected=Signal::derive(move || {
                                normalize_accent_static(&state.settings.get().accent_color).to_string()
                            })
                            label="强调色"
                            on_select=Callback::new(move |hex| {
                                let mut next = state.settings.get_untracked();
                                next.accent_color = hex;
                                state.apply_settings(next);
                            })
                        />
                        {move || {
                            let label = accent_label_static(&state.settings.get().accent_color);
                            view! { <Badge label=label variant=BadgeVariant::Neutral /> }
                        }}
                    </Cluster>
                </Row>
                <Row label="侧边栏背景" hint="随深浅模式与强调色自动切换磨砂渐变，或使用纯净中性窗格">
                    <Segmented
                        options=vec![
                            SegmentedOption::new("accent", "随强调色"),
                            SegmentedOption::new("neutral", "纯净中性"),
                        ]
                        value=Signal::derive(move || {
                            if state.settings.get().nav_bg_style == "neutral" {
                                "neutral".to_string()
                            } else {
                                "accent".to_string()
                            }
                        })
                        label="侧边栏背景"
                        on_change=Callback::new(move |style: String| {
                            let mut next = state.settings.get_untracked();
                            next.nav_bg_style = if style == "neutral" {
                                "neutral".to_string()
                            } else {
                                "accent".to_string()
                            };
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="窗口控件样式" hint="可选左上角 macOS 红绿灯，或右上角自绘全局液态玻璃三控件胶囊">
                    <Segmented
                        options=vec![
                            SegmentedOption::new("traffic_lights", "红绿灯（左上）"),
                            SegmentedOption::new("windows", "Windows 胶囊（右上）"),
                        ]
                        value=Signal::derive(move || {
                            if state.settings.get().window_controls_style == "windows" {
                                "windows".to_string()
                            } else {
                                "traffic_lights".to_string()
                            }
                        })
                        label="窗口控件样式"
                        on_change=Callback::new(move |style: String| {
                            let mut next = state.settings.get_untracked();
                            next.window_controls_style = if style == "windows" {
                                "windows".to_string()
                            } else {
                                "traffic_lights".to_string()
                            };
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row
                    label="玻璃效果"
                    hint="完整效果保留 SVG 折射；仅模糊关闭折射只留背景模糊；性能优先改用不透明表面，适合低配设备"
                >
                    <Segmented
                        options=vec![
                            SegmentedOption::new("auto", "完整效果"),
                            SegmentedOption::new("blur", "仅模糊"),
                            SegmentedOption::new("solid", "性能优先"),
                        ]
                        value=Signal::derive(move || glass_effect.get().as_str().to_string())
                        label="玻璃效果"
                        on_change=Callback::new(move |mode: String| {
                            // 非法值保持原状，由 GlassDesign 的稳定值解析统一判断。
                            if let Some(next) = GlassEffects::from_value(&mode) {
                                glass_effect.set(next);
                                save_effects_preference(next);
                            }
                        })
                    />
                </Row>
            </Card>

            <SectionTitle>"歌词排版与动效"</SectionTitle>
            <Card>
                <Row label="显示双语歌词翻译" hint="自动匹配并展示外文歌词翻译">
                    <Switch
                        checked=Signal::derive(move || state.settings.get().show_translation)
                        label="显示歌词翻译"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.show_translation = v;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="歌词字号" hint="调节沉浸播放页歌词主体字号（翻译按比例缩放）">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_font_size)
                            min=16.0
                            max=40.0
                            step=1.0
                            label="歌词字号"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = v.clamp(16.0, 40.0).round();
                                state.settings.update(|s| s.lyric_font_size = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_font_size = v.clamp(16.0, 40.0).round();
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || format!("{:.0} px", state.settings.get().lyric_font_size)}
                        </span>
                    </div>
                </Row>
                <Row label="歌词行间距" hint="调节逐行歌词之间的纵向留白">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_line_gap)
                            min=8.0
                            max=44.0
                            step=2.0
                            label="歌词行间距"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = v.clamp(8.0, 44.0).round();
                                state.settings.update(|s| s.lyric_line_gap = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_line_gap = v.clamp(8.0, 44.0).round();
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || format!("{:.0} px", state.settings.get().lyric_line_gap)}
                        </span>
                    </div>
                </Row>
                <Row label="当前行放大" hint="沉浸播放页当前正在演唱歌词的缩放强调比例">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_active_scale)
                            min=1.0
                            max=1.36
                            step=0.02
                            label="当前行放大"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(1.0, 1.36) * 50.0).round() / 50.0;
                                state.settings.update(|s| s.lyric_active_scale = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_active_scale = (v.clamp(1.0, 1.36) * 50.0).round() / 50.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || {
                                let sc = state.settings.get().lyric_active_scale.clamp(1.0, 1.36);
                                if sc <= 1.005 {
                                    "关闭".to_string()
                                } else {
                                    format!("{:.2}×", sc)
                                }
                            }}
                        </span>
                    </div>
                </Row>
                <Row label="非当前行压暗" hint="远离当前句的歌词逐级压暗，离得越远越暗（0% 为关闭）">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_dim_strength)
                            min=0.0
                            max=1.5
                            step=0.05
                            label="非当前行压暗"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                state.settings.update(|s| s.lyric_dim_strength = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_dim_strength = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || {
                                let d = state.settings.get().lyric_dim_strength.clamp(0.0, 1.5);
                                if d <= 0.01 {
                                    "关闭".to_string()
                                } else {
                                    format!("{:.0}%", d * 100.0)
                                }
                            }}
                        </span>
                    </div>
                </Row>
                <Row label="远景渐进柔焦" hint="邻近行保持清晰，远离当前句的歌词渐进柔焦（0% 为关闭）">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_blur_strength)
                            min=0.0
                            max=1.5
                            step=0.05
                            label="远景渐进柔焦"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                state.settings.update(|s| s.lyric_blur_strength = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_blur_strength = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || {
                                let b = state.settings.get().lyric_blur_strength;
                                if b <= 0.01 {
                                    "关闭".to_string()
                                } else {
                                    format!("{:.0}%", b * 100.0)
                                }
                            }}
                        </span>
                    </div>
                </Row>
                <Row label="当前行高度" hint="调整当前歌词相对封面中心的垂直位置（-20% 至 +30%）">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().lyric_anchor_offset)
                            min=-0.20
                            max=0.30
                            step=0.02
                            label="当前行高度"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(-0.20, 0.30) * 50.0).round() / 50.0;
                                state.settings.update(|s| s.lyric_anchor_offset = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_anchor_offset = (v.clamp(-0.20, 0.30) * 50.0).round() / 50.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || {
                                let offset = state.settings.get().lyric_anchor_offset.clamp(-0.20, 0.30);
                                if offset.abs() < 0.005 {
                                    "居中".to_string()
                                } else {
                                    format!("{:+.0}%", offset * 100.0)
                                }
                            }}
                        </span>
                    </div>
                </Row>
                <Row label="歌词对齐方式" hint="沉浸播放页歌词排版对齐与一键重置">
                    <Cluster class="aria-settings-actions">
                        <Segmented
                            options=vec![
                                SegmentedOption::new("left", "左对齐"),
                                SegmentedOption::new("center", "居中"),
                            ]
                            value=Signal::derive(move || {
                                if state.settings.get().lyric_align == "center" {
                                    "center".to_string()
                                } else {
                                    "left".to_string()
                                }
                            })
                            label="歌词对齐方式"
                            on_change=Callback::new(move |align: String| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_align = if align == "center" {
                                    "center".to_string()
                                } else {
                                    "left".to_string()
                                };
                                state.apply_settings(next);
                            })
                        />
                        <Button
                            label="恢复默认"
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            on_click=Callback::new(move |_| {
                                let mut next = state.settings.get_untracked();
                                next.lyric_font_size = default_lyric_font_size();
                                next.lyric_line_gap = default_lyric_line_gap();
                                next.lyric_blur_strength = default_lyric_blur_strength();
                                next.lyric_align = default_lyric_align();
                                next.lyric_anchor_offset = 0.0;
                                next.lyric_active_scale = default_lyric_active_scale();
                                next.lyric_dim_strength = default_lyric_dim_strength();
                                state.apply_settings(next);
                                toast("已恢复默认歌词样式");
                            })
                        />
                    </Cluster>
                </Row>
            </Card>

            <SectionTitle>"沉浸播放背景"</SectionTitle>
            <Card>
                <Row label="封面显示形态" hint="沉浸播放页的专辑封面样式，选择后会记住并在下次启动时保持">
                    <Segmented
                        options=vec![
                            SegmentedOption::new("square", "正方形封面"),
                            SegmentedOption::new("vinyl", "黑胶唱片"),
                        ]
                        value=Signal::derive(move || {
                            if state.settings.get().np_cover_mode == "vinyl" {
                                "vinyl".to_string()
                            } else {
                                "square".to_string()
                            }
                        })
                        label="沉浸播放封面形态"
                        on_change=Callback::new(move |mode: String| {
                            let mut next = state.settings.get_untracked();
                            next.np_cover_mode = if mode == "vinyl" {
                                "vinyl".to_string()
                            } else {
                                "square".to_string()
                            };
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="沉浸背景流动模式" hint="让沉浸播放页的弥散封面模糊背景持续流动与呼吸">
                    <Switch
                        checked=Signal::derive(move || state.settings.get().np_bg_flow)
                        label="沉浸背景流动模式"
                        on_change=Callback::new(move |v| {
                            let mut next = state.settings.get_untracked();
                            next.np_bg_flow = v;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="沉浸背景动效" hint="选择沉浸播放页流动背景的动效风格">
                    <Segmented
                        options=vec![
                            SegmentedOption::new("fluid", "流体"),
                            SegmentedOption::new("aurora", "极光"),
                            SegmentedOption::new("vortex", "旋涡"),
                            SegmentedOption::new("pulse", "律动"),
                            SegmentedOption::new("prism", "棱镜"),
                        ]
                        value=Signal::derive(move || {
                            match state.settings.get().np_bg_effect.as_str() {
                                "aurora" => "aurora".to_string(),
                                "vortex" => "vortex".to_string(),
                                "pulse" => "pulse".to_string(),
                                "prism" => "prism".to_string(),
                                _ => "fluid".to_string(),
                            }
                        })
                        label="沉浸背景动效"
                        on_change=Callback::new(move |effect: String| {
                            let mut next = state.settings.get_untracked();
                            next.np_bg_flow = true;
                            next.np_bg_effect = effect;
                            state.apply_settings(next);
                        })
                    />
                </Row>
                <Row label="背景动效强度" hint="控制沉浸播放页流动背景的色彩浓度与音频律动幅度">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().np_bg_intensity)
                            min=0.2
                            max=1.8
                            step=0.05
                            label="背景动效强度"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(0.2, 1.8) * 20.0).round() / 20.0;
                                state.settings.update(|s| s.np_bg_intensity = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.np_bg_intensity = (v.clamp(0.2, 1.8) * 20.0).round() / 20.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || format!("{:.0}%", state.settings.get().np_bg_intensity.clamp(0.2, 1.8) * 100.0)}
                        </span>
                    </div>
                </Row>
                <Row label="背景流动速度" hint="控制沉浸播放页流动背景动画的快慢倍率">
                    <div class="aria-settings-slider">
                        <Slider
                            value=Signal::derive(move || state.settings.get().np_bg_speed)
                            min=0.4
                            max=2.5
                            step=0.1
                            label="背景流动速度"
                            on_input=Callback::new(move |v: f64| {
                                let clamped = (v.clamp(0.4, 2.5) * 10.0).round() / 10.0;
                                state.settings.update(|s| s.np_bg_speed = clamped);
                            })
                            on_change=Callback::new(move |v: f64| {
                                let mut next = state.settings.get_untracked();
                                next.np_bg_speed = (v.clamp(0.4, 2.5) * 10.0).round() / 10.0;
                                state.apply_settings(next);
                            })
                        />
                        <span class="aria-settings-slider__val">
                            {move || format!("{:.1}×", state.settings.get().np_bg_speed.clamp(0.4, 2.5))}
                        </span>
                    </div>
                </Row>
            </Card>
        </Stack>
    }
}

#[component]
fn BackupSettingsTab(
    state: PlayerState,
    backup: BackupTabSignals,
    dl_dir: RwSignal<String>,
    confirmation: RwSignal<Option<SettingsConfirmation>>,
) -> impl IntoView {
    let theme = use_context::<Theme>();

    let do_browser_export = move |_| {
        if backup.local_busy.get_untracked() {
            return;
        }
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要导出的内容", Tone::Warning, None);
            return;
        }
        let scopes = backup.current_scopes();
        let include_creds = backup.include_credentials.get_untracked();
        backup.local_busy.set(true);
        spawn_local(async move {
            match tauri_bridge::backup_export_json(&scopes, include_creds).await {
                Ok(json_text) => {
                    let fname = backup_download_filename();
                    match tauri_bridge::trigger_json_download(&fname, &json_text) {
                        Ok(()) => {
                            let bytes = json_text.len() as u64;
                            let msg = format!("已生成备份文件 {fname}（{}）", format_bytes(bytes));
                            backup.local_feedback.set(Some((
                                Tone::Success,
                                "本地导出成功".to_string(),
                                msg.clone(),
                            )));
                            toast_with(msg, Tone::Success, None);
                        }
                        Err(e) => {
                            backup.local_feedback.set(Some((
                                Tone::Warning,
                                "浏览器下载触发失败".to_string(),
                                format!("{e}，可使用下方「通过本地文件路径导出」"),
                            )));
                        }
                    }
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "导出失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(format!("导出失败：{e}"), Tone::Danger, None);
                }
            }
            backup.local_busy.set(false);
        });
    };

    let do_file_export = move |_| {
        if backup.local_busy.get_untracked() {
            return;
        }
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要导出的内容", Tone::Warning, None);
            return;
        }
        let path = backup.local_path.get_untracked();
        let scopes = backup.current_scopes();
        let include_creds = backup.include_credentials.get_untracked();
        backup.local_busy.set(true);
        spawn_local(async move {
            match tauri_bridge::backup_export_to_file(&path, &scopes, include_creds).await {
                Ok(inspect) => {
                    let summary = format_inspect_summary(&inspect);
                    backup.local_feedback.set(Some((
                        Tone::Success,
                        format!("已导出到 {path}"),
                        summary,
                    )));
                    toast_with("已导出备份到本地路径", Tone::Success, None);
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "导出到本地路径失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(format!("导出失败：{e}"), Tone::Danger, None);
                }
            }
            backup.local_busy.set(false);
        });
    };

    let on_file_picked = Callback::new(move |files: Vec<FileItem>| {
        let Some(item) = files.into_iter().next() else {
            backup.picked_file.set(None);
            return;
        };
        let fname = item.name.clone();
        let file = item.file;
        backup.local_busy.set(true);
        spawn_local(async move {
            match JsFuture::from(file.text()).await {
                Ok(js_val) => {
                    let Some(text) = js_val.as_string() else {
                        backup.local_feedback.set(Some((
                            Tone::Danger,
                            "读取文件失败".to_string(),
                            "无法以 UTF-8 文本读取该文件".to_string(),
                        )));
                        backup.local_busy.set(false);
                        return;
                    };
                    match tauri_bridge::backup_inspect_json(&text).await {
                        Ok(inspect) => {
                            backup.picked_file.set(Some((fname, text, inspect)));
                            backup.local_feedback.set(None);
                        }
                        Err(e) => {
                            backup.picked_file.set(None);
                            backup.local_feedback.set(Some((
                                Tone::Danger,
                                "备份文件格式无效".to_string(),
                                e,
                            )));
                        }
                    }
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "读取文件失败".to_string(),
                        format!("{e:?}"),
                    )));
                }
            }
            backup.local_busy.set(false);
        });
    });

    let do_picked_import = move |_| {
        if backup.local_busy.get_untracked() {
            return;
        }
        let Some((fname, json_text, _)) = backup.picked_file.get_untracked() else {
            toast_with("请先选择一个备份 JSON 文件", Tone::Warning, None);
            return;
        };
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要恢复的内容", Tone::Warning, None);
            return;
        }
        let scopes = backup.current_scopes();
        let mode = backup.current_mode();
        let preserve_creds = backup.preserve_credentials.get_untracked();
        backup.local_busy.set(true);
        spawn_local(async move {
            match tauri_bridge::backup_import_json(&json_text, &scopes, mode, preserve_creds).await
            {
                Ok(summary) => {
                    let msg = format_apply_summary(&summary, mode);
                    let next_dl = summary.library.settings.download_dir.clone();
                    let next_settings = summary.library.settings.clone();
                    state
                        .apply_backup_summary(summary, theme, scopes.sources)
                        .await;
                    if scopes.settings {
                        dl_dir.set(next_dl);
                        backup.sync_webdav_from_settings(&next_settings);
                    }
                    backup.local_feedback.set(Some((
                        Tone::Success,
                        format!("已从 {fname} 完成恢复"),
                        msg.clone(),
                    )));
                    toast_with("本地备份恢复成功", Tone::Success, None);
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "导入恢复失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(format!("导入失败：{e}"), Tone::Danger, None);
                }
            }
            backup.local_busy.set(false);
        });
    };

    let do_path_inspect = move |_| {
        if backup.local_busy.get_untracked() {
            return;
        }
        let path = backup.local_path.get_untracked();
        backup.local_busy.set(true);
        spawn_local(async move {
            match tauri_bridge::backup_inspect_file(&path).await {
                Ok(inspect) => {
                    backup.local_feedback.set(Some((
                        Tone::Info,
                        format!("本地文件预览：{path}"),
                        format_inspect_summary(&inspect),
                    )));
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "读取预览失败".to_string(),
                        e,
                    )));
                }
            }
            backup.local_busy.set(false);
        });
    };

    let do_path_import = move |_| {
        if backup.local_busy.get_untracked() {
            return;
        }
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要恢复的内容", Tone::Warning, None);
            return;
        }
        let path = backup.local_path.get_untracked();
        let scopes = backup.current_scopes();
        let mode = backup.current_mode();
        let preserve_creds = backup.preserve_credentials.get_untracked();
        backup.local_busy.set(true);
        spawn_local(async move {
            match tauri_bridge::backup_import_file(&path, &scopes, mode, preserve_creds).await {
                Ok(summary) => {
                    let msg = format_apply_summary(&summary, mode);
                    let next_dl = summary.library.settings.download_dir.clone();
                    let next_settings = summary.library.settings.clone();
                    state
                        .apply_backup_summary(summary, theme, scopes.sources)
                        .await;
                    if scopes.settings {
                        dl_dir.set(next_dl);
                        backup.sync_webdav_from_settings(&next_settings);
                    }
                    backup.local_feedback.set(Some((
                        Tone::Success,
                        format!("已从 {path} 完成恢复"),
                        msg,
                    )));
                    toast_with("从本地路径恢复成功", Tone::Success, None);
                }
                Err(e) => {
                    backup.local_feedback.set(Some((
                        Tone::Danger,
                        "从路径导入失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(format!("导入失败：{e}"), Tone::Danger, None);
                }
            }
            backup.local_busy.set(false);
        });
    };

    let save_webdav_settings = move |_| {
        let mut next = state.settings.get_untracked();
        let cfg = backup.current_webdav_config();
        next.webdav_url = cfg.url.trim().to_string();
        next.webdav_username = cfg.username.trim().to_string();
        next.webdav_password = cfg.password;
        next.webdav_remote_path = if cfg.remote_path.trim().is_empty() {
            default_webdav_remote_path()
        } else {
            cfg.remote_path.trim().to_string()
        };
        state.apply_settings(next);
        toast_with("WebDAV 配置已保存", Tone::Success, None);
    };

    let do_webdav_test = move |_| {
        if backup.webdav_busy.get_untracked().is_some() {
            return;
        }
        let cfg = backup.current_webdav_config();
        backup.webdav_busy.set(Some("test"));
        spawn_local(async move {
            match tauri_bridge::webdav_test(&cfg).await {
                Ok(res) => {
                    let size_note = res
                        .remote_bytes
                        .map(|b| format!("（云端备份大小：{}）", format_bytes(b)))
                        .unwrap_or_default();
                    backup.webdav_feedback.set(Some((
                        Tone::Success,
                        "WebDAV 连接测试通过".to_string(),
                        format!("{}{}", res.message, size_note),
                    )));
                    toast_with("WebDAV 连接测试成功", Tone::Success, None);
                }
                Err(e) => {
                    backup.webdav_feedback.set(Some((
                        Tone::Danger,
                        "WebDAV 连接失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(e, Tone::Danger, None);
                }
            }
            backup.webdav_busy.set(None);
        });
    };

    let do_webdav_inspect = move |_| {
        if backup.webdav_busy.get_untracked().is_some() {
            return;
        }
        let cfg = backup.current_webdav_config();
        backup.webdav_busy.set(Some("inspect"));
        spawn_local(async move {
            match tauri_bridge::webdav_inspect(&cfg).await {
                Ok(inspect) => {
                    backup.webdav_feedback.set(Some((
                        Tone::Info,
                        "云端备份内容概览".to_string(),
                        format_inspect_summary(&inspect),
                    )));
                }
                Err(e) => {
                    backup.webdav_feedback.set(Some((
                        Tone::Warning,
                        "无法读取云端备份".to_string(),
                        e,
                    )));
                }
            }
            backup.webdav_busy.set(None);
        });
    };

    let do_webdav_upload = move |_| {
        if backup.webdav_busy.get_untracked().is_some() {
            return;
        }
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要上传同步的内容", Tone::Warning, None);
            return;
        }
        let cfg = backup.current_webdav_config();
        let scopes = backup.current_scopes();
        let include_creds = backup.include_credentials.get_untracked();
        backup.webdav_busy.set(Some("upload"));
        spawn_local(async move {
            match tauri_bridge::webdav_upload(&cfg, &scopes, include_creds).await {
                Ok(res) => {
                    state.settings.set(res.settings.clone());
                    let desc = format!(
                        "已上传 {} 至 {}\n{}",
                        format_bytes(res.bytes_uploaded as u64),
                        cfg.remote_path,
                        format_inspect_summary(&res.inspect)
                    );
                    backup.webdav_feedback.set(Some((
                        Tone::Success,
                        format!("云端上传完成（{}）", format_epoch_ts(res.synced_at)),
                        desc,
                    )));
                    toast_with("已上传备份到云端", Tone::Success, None);
                }
                Err(e) => {
                    backup.webdav_feedback.set(Some((
                        Tone::Danger,
                        "上传到云端失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(e, Tone::Danger, None);
                }
            }
            backup.webdav_busy.set(None);
        });
    };

    let do_webdav_download = move |_| {
        if backup.webdav_busy.get_untracked().is_some() {
            return;
        }
        if !backup.any_scope_selected() {
            toast_with("请至少勾选一项需要恢复的内容", Tone::Warning, None);
            return;
        }
        let cfg = backup.current_webdav_config();
        let scopes = backup.current_scopes();
        let mode = backup.current_mode();
        let preserve_creds = backup.preserve_credentials.get_untracked();
        backup.webdav_busy.set(Some("download"));
        spawn_local(async move {
            match tauri_bridge::webdav_download(&cfg, &scopes, mode, preserve_creds).await {
                Ok(res) => {
                    let msg = format_apply_summary(&res.summary, mode);
                    let next_dl = res.summary.library.settings.download_dir.clone();
                    let next_settings = res.summary.library.settings.clone();
                    state
                        .apply_backup_summary(res.summary, theme, scopes.sources)
                        .await;
                    if scopes.settings {
                        dl_dir.set(next_dl);
                    }
                    backup.sync_webdav_from_settings(&next_settings);
                    backup.webdav_feedback.set(Some((
                        Tone::Success,
                        format!("云端拉取恢复成功（{}）", format_epoch_ts(res.synced_at)),
                        msg,
                    )));
                    toast_with("已从云端拉取并恢复数据", Tone::Success, None);
                }
                Err(e) => {
                    backup.webdav_feedback.set(Some((
                        Tone::Danger,
                        "从云端拉取恢复失败".to_string(),
                        e.clone(),
                    )));
                    toast_with(e, Tone::Danger, None);
                }
            }
            backup.webdav_busy.set(None);
        });
    };

    let restore_with_confirmation = move |action: Callback<()>| {
        if backup.import_mode.get_untracked() == "replace" {
            request_settings_confirmation(
                confirmation,
                "当前为覆盖替换模式，恢复将以备份内容替换所选模块的现有数据。此操作无法撤销。",
                "确认覆盖恢复",
                action,
            );
        } else {
            action.run(());
        }
    };

    view! {
        <Stack>
            <SectionTitle>"备份范围与恢复策略"</SectionTitle>
            <Card>
                <Pad>
                    <Stack>
                        <Cluster class="aria-settings-actions" between=true>
                            <span class="aria-muted">"选择要导出、上传或恢复的数据模块（支持单独或组合操作）"</span>
                            <Cluster class="aria-settings-actions">
                                <Button
                                    label="全选"
                                    variant=ButtonVariant::Plain
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| {
                                        backup.scope_sources.set(true);
                                        backup.scope_settings.set(true);
                                        backup.scope_playlists.set(true);
                                        backup.scope_quick_playlists.set(true);
                                        backup.scope_favorites.set(true);
                                    })
                                />
                                <Button
                                    label="仅歌单与收藏"
                                    variant=ButtonVariant::Plain
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| {
                                        backup.scope_sources.set(false);
                                        backup.scope_settings.set(false);
                                        backup.scope_playlists.set(true);
                                        backup.scope_quick_playlists.set(true);
                                        backup.scope_favorites.set(true);
                                    })
                                />
                            </Cluster>
                        </Cluster>

                        <div class="aria-backup-scopes">
                            <div class="aria-backup-scope-card">
                                <Checkbox
                                    checked=Signal::derive(move || backup.scope_sources.get())
                                    label="自定义音源"
                                    on_change=Callback::new(move |v| backup.scope_sources.set(v))
                                />
                                <span class="aria-muted">
                                    {move || format!("当前 {} 个 · 含 .js 脚本与主备顺序", state.lx_sources.with(|v| v.len()))}
                                </span>
                            </div>
                            <div class="aria-backup-scope-card">
                                <Checkbox
                                    checked=Signal::derive(move || backup.scope_settings.get())
                                    label="配置文件"
                                    on_change=Callback::new(move |v| backup.scope_settings.set(v))
                                />
                                <span class="aria-muted">"音质、外观主题、歌词排版与缓存策略"</span>
                            </div>
                            <div class="aria-backup-scope-card">
                                <Checkbox
                                    checked=Signal::derive(move || backup.scope_playlists.get())
                                    label="自建歌单"
                                    on_change=Callback::new(move |v| backup.scope_playlists.set(v))
                                />
                                <span class="aria-muted">
                                    {move || format!("当前 {} 个歌单", state.playlists.with(|v| v.len()))}
                                </span>
                            </div>
                            <div class="aria-backup-scope-card">
                                <Checkbox
                                    checked=Signal::derive(move || backup.scope_quick_playlists.get())
                                    label="快捷歌单"
                                    on_change=Callback::new(move |v| backup.scope_quick_playlists.set(v))
                                />
                                <span class="aria-muted">
                                    {move || format!("当前 {} 个已置顶歌单", state.playlists.with(|v| v.iter().filter(|p| p.pinned).count()))}
                                </span>
                            </div>
                            <div class="aria-backup-scope-card">
                                <Checkbox
                                    checked=Signal::derive(move || backup.scope_favorites.get())
                                    label="我的收藏"
                                    on_change=Callback::new(move |v| backup.scope_favorites.set(v))
                                />
                                <span class="aria-muted">
                                    {move || format!("当前 {} 首收藏歌曲", state.favorites.with(|v| v.len()))}
                                </span>
                            </div>
                        </div>
                    </Stack>
                </Pad>

                <Row label="导入 / 拉取恢复模式" hint="合并去重会保留本机已有歌单、收藏和音源并补充新项；覆盖替换会以备份内容为准">
                    <Segmented
                        options=vec![
                            SegmentedOption::new("merge", "合并去重"),
                            SegmentedOption::new("replace", "覆盖替换"),
                        ]
                        value=Signal::derive(move || backup.import_mode.get())
                        label="恢复模式"
                        on_change=Callback::new(move |m| backup.import_mode.set(m))
                    />
                </Row>

                <Row label="WebDAV 凭证策略" hint="避免分享本地配置时泄露密码，或在恢复配置时误覆盖当前登录信息">
                    <Stack>
                        <Checkbox
                            checked=Signal::derive(move || backup.include_credentials.get())
                            label="导出/上传配置时包含 WebDAV 账号与密码"
                            on_change=Callback::new(move |v| backup.include_credentials.set(v))
                        />
                        <Checkbox
                            checked=Signal::derive(move || backup.preserve_credentials.get())
                            label="导入/恢复配置时保留本机当前 WebDAV 登录信息"
                            on_change=Callback::new(move |v| backup.preserve_credentials.set(v))
                        />
                    </Stack>
                </Row>
            </Card>

            <SectionTitle>"本地 JSON 导入与导出"</SectionTitle>
            <Card>
                <Row label="导出备份文件" hint="将上方勾选的数据打包为标准 JSON 文件下载保存">
                    <Button
                        label="导出 JSON 文件"
                        icon=IconName::DOWNLOAD
                        variant=ButtonVariant::Primary
                        disabled=Signal::derive(move || backup.local_busy.get() || !backup.any_scope_selected())
                        on_click=Callback::new(do_browser_export)
                    />
                </Row>

                <Divider />

                <Pad>
                    <Stack>
                        <Cluster class="aria-settings-actions" between=true>
                            <strong>"从本地 JSON 文件恢复"</strong>
                            <span class="aria-muted">"选择备份文件后可先预览内含模块，再确认导入"</span>
                        </Cluster>

                        <FilePicker
                            label="选择 Aria 备份文件 (.json)"
                            accept=".json"
                            multiple=false
                            disabled=backup.local_busy.get_untracked()
                            on_change=on_file_picked
                        />

                        {move || {
                            backup.picked_file.get().map(|(fname, _, inspect)| {
                                view! {
                                    <Stack>
                                        <InlineMessage
                                            tone=Tone::Info
                                            title=format!("已就绪：{fname}")
                                            description=format_inspect_summary(&inspect)
                                        />
                                        <Cluster class="aria-settings-actions" end=true>
                                            <Button
                                                label="取消选择"
                                                variant=ButtonVariant::Plain
                                                size=Size::Sm
                                                on_click=Callback::new(move |_| backup.picked_file.set(None))
                                            />
                                            <Button
                                                label="确认导入恢复"
                                                icon=IconName::UPLOAD
                                                variant=ButtonVariant::Primary
                                                size=Size::Sm
                                                disabled=Signal::derive(move || backup.local_busy.get() || !backup.any_scope_selected())
                                                on_click=Callback::new(move |_| {
                                                    restore_with_confirmation(Callback::new(do_picked_import));
                                                })
                                            />
                                        </Cluster>
                                    </Stack>
                                }
                            })
                        }}

                        <Disclosure
                            title="通过本地文件路径直接读写（WebView2 备用方案）"
                            hint="直接由桌面端读写指定路径"
                            open=Signal::derive(move || backup.path_disclosure_open.get())
                            on_toggle=Callback::new(move |open| backup.path_disclosure_open.set(open))
                        >
                            <Stack>
                                <Cluster class="aria-settings-actions">
                                    <Fill>
                                        <Field
                                            value=backup.local_path
                                            placeholder="输入完整 JSON 文件路径，例如 C:\\Users\\...\\aria-backup.json"
                                            icon=IconName::FOLDER
                                            label="本地备份文件路径"
                                            on_input=Callback::new(move |v| backup.local_path.set(v))
                                        />
                                    </Fill>
                                </Cluster>
                                <Cluster class="aria-settings-actions" end=true>
                                    <Button
                                        label="读取预览"
                                        variant=ButtonVariant::Secondary
                                        size=Size::Sm
                                        disabled=Signal::derive(move || backup.local_busy.get())
                                        on_click=Callback::new(do_path_inspect)
                                    />
                                    <Button
                                        label="导出到此路径"
                                        icon=IconName::DOWNLOAD
                                        variant=ButtonVariant::Tonal
                                        size=Size::Sm
                                        disabled=Signal::derive(move || backup.local_busy.get() || !backup.any_scope_selected())
                                        on_click=Callback::new(do_file_export)
                                    />
                                    <Button
                                        label="从此路径导入"
                                        icon=IconName::UPLOAD
                                        variant=ButtonVariant::Primary
                                        size=Size::Sm
                                        disabled=Signal::derive(move || backup.local_busy.get() || !backup.any_scope_selected())
                                        on_click=Callback::new(move |_| {
                                            restore_with_confirmation(Callback::new(do_path_import));
                                        })
                                    />
                                </Cluster>
                            </Stack>
                        </Disclosure>

                        {move || {
                            backup.local_feedback.get().map(|(tone, title, desc)| {
                                view! {
                                    <InlineMessage tone=tone title=title description=desc />
                                }
                            })
                        }}
                    </Stack>
                </Pad>
            </Card>

            <SectionTitle>"坚果云 / WebDAV 云同步"</SectionTitle>
            <Card>
                <Pad>
                    <Stack>
                        <Cluster class="aria-settings-actions" between=true>
                            <Cluster class="aria-settings-actions">
                                <Icon name=IconName::CLOUD size=16 />
                                <strong>"WebDAV 云端备份与恢复"</strong>
                                {move || {
                                    let label = match state.settings.get().webdav_last_sync_at {
                                        Some(ts) if ts > 0 => format!("最近同步：{}", format_epoch_ts(ts)),
                                        _ => "尚未同步".to_string(),
                                    };
                                    view! { <Badge label=label variant=BadgeVariant::Neutral /> }
                                }}
                            </Cluster>
                            <Button
                                label="填入坚果云默认配置"
                                variant=ButtonVariant::Tonal
                                size=Size::Sm
                                on_click=Callback::new(move |_| {
                                    backup.webdav_url.set(default_webdav_url());
                                    if backup.webdav_remote_path.get_untracked().trim().is_empty() {
                                        backup.webdav_remote_path.set(default_webdav_remote_path());
                                    }
                                    toast("已填入坚果云默认 WebDAV 地址");
                                })
                            />
                        </Cluster>
                        <InlineMessage
                            tone=Tone::Info
                            title="坚果云使用提示"
                            description="坚果云 WebDAV 地址为 https://dav.jianguoyun.com/dav/。请前往坚果云网页端「账户信息 → 安全选项 → 第三方应用管理」添加应用并生成「应用专用密码」填入下方密码栏。"
                        />
                    </Stack>
                </Pad>

                <Row label="服务器地址" hint="支持坚果云及其他标准 WebDAV 服务" wide=true>
                    <Field
                        value=backup.webdav_url
                        placeholder="https://dav.jianguoyun.com/dav/"
                        icon=IconName::GLOBE
                        label="WebDAV 服务器地址"
                        on_input=Callback::new(move |v| backup.webdav_url.set(v))
                    />
                </Row>

                <Row label="用户名 / 邮箱" hint="坚果云注册邮箱账号" wide=true>
                    <Field
                        value=backup.webdav_username
                        placeholder="example@email.com"
                        icon=IconName::PERSON
                        label="WebDAV 用户名"
                        on_input=Callback::new(move |v| backup.webdav_username.set(v))
                    />
                </Row>

                <Row label="应用专用密码" hint="切勿填写网页登录密码；请使用第三方应用专用密码" wide=true>
                    <Cluster class="aria-settings-actions">
                        <Fill>
                            {move || {
                                let input_type = if backup.show_password.get() { "text" } else { "password" };
                                view! {
                                    <Field
                                        value=backup.webdav_password
                                        placeholder="坚果云应用专用密码"
                                        icon=IconName::LOCK
                                        input_type=input_type
                                        label="WebDAV 应用专用密码"
                                        on_input=Callback::new(move |v| backup.webdav_password.set(v))
                                    />
                                }
                            }}
                        </Fill>
                        <IconButton
                            icon=IconName::EYE
                            label="显示或隐藏密码"
                            size=Size::Sm
                            on_click=Callback::new(move |_| {
                                backup.show_password.update(|v| *v = !*v);
                            })
                        />
                    </Cluster>
                </Row>

                <Row label="云端备份路径" hint="例如 Aria/aria-backup.json（上传时会自动创建目录）" wide=true>
                    <Field
                        value=backup.webdav_remote_path
                        placeholder="Aria/aria-backup.json"
                        icon=IconName::FOLDER
                        label="云端备份路径"
                        on_input=Callback::new(move |v| backup.webdav_remote_path.set(v))
                    />
                </Row>

                <Pad>
                    <Stack>
                        <Cluster class="aria-settings-actions" between=true>
                            <Cluster class="aria-settings-actions">
                                <Button
                                    label="保存配置"
                                    variant=ButtonVariant::Secondary
                                    size=Size::Sm
                                    disabled=Signal::derive(move || backup.webdav_busy.get().is_some())
                                    on_click=Callback::new(save_webdav_settings)
                                />
                                {move || {
                                    let testing = backup.webdav_busy.get() == Some("test");
                                    view! {
                                        <Button
                                            label=if testing { "测试中..." } else { "测试连接" }
                                            icon=IconName::SPARKLES
                                            variant=ButtonVariant::Tonal
                                            size=Size::Sm
                                            disabled=Signal::derive(move || backup.webdav_busy.get().is_some())
                                            on_click=Callback::new(do_webdav_test)
                                        />
                                    }
                                }}
                                {move || {
                                    let inspecting = backup.webdav_busy.get() == Some("inspect");
                                    view! {
                                        <Button
                                            label=if inspecting { "读取中..." } else { "查看云端备份" }
                                            icon=IconName::INFO
                                            variant=ButtonVariant::Plain
                                            size=Size::Sm
                                            disabled=Signal::derive(move || backup.webdav_busy.get().is_some())
                                            on_click=Callback::new(do_webdav_inspect)
                                        />
                                    }
                                }}
                            </Cluster>

                            <Cluster class="aria-settings-actions">
                                {move || {
                                    let uploading = backup.webdav_busy.get() == Some("upload");
                                    view! {
                                        <Button
                                            label=if uploading { "上传中..." } else { "上传备份到云端" }
                                            icon=IconName::UPLOAD
                                            variant=ButtonVariant::Primary
                                            size=Size::Sm
                                            disabled=Signal::derive(move || {
                                                backup.webdav_busy.get().is_some() || !backup.any_scope_selected()
                                            })
                                            on_click=Callback::new(do_webdav_upload)
                                        />
                                    }
                                }}
                                {move || {
                                    let downloading = backup.webdav_busy.get() == Some("download");
                                    view! {
                                        <Button
                                            label=if downloading { "拉取中..." } else { "从云端拉取恢复" }
                                            icon=IconName::DOWNLOAD
                                            variant=ButtonVariant::Tonal
                                            size=Size::Sm
                                            disabled=Signal::derive(move || {
                                                backup.webdav_busy.get().is_some() || !backup.any_scope_selected()
                                            })
                                            on_click=Callback::new(move |_| {
                                                restore_with_confirmation(Callback::new(do_webdav_download));
                                            })
                                        />
                                    }
                                }}
                            </Cluster>
                        </Cluster>

                        {move || {
                            backup.webdav_feedback.get().map(|(tone, title, desc)| {
                                view! {
                                    <InlineMessage tone=tone title=title description=desc />
                                }
                            })
                        }}
                    </Stack>
                </Pad>
            </Card>
        </Stack>
    }
}

#[component]
fn AboutSettingsTab(state: PlayerState) -> impl IntoView {
    view! {
        <Stack>
            <SectionTitle>"版本与软件更新"</SectionTitle>
            <Card>
                <Row
                    label="当前客户端版本"
                    hint="通过 GitHub Releases 检测最新 Setup 安装包并支持一键在线升级"
                >
                    <Cluster class="aria-settings-actions">
                        {move || view! {
                            <Badge
                                label=format!("v{}", state.app_version.get())
                                variant=BadgeVariant::Accent
                            />
                        }}
                        {move || {
                            let checking = state.checking_update.get();
                            view! {
                                <Button
                                    label=if checking { "检查中..." } else { "检查更新" }
                                    icon=IconName::REFRESH_CW
                                    variant=ButtonVariant::Secondary
                                    size=Size::Sm
                                    disabled=Signal::derive(move || state.checking_update.get() || state.installing_update.get())
                                    on_click=Callback::new(move |_| state.check_update(false))
                                />
                            }
                        }}
                        <Button
                            label="GitHub 仓库"
                            icon=IconName::GLOBE
                            variant=ButtonVariant::Plain
                            size=Size::Sm
                            on_click=Callback::new(move |_| {
                                spawn_local(async move {
                                    let _ = tauri_bridge::update_open_url(None).await;
                                });
                            })
                        />
                    </Cluster>
                </Row>

                {move || {
                    let Some(info) = state.update_info.get() else {
                        return view! { <div></div> }.into_any();
                    };
                    if info.has_update {
                        let html_url = info.html_url.clone();
                        let size_hint = if info.asset_size > 0 {
                            format!(" · 安装包大小 {}", format_bytes(info.asset_size))
                        } else {
                            String::new()
                        };
                        let asset_hint = info
                            .asset_name
                            .clone()
                            .map(|n| format!(" ({n}{size_hint})"))
                            .unwrap_or_default();
                        let desc = if info.release_notes.trim().is_empty() {
                            format!("最新版本 v{} 已发布{}，点击下方按钮即可自动下载 Setup 安装包并升级。", info.latest_version, asset_hint)
                        } else {
                            format!("v{}{}\n{}", info.latest_version, asset_hint, info.release_notes)
                        };
                        view! {
                            <Pad>
                                <Stack>
                                    <InlineMessage
                                        tone=Tone::Info
                                        title=format!("发现新版本 v{}", info.latest_version)
                                        description=desc
                                    />
                                    <Cluster class="aria-settings-actions" end=true>
                                        <Button
                                            label="查看发布页"
                                            icon=IconName::GLOBE
                                            variant=ButtonVariant::Secondary
                                            size=Size::Sm
                                            on_click=Callback::new(move |_| {
                                                let u = html_url.clone();
                                                spawn_local(async move {
                                                    let _ = tauri_bridge::update_open_url(Some(&u)).await;
                                                });
                                            })
                                        />
                                        {move || {
                                            let installing = state.installing_update.get();
                                            view! {
                                                <Button
                                                    label=if installing { "正在下载并启动安装..." } else { "一键下载并安装更新" }
                                                    icon=IconName::DOWNLOAD
                                                    variant=ButtonVariant::Primary
                                                    size=Size::Sm
                                                    disabled=Signal::derive(move || state.installing_update.get())
                                                    on_click=Callback::new(move |_| state.install_update())
                                                />
                                            }
                                        }}
                                    </Cluster>
                                </Stack>
                            </Pad>
                        }.into_any()
                    } else {
                        view! {
                            <Pad>
                                <InlineMessage
                                    tone=Tone::Success
                                    title=format!("当前已是最新版本 (v{})", info.current_version)
                                    description=if info.release_notes.is_empty() {
                                        "无需更新，已同步至最新 GitHub Release 版本。".to_string()
                                    } else {
                                        format!("最新 Release (v{})：{}", info.latest_version, info.release_notes)
                                    }
                                />
                            </Pad>
                        }.into_any()
                    }
                }}
            </Card>

            <SectionTitle>"全局快捷键"</SectionTitle>
            <Card>
                <Row label="播放 / 暂停">
                    <span class="aria-kbd">"Space"</span>
                </Row>
                <Row label="快退 / 快进 5 秒">
                    <Cluster class="aria-settings-actions">
                        <span class="aria-kbd">"←"</span>
                        <span class="aria-kbd">"→"</span>
                    </Cluster>
                </Row>
                <Row label="上一曲 / 下一曲">
                    <Cluster class="aria-settings-actions">
                        <span class="aria-kbd">"Ctrl + ←"</span>
                        <span class="aria-kbd">"Ctrl + →"</span>
                    </Cluster>
                </Row>
                <Row label="音量增 / 减 5%">
                    <Cluster class="aria-settings-actions">
                        <span class="aria-kbd">"↑"</span>
                        <span class="aria-kbd">"↓"</span>
                    </Cluster>
                </Row>
                <Row label="静音 / 取消静音">
                    <span class="aria-kbd">"M"</span>
                </Row>
                <Row label="收起全屏播放">
                    <span class="aria-kbd">"Esc"</span>
                </Row>
                <Row label="返回 / 前进">
                    <Cluster class="aria-settings-actions">
                        <span class="aria-kbd">"Alt + ←"</span>
                        <span class="aria-kbd">"Alt + →"</span>
                    </Cluster>
                </Row>
            </Card>
        </Stack>
    }
}
