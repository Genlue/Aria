use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::state::{normalize_accent_static, PlayerState, ACCENT_PRESETS};
use crate::tauri_bridge;
use crate::types::{
    default_lyric_align, default_lyric_blur_strength, default_lyric_font_size,
    default_lyric_line_gap, format_bytes, source_label, CachedAudioEntry,
};

#[component]
pub fn SettingsPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let dl_dir = RwSignal::new(state.settings.get_untracked().download_dir);
    let busy_clearing = RwSignal::new(false);
    let cache_dialog_open = RwSignal::new(false);
    let cached_entries = RwSignal::new(Vec::<CachedAudioEntry>::new());
    let cache_filter = RwSignal::new(String::new());
    let loading_entries = RwSignal::new(false);

    // Keep download_dir input in sync if settings load asynchronously
    Effect::new(move |_| {
        let dir = state.settings.get().download_dir;
        if dl_dir.get_untracked().is_empty() && !dir.is_empty() {
            dl_dir.set(dir);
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
            loading_entries.set(false);
        });
    };

    let run_clear = move |scope: &'static str, ok_msg: &'static str| {
        if busy_clearing.get_untracked() {
            return;
        }
        busy_clearing.set(true);
        spawn_local(async move {
            match tauri_bridge::cache_clear(scope).await {
                Ok(stats) => {
                    state.cache_stats.set(stats);
                    if scope == "audio" || scope == "all" {
                        state.cached_keys.update(|k| k.clear());
                        cached_entries.set(Vec::new());
                    }
                    toast_with(ok_msg, Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("清理失败：{e}"), Tone::Danger, None);
                }
            }
            busy_clearing.set(false);
        });
    };

    let quality_opts = vec![
        SelectOption::new("128k", "标准音质 (128 kbps)"),
        SelectOption::new("320k", "高品质 (320 kbps)"),
        SelectOption::new("flac", "无损音质 (FLAC)"),
    ];

    let source_opts = vec![
        SelectOption::new("all", "聚合搜索 (全部平台)"),
        SelectOption::new("wy", "网易云音乐"),
        SelectOption::new("kw", "酷我音乐"),
        SelectOption::new("kg", "酷狗音乐"),
        SelectOption::new("tx", "QQ音乐"),
    ];

    let cache_limit_opts = vec![
        SelectOption::new("256", "256 MB"),
        SelectOption::new("512", "512 MB"),
        SelectOption::new("1024", "1 GB (推荐)"),
        SelectOption::new("2048", "2 GB"),
        SelectOption::new("5120", "5 GB"),
        SelectOption::new("0", "不限制容量"),
    ];

    let theme_opts = vec![
        SegmentedOption::new("light", "浅色").icon(IconName::SUN),
        SegmentedOption::new("dark", "深色").icon(IconName::MOON),
        SegmentedOption::new("system", "跟随系统").icon(IconName::MONITOR),
    ];

    let swatches: Vec<SwatchItem> = ACCENT_PRESETS
        .iter()
        .map(|&(label, hex)| SwatchItem::new(hex, label))
        .collect();

    let filtered_entries = Signal::derive(move || {
        let q = cache_filter.get().trim().to_ascii_lowercase();
        let all = cached_entries.get();
        if q.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|e| {
                e.track.name.to_ascii_lowercase().contains(&q)
                    || e.track.artist.to_ascii_lowercase().contains(&q)
                    || e.track.album.to_ascii_lowercase().contains(&q)
            })
            .collect()
    });

    view! {
        <Pad>
            <Stack>
                <SectionTitle>"音频与下载"</SectionTitle>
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
                    <Row label="下载目录" hint="留空使用系统音乐/下载默认目录" wide=true>
                        <Cluster>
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

                <SectionTitle>"缓存与存储清理"</SectionTitle>
                <Card>
                    <Row
                        label="自动缓存听过的歌曲"
                        hint="播放过的歌曲与歌词自动保存到本地，再次播放免重新解析、瞬时起播"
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
                        label="音频缓存容量上限"
                        hint="超出上限时自动按最近最少播放 (LRU) 策略淘汰旧缓存"
                    >
                        <Select
                            options=cache_limit_opts
                            value=Signal::derive(move || state.settings.get().cache_max_mb.to_string())
                            label="音频缓存容量上限"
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

                    <Divider />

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
                                        <Cluster between=true>
                                            <Cluster>
                                                <Icon name=IconName::HARD_DRIVE size=16 />
                                                <strong>"当前缓存总占用"</strong>
                                            </Cluster>
                                            <span class="aria-mono">{cap_label}</span>
                                        </Cluster>
                                        {(stats.max_bytes > 0).then(|| view! {
                                            <Progress
                                                value=pct
                                                max=100.0
                                                label="缓存空间占用"
                                            />
                                        })}
                                        {(!stats.cache_dir.is_empty()).then(|| view! {
                                            <div class="aria-muted aria-cache-dir" title=stats.cache_dir.clone()>
                                                {format!("缓存路径：{}", stats.cache_dir)}
                                            </div>
                                        })}
                                    </div>
                                }
                            }}
                        </Stack>
                    </Pad>

                    <Row
                        label="音频缓存"
                        hint="包含内置音源与 LX 自定义音源自动缓存的音频文件"
                    >
                        <Cluster>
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
                                on_click=Callback::new(move |_| {
                                    cache_dialog_open.set(true);
                                    load_cached_entries();
                                })
                            />
                            <Button
                                label="清理"
                                variant=ButtonVariant::Plain
                                size=Size::Sm
                                disabled=Signal::derive(move || {
                                    busy_clearing.get() || state.cache_stats.with(|s| s.audio_count == 0)
                                })
                                on_click=Callback::new(move |_| run_clear("audio", "已清理音频缓存"))
                            />
                        </Cluster>
                    </Row>

                    <Row
                        label="歌词缓存"
                        hint="已缓存的逐行歌词与双语翻译文件"
                    >
                        <Cluster>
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
                                on_click=Callback::new(move |_| run_clear("lyrics", "已清理歌词缓存"))
                            />
                        </Cluster>
                    </Row>

                    <Row
                        label="接口与列表缓存"
                        hint="榜单、热门歌单与搜索结果的内存加速缓存（刷新后可获取最新榜单）"
                    >
                        <Cluster>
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
                        <Cluster>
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
                                on_click=Callback::new(move |_| state.clear_history())
                            />
                        </Cluster>
                    </Row>

                    <Pad>
                        <Cluster between=true>
                            <Cluster>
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
                                on_click=Callback::new(move |_| run_clear("all", "已清空全部缓存"))
                            />
                        </Cluster>
                    </Pad>
                </Card>

                <SectionTitle>"外观与歌词"</SectionTitle>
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
                    </Row>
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
                                min=18.0
                                max=40.0
                                step=1.0
                                label="歌词字号"
                                on_input=Callback::new(move |v: f64| {
                                    let clamped = v.clamp(18.0, 40.0).round();
                                    state.settings.update(|s| s.lyric_font_size = clamped);
                                })
                                on_change=Callback::new(move |v: f64| {
                                    let mut next = state.settings.get_untracked();
                                    next.lyric_font_size = v.clamp(18.0, 40.0).round();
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
                    <Row label="歌词对齐方式" hint="沉浸播放页歌词排版对齐与一键重置">
                        <Cluster>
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
                                    state.apply_settings(next);
                                    toast("已恢复默认歌词样式");
                                })
                            />
                        </Cluster>
                    </Row>
                </Card>

                <SectionTitle>"版本与软件更新"</SectionTitle>
                <Card>
                    <Row
                        label="当前客户端版本"
                        hint="通过 GitHub Releases 检测最新 Setup 安装包并支持一键在线升级"
                    >
                        <Cluster>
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
                                        <Cluster end=true>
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
                        <Cluster>
                            <span class="aria-kbd">"←"</span>
                            <span class="aria-kbd">"→"</span>
                        </Cluster>
                    </Row>
                    <Row label="上一曲 / 下一曲">
                        <Cluster>
                            <span class="aria-kbd">"Ctrl + ←"</span>
                            <span class="aria-kbd">"Ctrl + →"</span>
                        </Cluster>
                    </Row>
                    <Row label="音量增 / 减 5%">
                        <Cluster>
                            <span class="aria-kbd">"↑"</span>
                            <span class="aria-kbd">"↓"</span>
                        </Cluster>
                    </Row>
                    <Row label="静音 / 取消静音">
                        <span class="aria-kbd">"M"</span>
                    </Row>
                </Card>
            </Stack>
        </Pad>

        <Dialog
            open=Signal::derive(move || cache_dialog_open.get())
            title="已缓存歌曲管理"
            description="听过的歌曲已自动缓存在本地，可直接离线播放或单独清理"
            width=600
            dismissible=true
            on_close=Callback::new(move |_| cache_dialog_open.set(false))
        >
            <Stack>
                <Cluster>
                    <Fill>
                        <Field
                            value=cache_filter
                            placeholder="筛选歌名、歌手或专辑..."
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
                        if loading_entries.get() {
                            view! {
                                <Center>
                                    <Cluster>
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
                                        title="暂无已缓存歌曲"
                                        desc="播放任意在线歌曲后将自动出现在这里"
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <div class="l-stack l-stack--2">
                                        {list.into_iter().map(|entry| {
                                            let track_for_play = entry.track.clone();
                                            let key_for_del = entry.cache_key.clone();
                                            let track_key_for_del = entry.track_key.clone();
                                            let meta_text = format!(
                                                "{} · {} · {} · {} · 已播 {} 次",
                                                entry.track.artist,
                                                source_label(&entry.track.source),
                                                entry.actual_quality.to_ascii_uppercase(),
                                                format_bytes(entry.size_bytes),
                                                entry.play_count
                                            );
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
                                                    <Cluster>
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
                                                                    match tauri_bridge::cache_remove_entry(&ck).await {
                                                                        Ok(stats) => {
                                                                            state.cache_stats.set(stats);
                                                                            cached_entries.update(|all| all.retain(|x| x.cache_key != ck));
                                                                            state.cached_keys.update(|k| { k.remove(&tk); });
                                                                            toast("已删除该曲目缓存");
                                                                        }
                                                                        Err(e) => {
                                                                            toast_with(format!("删除失败：{e}"), Tone::Danger, None);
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

                <div class="c-dialog__actions">
                    <Button
                        label="关闭"
                        variant=ButtonVariant::Primary
                        on_click=Callback::new(move |_| cache_dialog_open.set(false))
                    />
                </div>
            </Stack>
        </Dialog>
    }
}
