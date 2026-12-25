use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::platform_icon::PlatformIcon;
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::{format_duration, source_label, Track};

#[component]
pub fn FallbackPickerDialog() -> impl IntoView {
    let state = PlayerState::use_state();
    let candidates = RwSignal::new(Vec::<Track>::new());
    let loading = RwSignal::new(false);
    let search_input = RwSignal::new(String::new());
    let fetch_gen = RwSignal::new(0u64);

    let close = move || {
        state.fallback_picker_track.set(None);
    };

    let run_manual_search = move || {
        let q = search_input.get_untracked().trim().to_string();
        if q.is_empty() {
            return;
        }
        let gen = fetch_gen.get_untracked() + 1;
        fetch_gen.set(gen);
        loading.set(true);
        spawn_local(async move {
            match tauri_bridge::music_search("all", &q, 1, 20).await {
                Ok(res) => {
                    if fetch_gen.get_untracked() == gen {
                        candidates.set(res.tracks);
                    }
                }
                Err(e) => {
                    if fetch_gen.get_untracked() == gen {
                        toast_with(format!("搜索替代源失败：{e}"), Tone::Warning, None);
                    }
                }
            }
            if fetch_gen.get_untracked() == gen {
                loading.set(false);
            }
        });
    };

    Effect::new(move |_| {
        let Some(track) = state.fallback_picker_track.get() else {
            return;
        };
        let gen = fetch_gen.get_untracked() + 1;
        fetch_gen.set(gen);
        let default_q = if track.artist.trim().is_empty() {
            track.name.clone()
        } else {
            format!("{} {}", track.name, track.artist)
        };
        search_input.set(default_q);
        candidates.set(Vec::new());
        loading.set(true);

        spawn_local(async move {
            match tauri_bridge::music_find_fallback_candidates(&track).await {
                Ok(list) => {
                    if fetch_gen.get_untracked() == gen {
                        candidates.set(list);
                    }
                }
                Err(e) => {
                    if fetch_gen.get_untracked() == gen {
                        toast_with(format!("匹配替代源失败：{e}"), Tone::Warning, None);
                    }
                }
            }
            if fetch_gen.get_untracked() == gen {
                loading.set(false);
            }
        });
    });

    view! {
        <Dialog
            open=Signal::derive(move || state.fallback_picker_track.get().is_some())
            title="查找可播替代平台版本"
            description="当原平台曲目失效或无版权时，可试听其他平台版本或直接换绑收藏/歌单记录"
            width=600
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(orig_track) = state.fallback_picker_track.get() else {
                    return view! { <div></div> }.into_any();
                };
                let orig_key = orig_track.key();
                let in_favs = state.favorites.with(|f| f.iter().any(|t| t.key() == orig_key));
                let in_playlists = state.playlists.with(|pls| {
                    pls.iter().any(|pl| pl.tracks.iter().any(|t| t.key() == orig_key))
                });
                let in_library = in_favs || in_playlists;
                let orig_for_list = StoredValue::new_local(orig_track.clone());

                view! {
                    <Stack>
                        <div class="aria-muted aria-platform-inline">
                            <span>{format!("当前曲目：{} — {}（原平台：", orig_track.name, orig_track.artist)}</span>
                            <PlatformIcon source=orig_track.source.clone() size=13 branded=true />
                            <span>{format!("{}）", source_label(&orig_track.source))}</span>
                        </div>

                        <Cluster>
                            <Fill>
                                <Field
                                    value=search_input
                                    placeholder="手动搜索其他平台同名曲目..."
                                    icon=IconName::SEARCH
                                    label="手动搜索替代版本"
                                    on_input=Callback::new(move |v| search_input.set(v))
                                    on_enter=Callback::new(move |_| run_manual_search())
                                />
                            </Fill>
                            <Button
                                label="手动检索"
                                icon=IconName::SEARCH
                                variant=ButtonVariant::Tonal
                                size=Size::Sm
                                disabled=Signal::derive(move || loading.get())
                                on_click=Callback::new(move |_| run_manual_search())
                            />
                        </Cluster>

                        <div class="aria-cache-list">
                            {move || {
                                if loading.get() {
                                    view! {
                                        <Center>
                                            <Cluster>
                                                <Spinner label="匹配其他平台" />
                                                <span class="aria-muted">"正在检索各平台匹配曲目..."</span>
                                            </Cluster>
                                        </Center>
                                    }.into_any()
                                } else {
                                    let list = candidates.get();
                                    if list.is_empty() {
                                        view! {
                                            <Empty
                                                icon=IconName::SEARCH
                                                title="未找到自动匹配版本"
                                                desc="可修改上方关键词后点击「手动检索」扩大范围"
                                            />
                                        }.into_any()
                                    } else {
                                        view! {
                                            <div class="l-stack l-stack--2">
                                                {list.into_iter().map(|cand| {
                                                    let cand_play = cand.clone();
                                                    let cand_replace = cand.clone();
                                                    let cand_fav = cand.clone();
                                                    let cand_key = cand.key();
                                                    let is_fav = state.is_favorite(&cand_key);
                                                    let dur = format_duration(cand.duration_ms);
                                                    let src_lbl = source_label(&cand.source);
                                                    let cand_src = cand.source.clone();
                                                    let meta_head = if cand.album.trim().is_empty() {
                                                        format!("{} · ", cand.artist)
                                                    } else {
                                                        format!("{} · {} · ", cand.artist, cand.album)
                                                    };
                                                    let meta_tail = format!("{} · {}", src_lbl, dur);
                                                    view! {
                                                        <div class="aria-queue-item">
                                                            <CoverArt
                                                                src=cand.cover_url.clone().unwrap_or_default()
                                                                size=CoverArtSize::Xs
                                                                alt=cand.name.clone()
                                                            />
                                                            <div class="aria-queue-item__info">
                                                                <div class="aria-queue-item__name">{cand.name.clone()}</div>
                                                                <div class="aria-queue-item__artist aria-platform-inline">
                                                                    <span>{meta_head}</span>
                                                                    <PlatformIcon source=cand_src size=12 branded=true />
                                                                    <span>{meta_tail}</span>
                                                                </div>
                                                            </div>
                                                            <Cluster>
                                                                <Button
                                                                    label="试听"
                                                                    icon=IconName::PLAY
                                                                    variant=ButtonVariant::Secondary
                                                                    size=Size::Sm
                                                                    on_click=Callback::new(move |_| {
                                                                        state.play_single_track(cand_play.clone());
                                                                    })
                                                                />
                                                                {if in_library {
                                                                    view! {
                                                                        <Button
                                                                            label="换绑替换"
                                                                            icon=IconName::REFRESH_CW
                                                                            variant=ButtonVariant::Primary
                                                                            size=Size::Sm
                                                                            on_click=Callback::new(move |_| {
                                                                                let orig = orig_for_list.get_value();
                                                                                state.replace_library_track(&orig, cand_replace.clone());
                                                                                state.fallback_picker_track.set(None);
                                                                            })
                                                                        />
                                                                    }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <IconButton
                                                                            icon=if is_fav { media_icons::HEART_FILLED } else { IconName::HEART }
                                                                            label=if is_fav { "已收藏" } else { "收藏此版本" }
                                                                            size=Size::Sm
                                                                            on_click=Callback::new(move |_| {
                                                                                state.toggle_favorite(cand_fav.clone());
                                                                            })
                                                                        />
                                                                    }.into_any()
                                                                }}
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
                                variant=ButtonVariant::Plain
                                on_click=Callback::new(move |_| close())
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>
    }
}
