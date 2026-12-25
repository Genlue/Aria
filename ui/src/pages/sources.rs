use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::components::platform_icon::PlatformIcon;
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::{format_bytes, source_label, Track};

fn build_probe_track(src: &str) -> Track {
    match src {
        "tx" => Track {
            id: "0039MnYb0qxYhV".to_string(),
            source: "tx".to_string(),
            name: "晴天".to_string(),
            artist: "周杰伦".to_string(),
            album: "叶惠美".to_string(),
            duration_ms: 269_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::json!({
                "songId": "97773",
                "songmid": "0039MnYb0qxYhV",
                "mediaMid": "003Qui1q2u1Zho",
                "strMediaMid": "003Qui1q2u1Zho",
                "albumMid": "000MkMni19ClKG",
            }),
        },
        "kg" => Track {
            id: "b3a52a7a958bf0aed0ebfba2e9a818b7".to_string(),
            source: "kg".to_string(),
            name: "晴天".to_string(),
            artist: "周杰伦".to_string(),
            album: "叶惠美".to_string(),
            duration_ms: 269_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::json!({
                "hash": "b3a52a7a958bf0aed0ebfba2e9a818b7",
                "320hash": "1b56126a8a03924f1dd066259c095cbc",
                "sqhash": "0a69169202de95aaf24a9944ccf0730d",
                "albumId": "979871",
                "audioId": "20505418",
                "albumAudioId": "32100650",
            }),
        },
        "kw" => Track {
            id: "228908".to_string(),
            source: "kw".to_string(),
            name: "晴天".to_string(),
            artist: "周杰伦".to_string(),
            album: "叶惠美".to_string(),
            duration_ms: 269_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::json!({
                "songId": "228908",
                "songmid": "228908",
            }),
        },
        _ => Track {
            id: "108914".to_string(),
            source: src.to_string(),
            name: "江南".to_string(),
            artist: "林俊杰".to_string(),
            album: "第二天堂".to_string(),
            duration_ms: 267_946,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::json!({
                "songId": "108914",
                "songmid": "108914",
            }),
        },
    }
}

#[component]
pub fn SourcesPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let url_input = RwSignal::new(String::new());
    let script_input = RwSignal::new(String::new());
    let importing = RwSignal::new(false);
    let testing = RwSignal::new(false);
    let test_results = RwSignal::new(std::collections::HashMap::<String, (Tone, String)>::new());

    let reload_sources = move || {
        spawn_local(async move {
            if let Ok(list) = tauri_bridge::lx_sources_list().await {
                state.lx_sources.set(list);
            }
        });
    };

    let import_url = move || {
        let u = url_input.get_untracked().trim().to_string();
        if u.is_empty() {
            toast_with("请输入 .js 音源链接", Tone::Warning, None);
            return;
        }
        importing.set(true);
        spawn_local(async move {
            match tauri_bridge::lx_source_import_url(&u).await {
                Ok(meta) => {
                    let id = meta.id.clone();
                    let name = meta.name.clone();
                    url_input.set(String::new());
                    if let Ok(list) = tauri_bridge::lx_sources_list().await {
                        state.lx_sources.set(list);
                    }
                    state.enable_lx_source(id);
                    toast_with(format!("已导入音源：{name}"), Tone::Success, None);
                }
                Err(e) => { toast_with(format!("导入失败：{e}"), Tone::Danger, None); }
            }
            importing.set(false);
        });
    };

    let import_text = move || {
        let text = script_input.get_untracked();
        if text.trim().is_empty() {
            toast_with("请粘贴 LX 自定义音源脚本内容", Tone::Warning, None);
            return;
        }
        importing.set(true);
        spawn_local(async move {
            match tauri_bridge::lx_source_import_text(&text, None).await {
                Ok(meta) => {
                    let id = meta.id.clone();
                    let name = meta.name.clone();
                    script_input.set(String::new());
                    if let Ok(list) = tauri_bridge::lx_sources_list().await {
                        state.lx_sources.set(list);
                    }
                    state.enable_lx_source(id);
                    toast_with(format!("已导入音源：{name}"), Tone::Success, None);
                }
                Err(e) => { toast_with(format!("导入失败：{e}"), Tone::Danger, None); }
            }
            importing.set(false);
        });
    };

    let on_file_change = move |ev: web_sys::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        let fname = file.name();
        importing.set(true);
        spawn_local(async move {
            let text_promise = file.text();
            match JsFuture::from(text_promise).await {
                Ok(js_val) => {
                    if let Some(script) = js_val.as_string() {
                        match tauri_bridge::lx_source_import_text(&script, Some(&fname)).await {
                            Ok(meta) => {
                                let id = meta.id.clone();
                                let name = meta.name.clone();
                                if let Ok(list) = tauri_bridge::lx_sources_list().await {
                                    state.lx_sources.set(list);
                                }
                                state.enable_lx_source(id);
                                toast_with(
                                    format!("已从文件导入：{name}"),
                                    Tone::Success,
                                    None,
                                );
                            }
                            Err(e) => { toast_with(format!("解析脚本失败：{e}"), Tone::Danger, None); }
                        }
                    }
                }
                Err(e) => { toast_with(format!("读取文件失败：{e:?}"), Tone::Danger, None); }
            }
            importing.set(false);
        });
    };

    let test_source_by_id = move |sid: String| {
        let rt_opt = state.lx_runtimes.with_untracked(|m| m.get(&sid).cloned());
        let Some(rt) = rt_opt else {
            toast_with("该音源尚未就绪，请先启用或重试加载", Tone::Warning, None);
            return;
        };
        if !rt.ok {
            toast_with("该音源未初始化成功，请先重试加载", Tone::Warning, None);
            return;
        }
        let supported: Vec<String> = rt.sources.keys().cloned().collect();
        let mut targets: Vec<String> = ["wy", "tx", "kw", "kg"]
            .into_iter()
            .filter(|p| supported.iter().any(|s| s == p))
            .map(str::to_string)
            .collect();
        if targets.is_empty() {
            targets.push(supported.first().cloned().unwrap_or_else(|| "wy".into()));
        }
        testing.set(true);
        test_results.update(|m| {
            m.remove(&sid);
        });
        spawn_local(async move {
            let mut ok_count = 0usize;
            let mut parts = Vec::with_capacity(targets.len());
            for src in &targets {
                let probe = build_probe_track(src);
                let label = format!("{}({})", source_label(src), src);
                match tauri_bridge::lx_runtime_request_music_url_with(
                    Some(&sid),
                    src,
                    &probe,
                    "320k",
                )
                .await
                {
                    Ok(resolved) => match tauri_bridge::audio_probe_url(&resolved.url, None).await {
                        Ok(p) if p.ok => {
                            ok_count += 1;
                            let size_str = if p.total_bytes > 0 {
                                format!(" · {}", format_bytes(p.total_bytes))
                            } else {
                                String::new()
                            };
                            parts.push(format!("{label}: 可用 ({}{})", resolved.quality, size_str));
                        }
                        Ok(p) => {
                            let reason = p.error.unwrap_or_else(|| format!("HTTP {}", p.status_code));
                            parts.push(format!("{label}: 链接不可播 ({reason})"));
                        }
                        Err(e) => {
                            parts.push(format!("{label}: 校验失败 ({e})"));
                        }
                    },
                    Err(e) => {
                        parts.push(format!("{label}: 解析失败 ({e})"));
                    }
                }
            }
            let summary = parts.join(" ｜ ");
            if ok_count > 0 {
                let tone = if ok_count == targets.len() {
                    Tone::Success
                } else {
                    Tone::Info
                };
                test_results.update(|m| {
                    m.insert(sid.clone(), (tone, summary));
                });
                toast_with(
                    format!("自定义音源探测完成：{ok_count}/{} 个平台可播放", targets.len()),
                    Tone::Success,
                    None,
                );
            } else {
                test_results.update(|m| {
                    m.insert(sid.clone(), (Tone::Warning, summary));
                });
                toast_with("该自定义音源全部平台探测失败（将自动顺延下一音源）", Tone::Warning, None);
            }
            testing.set(false);
        });
    };

    view! {
        <GlassScreen
            heading="音源管理"
            description="管理内置在线音源引擎与 LX Music 自定义音源脚本"
        >
            <GlassSettingsGroup title="内置在线音源引擎">
                <Row label="内置多平台聚合" hint="内置搜索、榜单、歌单与跨源自动回退">
                    <div class="aria-chips">
                        <span class="aria-platform-pill">
                            <PlatformIcon source="wy" size=13 branded=true />
                            <span>"网易云"</span>
                        </span>
                        <span class="aria-platform-pill">
                            <PlatformIcon source="kw" size=13 branded=true />
                            <span>"酷我"</span>
                        </span>
                        <span class="aria-platform-pill">
                            <PlatformIcon source="kg" size=13 branded=true />
                            <span>"酷狗"</span>
                        </span>
                        <span class="aria-platform-pill">
                            <PlatformIcon source="tx" size=13 branded=true />
                            <span>"QQ音乐"</span>
                        </span>
                    </div>
                </Row>
            </GlassSettingsGroup>

            <GlassSettingsGroup title="LX Music 自定义音源 (多源独立沙箱)">
                        <Stack>
                            {move || {
                                let active_ids = state.settings.get().effective_lx_source_ids();
                                let runtimes = state.lx_runtimes.get();
                                let meta_list = state.lx_sources.get();
                                let results_map = test_results.get();

                                if active_ids.is_empty() {
                                    view! {
                                        <InlineMessage
                                            tone=Tone::Info
                                            title="当前未启用自定义音源"
                                            description="支持同时启用多个标准 LX Music v2 自定义音源（独立沙箱隔离），播放时按优先级顺序依次解析，全部失败后自动回退内置音源引擎。"
                                        />
                                    }.into_any()
                                } else {
                                    let active_count = active_ids.len();
                                    let active_summary = if active_count == 1 {
                                        "当前已启用 1 个自定义音源（主音源）".to_string()
                                    } else {
                                        format!("已启用 {active_count} 个自定义音源：优先使用「主音源」，失败时按备用 #2 → #{active_count} 顺延")
                                    };
                                    view! {
                                        <Stack>
                                            <Cluster between=true>
                                                <span class="aria-muted">
                                                    {active_summary}
                                                </span>
                                                <Button
                                                    label="全部停用"
                                                    variant=ButtonVariant::Plain
                                                    size=Size::Sm
                                                    on_click=Callback::new(move |_| {
                                                        test_results.update(|m| m.clear());
                                                        state.deactivate_all_lx_sources();
                                                    })
                                                />
                                            </Cluster>
                                            <Divider />
                                            {active_ids.into_iter().enumerate().map(|(idx, sid)| {
                                                let meta_opt = meta_list.iter().find(|s| s.id == sid).cloned();
                                                let rt_opt = runtimes.get(&sid).cloned();
                                                let sid_test = sid.clone();
                                                let sid_retry = sid.clone();
                                                let sid_primary = sid.clone();
                                                let sid_disable = sid.clone();
                                                let is_primary = idx == 0;
                                                let probe_msg = results_map.get(&sid).cloned();

                                                let display_name = meta_opt
                                                    .as_ref()
                                                    .map(|m| m.name.clone())
                                                    .or_else(|| rt_opt.as_ref().map(|r| r.info.name.clone()))
                                                    .filter(|n| !n.is_empty())
                                                    .unwrap_or_else(|| "自定义音源".to_string());
                                                let display_ver = meta_opt
                                                    .as_ref()
                                                    .map(|m| m.version.clone())
                                                    .or_else(|| rt_opt.as_ref().map(|r| r.info.version.clone()))
                                                    .unwrap_or_default();

                                                match rt_opt {
                                                    Some(info) if info.ok => {
                                                        let keys: Vec<String> = info.sources.keys().cloned().collect();
                                                        let card_name = display_name.clone();
                                                        let card_ver = if display_ver.is_empty() {
                                                            "—".to_string()
                                                        } else {
                                                            format!("v{display_ver}")
                                                        };
                                                        let card_author = meta_opt
                                                            .as_ref()
                                                            .map(|m| m.author.as_str())
                                                            .filter(|s| !s.is_empty())
                                                            .unwrap_or("未知")
                                                            .to_string();
                                                        let card_prio = if is_primary {
                                                            "主音源 (#1)".to_string()
                                                        } else {
                                                            format!("备用 #{}", idx + 1)
                                                        };
                                                        let card_platforms = keys
                                                            .iter()
                                                            .map(|k| source_label(k))
                                                            .collect::<Vec<_>>()
                                                            .join(" / ");
                                                        let card_desc = meta_opt
                                                            .as_ref()
                                                            .map(|m| m.description.as_str())
                                                            .filter(|s| !s.is_empty())
                                                            .unwrap_or("标准 LX Music v2 自定义音源")
                                                            .to_string();
                                                        view! {
                                                            <Stack>
                                                                <Cluster between=true>
                                                                    <Cluster>
                                                                        {if is_primary {
                                                                            view! { <Badge label="主音源" variant=BadgeVariant::Accent /> }.into_any()
                                                                        } else {
                                                                            view! { <Badge label=format!("备用 #{}", idx + 1) variant=BadgeVariant::Neutral /> }.into_any()
                                                                        }}
                                                                        <Badge label="运行中" variant=BadgeVariant::Neutral />
                                                                        <strong>{display_name}</strong>
                                                                        {(!display_ver.is_empty()).then(|| view! {
                                                                            <span class="aria-muted">{format!("v{display_ver}")}</span>
                                                                        })}
                                                                        <ExpandCard
                                                                            trigger_mode=ExpandTrigger::Hover
                                                                            origin=ExpandOrigin::TopStart
                                                                            surface=ExpandSurface::Panel
                                                                            width=320
                                                                            max_height=300
                                                                            label="音源详情"
                                                                            trigger=Box::new(move || view! {
                                                                                <span class="c-chip c-chip--sm aria-cursor-default">
                                                                                    <Icon name=IconName::INFO size=12 />
                                                                                    <span>"详情"</span>
                                                                                </span>
                                                                            }.into_any())
                                                                            header=Box::new(move || view! {
                                                                                <Cluster>
                                                                                    <Icon name=IconName::PUZZLE size=15 />
                                                                                    <strong>{card_name.clone()}</strong>
                                                                                </Cluster>
                                                                            }.into_any())
                                                                        >
                                                                            <PropList title="音源信息">
                                                                                <PropRow label="版本"><span>{card_ver}</span></PropRow>
                                                                                <PropRow label="作者"><span>{card_author}</span></PropRow>
                                                                                <PropRow label="优先级"><span>{card_prio}</span></PropRow>
                                                                                <PropRow label="支持平台"><span>{card_platforms}</span></PropRow>
                                                                                <PropRow label="说明"><span>{card_desc}</span></PropRow>
                                                                            </PropList>
                                                                        </ExpandCard>
                                                                    </Cluster>
                                                                    <Cluster>
                                                                        {(!is_primary).then(|| view! {
                                                                            <Button
                                                                                label="设为主音源"
                                                                                icon=IconName::STAR
                                                                                variant=ButtonVariant::Secondary
                                                                                size=Size::Sm
                                                                                on_click=Callback::new(move |_| state.set_primary_lx_source(sid_primary.clone()))
                                                                            />
                                                                        })}
                                                                        <Button
                                                                            label=if testing.get() { "测试中..." } else { "测试" }
                                                                            icon=IconName::SPARKLES
                                                                            variant=ButtonVariant::Tonal
                                                                            size=Size::Sm
                                                                            disabled=Signal::derive(move || testing.get())
                                                                            on_click=Callback::new(move |_| test_source_by_id(sid_test.clone()))
                                                                        />
                                                                        <Button
                                                                            label="停用"
                                                                            variant=ButtonVariant::Plain
                                                                            size=Size::Sm
                                                                            on_click=Callback::new(move |_| {
                                                                                test_results.update(|m| { m.remove(&sid_disable); });
                                                                                state.toggle_lx_source_enabled(sid_disable.clone(), false);
                                                                            })
                                                                        />
                                                                    </Cluster>
                                                                </Cluster>
                                                                <div class="aria-chips">
                                                                    <span class="aria-muted">"支持平台："</span>
                                                                    {keys.into_iter().map(|k| {
                                                                        let label = source_label(&k);
                                                                        view! {
                                                                            <span class="aria-platform-pill">
                                                                                <PlatformIcon source=k size=12 branded=true />
                                                                                <span>{label}</span>
                                                                            </span>
                                                                        }
                                                                    }).collect_view()}
                                                                </div>
                                                                {info.update_alert.filter(|a| !a.log.trim().is_empty()).map(|alert| {
                                                                    let desc = if alert.update_url.trim().is_empty() {
                                                                        alert.log
                                                                    } else {
                                                                        format!("{}（更新地址：{}）", alert.log, alert.update_url)
                                                                    };
                                                                    view! {
                                                                        <InlineMessage tone=Tone::Warning title="音源脚本更新提示" description=desc />
                                                                    }
                                                                })}
                                                                {probe_msg.map(|(tone, msg)| view! {
                                                                    <InlineMessage tone=tone title="探测结果" description=msg />
                                                                })}
                                                            </Stack>
                                                        }.into_any()
                                                    }
                                                    Some(info) => {
                                                        let mut desc = info
                                                            .error
                                                            .unwrap_or_else(|| "脚本初始化失败或未声明可用平台".to_string());
                                                        if let Some(alert) = info.update_alert {
                                                            if !alert.update_url.trim().is_empty() {
                                                                desc.push_str(&format!("（更新地址：{}）", alert.update_url));
                                                            }
                                                        }
                                                        let fail_title = format!("音源「{display_name}」暂未就绪（配置已保留）");
                                                        view! {
                                                            <Stack>
                                                                <Cluster between=true>
                                                                    <Cluster>
                                                                        <Badge label=format!("#{}", idx + 1) variant=BadgeVariant::Neutral />
                                                                        <strong>{display_name}</strong>
                                                                    </Cluster>
                                                                    <Cluster>
                                                                        <Button
                                                                            label="重试加载"
                                                                            icon=IconName::REFRESH_CW
                                                                            variant=ButtonVariant::Tonal
                                                                            size=Size::Sm
                                                                            on_click=Callback::new(move |_| state.retry_lx_source(sid_retry.clone()))
                                                                        />
                                                                        <Button
                                                                            label="停用"
                                                                            variant=ButtonVariant::Plain
                                                                            size=Size::Sm
                                                                            on_click=Callback::new(move |_| state.toggle_lx_source_enabled(sid_disable.clone(), false))
                                                                        />
                                                                    </Cluster>
                                                                </Cluster>
                                                                <InlineMessage
                                                                    tone=Tone::Warning
                                                                    title=fail_title
                                                                    description=desc
                                                                />
                                                            </Stack>
                                                        }.into_any()
                                                    }
                                                    None => view! {
                                                        <Cluster between=true>
                                                            <Cluster>
                                                                <Badge label=format!("#{}", idx + 1) variant=BadgeVariant::Neutral />
                                                                <Spinner label="正在初始化" />
                                                                <strong>{display_name}</strong>
                                                                <span class="aria-muted">"正在沙箱初始化..."</span>
                                                            </Cluster>
                                                            <Button
                                                                label="停用"
                                                                variant=ButtonVariant::Plain
                                                                size=Size::Sm
                                                                on_click=Callback::new(move |_| state.toggle_lx_source_enabled(sid_disable.clone(), false))
                                                            />
                                                        </Cluster>
                                                    }.into_any(),
                                                }
                                            }).collect_view()}
                                        </Stack>
                                    }.into_any()
                                }
                            }}
                        </Stack>
            </GlassSettingsGroup>

            <GlassSettingsGroup title="导入自定义音源">
                        <Stack>
                            <Row label="从 URL 导入" hint="输入公开托管的 .js 音源脚本链接" wide=true>
                                <Cluster>
                                    <Fill>
                                        <Field
                                            value=url_input
                                            placeholder="https://.../source.js"
                                            icon=IconName::GLOBE
                                            label="音源脚本 URL"
                                            on_input=Callback::new(move |v| url_input.set(v))
                                            on_enter=Callback::new(move |_| import_url())
                                        />
                                    </Fill>
                                    <Button
                                        label="下载并导入"
                                        variant=ButtonVariant::Primary
                                        disabled=Signal::derive(move || importing.get())
                                        on_click=Callback::new(move |_| import_url())
                                    />
                                </Cluster>
                            </Row>

                            <Divider />

                            <Row label="从本地 .js 文件导入" hint="支持标准 LX Music 自定义音源脚本文件">
                                <label class="c-btn">
                                    <Icon name=IconName::UPLOAD size=15 />
                                    <span class="c-btn__label">"选择 .js 文件"</span>
                                    <input
                                        type="file"
                                        accept=".js,.txt"
                                        class="aria-hidden-file-input"
                                        on:change=on_file_change
                                    />
                                </label>
                            </Row>

                            <Divider />

                            <Stack>
                                <span class="aria-muted">"或直接粘贴脚本代码："</span>
                                <TextArea
                                    value=script_input
                                    placeholder="// @name 我的音源\n// @version 1.0.0\nconst { EVENT_NAMES, on, send, request } = window.lx ..."
                                    rows=6
                                    label="LX 音源脚本文本"
                                    on_input=Callback::new(move |v| script_input.set(v))
                                />
                                <Cluster end=true>
                                    <Button
                                        label="导入脚本文本"
                                        icon=IconName::PUZZLE
                                        variant=ButtonVariant::Tonal
                                        disabled=Signal::derive(move || importing.get())
                                        on_click=Callback::new(move |_| import_text())
                                    />
                                </Cluster>
                            </Stack>
                        </Stack>
            </GlassSettingsGroup>

            <GlassSettingsGroup title="已保存的自定义音源 (支持多选并存与优先级排序)">
                        {move || {
                            let all_list = state.lx_sources.get();
                            let active_ids = state.settings.get().effective_lx_source_ids();
                            let runtimes = state.lx_runtimes.get();
                            let q = state.page_search_query.get().trim().to_lowercase();
                            let list: Vec<_> = if q.is_empty() {
                                all_list.clone()
                            } else {
                                all_list
                                    .iter()
                                    .filter(|s| {
                                        s.name.to_lowercase().contains(&q)
                                            || s.author.to_lowercase().contains(&q)
                                            || s.description.to_lowercase().contains(&q)
                                            || s.version.to_lowercase().contains(&q)
                                    })
                                    .cloned()
                                    .collect()
                            };
                            if all_list.is_empty() {
                                view! {
                                    <Empty
                                        icon=IconName::PUZZLE
                                        title="暂无已导入的自定义音源"
                                        desc="可在上方通过 URL、本地文件或粘贴代码导入"
                                    />
                                }.into_any()
                            } else if list.is_empty() {
                                view! {
                                    <Empty
                                        icon=IconName::SEARCH
                                        title="没有匹配的自定义音源"
                                        desc="可清空右上角搜索关键词查看全部音源"
                                    />
                                }.into_any()
                            } else {
                                let total_len = all_list.len();
                                let all_ids: Vec<String> = all_list.iter().map(|s| s.id.clone()).collect();
                                view! {
                                    <Stack>
                                        {list.into_iter().map(|src| {
                                            let pos = all_ids.iter().position(|id| id == &src.id).unwrap_or(0);
                                            let id_use = src.id.clone();
                                            let id_dis = src.id.clone();
                                            let id_pri = src.id.clone();
                                            let id_del = src.id.clone();
                                            let id_up = src.id.clone();
                                            let id_down = src.id.clone();
                                            let ids_up = all_ids.clone();
                                            let ids_down = all_ids.clone();
                                            let prio_idx = active_ids.iter().position(|id| id == &src.id);
                                            let is_active = prio_idx.is_some();
                                            let is_primary = prio_idx == Some(0);
                                            let rt_status = runtimes.get(&src.id);
                                            let is_ok = rt_status.is_some_and(|r| r.ok);
                                            let is_failed = rt_status.is_some_and(|r| !r.ok);
                                            let is_first = pos == 0;
                                            let is_last = pos + 1 >= total_len;
                                            view! {
                                                <Cluster between=true>
                                                    <Stack>
                                                        <Cluster>
                                                            {match prio_idx {
                                                                Some(0) => Some(view! { <Badge label="主音源" variant=BadgeVariant::Accent /> }.into_any()),
                                                                Some(i) => Some(view! { <Badge label=format!("备用 #{}", i + 1) variant=BadgeVariant::Neutral /> }.into_any()),
                                                                None => None,
                                                            }}
                                                            <strong>{src.name.clone()}</strong>
                                                            {(!src.version.is_empty()).then(|| view! {
                                                                <Badge label=format!("v{}", src.version) variant=BadgeVariant::Neutral />
                                                            })}
                                                            {if is_active && is_ok {
                                                                Some(view! { <Badge label="运行中" variant=BadgeVariant::Neutral /> }.into_any())
                                                            } else if is_active && is_failed {
                                                                Some(view! { <Badge label="加载失败" variant=BadgeVariant::Neutral /> }.into_any())
                                                            } else if is_active {
                                                                Some(view! { <Badge label="加载中" variant=BadgeVariant::Neutral /> }.into_any())
                                                            } else {
                                                                None
                                                            }}
                                                        </Cluster>
                                                        <span class="aria-muted">
                                                            {if src.description.is_empty() {
                                                                format!("作者：{}", if src.author.is_empty() { "未知" } else { &src.author })
                                                            } else {
                                                                src.description.clone()
                                                            }}
                                                        </span>
                                                    </Stack>
                                                    <Cluster>
                                                        <IconButton
                                                            icon=IconName::CHEVRON_UP
                                                            label="提高优先级"
                                                            size=Size::Sm
                                                            disabled=is_first
                                                            on_click=Callback::new(move |_| {
                                                                if pos > 0 {
                                                                    let mut next_ids = ids_up.clone();
                                                                    if next_ids.get(pos) == Some(&id_up) {
                                                                        next_ids.swap(pos - 1, pos);
                                                                        state.reorder_lx_sources_list(next_ids);
                                                                    }
                                                                }
                                                            })
                                                        />
                                                        <IconButton
                                                            icon=IconName::CHEVRON_DOWN
                                                            label="降低优先级"
                                                            size=Size::Sm
                                                            disabled=is_last
                                                            on_click=Callback::new(move |_| {
                                                                if pos + 1 < total_len {
                                                                    let mut next_ids = ids_down.clone();
                                                                    if next_ids.get(pos) == Some(&id_down) {
                                                                        next_ids.swap(pos, pos + 1);
                                                                        state.reorder_lx_sources_list(next_ids);
                                                                    }
                                                                }
                                                            })
                                                        />
                                                        {(!is_primary).then(|| view! {
                                                            <Button
                                                                label="设为主音源"
                                                                icon=IconName::STAR
                                                                variant=ButtonVariant::Tonal
                                                                size=Size::Sm
                                                                on_click=Callback::new(move |_| {
                                                                    test_results.update(|m| { m.remove(&id_pri); });
                                                                    state.set_primary_lx_source(id_pri.clone());
                                                                })
                                                            />
                                                        })}
                                                        {if is_active {
                                                            view! {
                                                                <Button
                                                                    label="停用"
                                                                    variant=ButtonVariant::Secondary
                                                                    size=Size::Sm
                                                                    on_click=Callback::new(move |_| {
                                                                        test_results.update(|m| { m.remove(&id_dis); });
                                                                        state.toggle_lx_source_enabled(id_dis.clone(), false);
                                                                    })
                                                                />
                                                            }.into_any()
                                                        } else {
                                                            view! {
                                                                <Button
                                                                    label="启用"
                                                                    variant=ButtonVariant::Primary
                                                                    size=Size::Sm
                                                                    on_click=Callback::new(move |_| {
                                                                        test_results.update(|m| { m.remove(&id_use); });
                                                                        state.toggle_lx_source_enabled(id_use.clone(), true);
                                                                    })
                                                                />
                                                            }.into_any()
                                                        }}
                                                        <IconButton
                                                            icon=IconName::TRASH
                                                            label="删除音源"
                                                            size=Size::Sm
                                                            on_click=Callback::new(move |_| {
                                                                let id_del = id_del.clone();
                                                                spawn_local(async move {
                                                                    tauri_bridge::lx_runtime_unload_source(&id_del);
                                                                    state.lx_runtimes.update(|m| { m.remove(&id_del); });
                                                                    if let Ok(true) = tauri_bridge::lx_source_remove(&id_del).await {
                                                                        state.settings.update(|s| {
                                                                            if let Some(ref mut ids) = s.active_lx_source_ids {
                                                                                ids.retain(|x| x != &id_del);
                                                                                s.active_lx_source_id = ids.first().cloned();
                                                                            } else if s.active_lx_source_id.as_deref() == Some(id_del.as_str()) {
                                                                                s.active_lx_source_id = None;
                                                                            }
                                                                        });
                                                                        reload_sources();
                                                                        toast("已删除音源");
                                                                    }
                                                                });
                                                            })
                                                        />
                                                    </Cluster>
                                                </Cluster>
                                            }
                                        }).collect_view()}
                                    </Stack>
                                }.into_any()
                            }
                        }}
            </GlassSettingsGroup>
        </GlassScreen>
    }
}
