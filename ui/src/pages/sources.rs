use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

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
    let test_result = RwSignal::new(Option::<(Tone, String)>::None);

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
                    url_input.set(String::new());
                    reload_sources();
                    state.activate_lx_source(Some(id));
                    toast_with(format!("已导入音源：{}", meta.name), Tone::Success, None);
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
                    script_input.set(String::new());
                    reload_sources();
                    state.activate_lx_source(Some(id));
                    toast_with(format!("已导入音源：{}", meta.name), Tone::Success, None);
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
                                reload_sources();
                                state.activate_lx_source(Some(id));
                                toast_with(
                                    format!("已从文件导入：{}", meta.name),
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

    let test_active_source = move || {
        let supported = state.lx_supported_sources.get_untracked();
        let mut targets: Vec<String> = ["wy", "tx", "kw", "kg"]
            .into_iter()
            .filter(|p| supported.iter().any(|s| s == p))
            .map(str::to_string)
            .collect();
        if targets.is_empty() {
            targets.push(supported.first().cloned().unwrap_or_else(|| "wy".into()));
        }
        testing.set(true);
        test_result.set(None);
        spawn_local(async move {
            let mut ok_count = 0usize;
            let mut parts = Vec::with_capacity(targets.len());
            for src in &targets {
                let probe = build_probe_track(src);
                let label = format!("{}({})", source_label(src), src);
                match tauri_bridge::lx_runtime_request_music_url(src, &probe, "320k").await {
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
                test_result.set(Some((tone, summary)));
                toast_with(
                    format!("自定义音源探测完成：{ok_count}/{} 个平台可播放", targets.len()),
                    Tone::Success,
                    None,
                );
            } else {
                test_result.set(Some((Tone::Warning, summary)));
                toast_with("自定义音源全部平台探测失败（将自动回退内置音源）", Tone::Warning, None);
            }
            testing.set(false);
        });
    };

    view! {
        <Pad>
            <Stack>
                <SectionTitle>"内置在线音源引擎"</SectionTitle>
                <Card>
                    <Row label="内置多平台聚合" hint="内置搜索、榜单、歌单与跨源自动回退">
                        <div class="aria-chips">
                            <Badge label="网易云 wy" variant=BadgeVariant::Accent />
                            <Badge label="酷我 kw" variant=BadgeVariant::Accent />
                            <Badge label="酷狗 kg" variant=BadgeVariant::Accent />
                            <Badge label="QQ音乐 tx" variant=BadgeVariant::Accent />
                        </div>
                    </Row>
                </Card>

                <SectionTitle>"LX Music 自定义音源 (.js 沙箱)"</SectionTitle>
                <Card>
                    <Pad>
                        <Stack>
                            {move || match state.lx_active_info.get() {
                                Some(info) if info.ok => {
                                    let keys: Vec<String> = info.sources.keys().cloned().collect();
                                    view! {
                                        <Stack>
                                            <Cluster between=true>
                                                <Cluster>
                                                    <Badge label="运行中" variant=BadgeVariant::Accent />
                                                    <strong>{info.info.name}</strong>
                                                    <span class="aria-muted">{format!("v{}", info.info.version)}</span>
                                                </Cluster>
                                                <Cluster>
                                                    {move || view! {
                                                        <Button
                                                            label=if testing.get() { "测试中..." } else { "测试音源" }
                                                            icon=IconName::SPARKLES
                                                            variant=ButtonVariant::Tonal
                                                            size=Size::Sm
                                                            disabled=Signal::derive(move || testing.get())
                                                            on_click=Callback::new(move |_| test_active_source())
                                                        />
                                                    }}
                                                    <Button
                                                        label="停用"
                                                        variant=ButtonVariant::Plain
                                                        size=Size::Sm
                                                        on_click=Callback::new(move |_| {
                                                            test_result.set(None);
                                                            state.activate_lx_source(None);
                                                        })
                                                    />
                                                </Cluster>
                                            </Cluster>
                                            <div class="aria-chips">
                                                <span class="aria-muted">"支持平台："</span>
                                                {keys.into_iter().map(|k| view! {
                                                    <Badge label=format!("{} ({k})", source_label(&k)) variant=BadgeVariant::Neutral />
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
                                            {test_result.get().map(|(tone, msg)| view! {
                                                <InlineMessage tone=tone title="多平台音源探测结果" description=msg />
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
                                    view! {
                                        <InlineMessage
                                            tone=Tone::Warning
                                            title=format!("音源「{}」未能启用", info.info.name)
                                            description=desc
                                        />
                                    }.into_any()
                                }
                                None => view! {
                                    <InlineMessage
                                        tone=Tone::Info
                                        title="当前未激活自定义音源"
                                        description="导入标准 LX Music v2 自定义音源 .js 脚本后，将优先由自定义音源解析并校验播放链接，失败时自动回退至内置音源引擎。"
                                    />
                                }.into_any(),
                            }}
                        </Stack>
                    </Pad>
                </Card>

                <SectionTitle>"导入自定义音源"</SectionTitle>
                <Card>
                    <Pad>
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
                                        style="display:none"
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
                    </Pad>
                </Card>

                <SectionTitle>"已保存的自定义音源"</SectionTitle>
                <Card>
                    <Pad>
                        {move || {
                            let list = state.lx_sources.get();
                            let active_id = state.settings.get().active_lx_source_id;
                            if list.is_empty() {
                                view! {
                                    <Empty
                                        icon=IconName::PUZZLE
                                        title="暂无已导入的自定义音源"
                                        desc="可在上方通过 URL、本地文件或粘贴代码导入"
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <Stack>
                                        {list.into_iter().map(|src| {
                                            let id_use = src.id.clone();
                                            let id_del = src.id.clone();
                                            let is_active = active_id.as_deref() == Some(src.id.as_str());
                                            view! {
                                                <Cluster between=true>
                                                    <Stack>
                                                        <Cluster>
                                                            <strong>{src.name.clone()}</strong>
                                                            {(!src.version.is_empty()).then(|| view! {
                                                                <Badge label=format!("v{}", src.version) variant=BadgeVariant::Neutral />
                                                            })}
                                                            {is_active.then(|| view! {
                                                                <Badge label="已激活" variant=BadgeVariant::Accent />
                                                            })}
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
                                                        {if is_active {
                                                            view! {
                                                                <Button
                                                                    label="停用"
                                                                    variant=ButtonVariant::Secondary
                                                                    size=Size::Sm
                                                                    on_click=Callback::new(move |_| {
                                                                        test_result.set(None);
                                                                        state.activate_lx_source(None);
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
                                                                        test_result.set(None);
                                                                        state.activate_lx_source(Some(id_use.clone()));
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
                                                                    if state.settings.get_untracked().active_lx_source_id.as_deref() == Some(id_del.as_str()) {
                                                                        state.activate_lx_source(None);
                                                                    }
                                                                    if let Ok(true) = tauri_bridge::lx_source_remove(&id_del).await {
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
                    </Pad>
                </Card>
            </Stack>
        </Pad>
    }
}
