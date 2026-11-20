use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::context_menu::ContextMenuController;
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::Track;

#[component]
pub fn FavoritesPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let tab = RwSignal::new("favorites".to_string());

    let displayed_tracks = Signal::derive(move || {
        if tab.get() == "history" {
            state.history.get()
        } else {
            state.favorites.get()
        }
    });

    let items = Signal::derive(move || {
        let list = displayed_tracks.get();
        state.to_track_items(&list)
    });

    let find_track = move |key: &str| -> Option<Track> {
        displayed_tracks.with_untracked(|list| list.iter().find(|t| t.key() == key).cloned())
    };

    view! {
        <Pad>
            <Stack>
                <Cluster between=true>
                    <Tabs
                        tabs=vec![
                            TabItem::new("favorites", "我喜欢的音乐"),
                            TabItem::new("history", "最近播放"),
                        ]
                        value=Signal::derive(move || tab.get())
                        label="收藏与历史"
                        on_change=Callback::new(move |t| tab.set(t))
                    />
                    <Button
                        label="播放全部"
                        icon=IconName::PLAY
                        variant=ButtonVariant::Primary
                        disabled=Signal::derive(move || displayed_tracks.with(|l| l.is_empty()))
                        on_click=Callback::new(move |_| {
                            let list = displayed_tracks.get_untracked();
                            state.play_tracks(list, 0);
                        })
                    />
                </Cluster>

                <Card>
                    <Pad>
                        <TrackList
                            items=items
                            active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                            is_playing=Signal::derive(move || state.playing.get())
                            on_play=Callback::new(move |key: String| {
                                let list = displayed_tracks.get_untracked();
                                if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                    state.play_tracks(list, idx);
                                }
                            })
                            on_like=Callback::new(move |key: String| {
                                if let Some(t) = find_track(&key) {
                                    state.toggle_favorite(t);
                                }
                            })
                            on_add_queue=Callback::new(move |key: String| {
                                if let Some(t) = find_track(&key) {
                                    state.add_to_queue(t);
                                }
                            })
                            on_more=Callback::new(move |key: String| {
                                if let Some(t) = find_track(&key) {
                                    state.playlist_picker_track.set(Some(t));
                                }
                            })
                            on_context_menu=Callback::new(move |(key, x, y): (String, f64, f64)| {
                                let list = displayed_tracks.get_untracked();
                                if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                    let track = list[idx].clone();
                                    ctx_menu.open_track(track, x, y, Some((list, idx)), None, None);
                                }
                            })
                            empty_text="暂无曲目"
                        />
                    </Pad>
                </Card>
            </Stack>
        </Pad>
    }
}

#[component]
pub fn PlaylistsPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let new_name = RwSignal::new(String::new());
    let selected_id = RwSignal::new(Option::<String>::None);

    let selected_playlist = Signal::derive(move || {
        let pls = state.playlists.get();
        let target = selected_id.get();
        match target {
            Some(id) => pls.into_iter().find(|p| p.id == id),
            None => pls.into_iter().next(),
        }
    });

    let items = Signal::derive(move || {
        let list = selected_playlist
            .get()
            .map(|p| p.tracks)
            .unwrap_or_default();
        state.to_track_items(&list)
    });

    view! {
        <Pad>
            <Stack>
                <SectionTitle>"自建歌单"</SectionTitle>

                <Card>
                    <Pad>
                        <Cluster>
                            <Fill>
                                <Field
                                    value=new_name
                                    placeholder="输入新歌单名称..."
                                    icon=IconName::FOLDER_PLUS
                                    label="新歌单名称"
                                    on_input=Callback::new(move |v| new_name.set(v))
                                />
                            </Fill>
                            <Button
                                label="新建歌单"
                                icon=IconName::PLUS
                                variant=ButtonVariant::Primary
                                on_click=Callback::new(move |_| {
                                    let name = new_name.get_untracked().trim().to_string();
                                    if name.is_empty() {
                                        return;
                                    }
                                    spawn_local(async move {
                                        match tauri_bridge::library_create_playlist(&name).await {
                                            Ok(pl) => {
                                                let pid = pl.id.clone();
                                                state.playlists.update(|all| all.push(pl));
                                                selected_id.set(Some(pid));
                                                new_name.set(String::new());
                                                toast_with("歌单已创建", Tone::Success, None);
                                            }
                                            Err(e) => { toast_with(format!("创建失败：{e}"), Tone::Danger, None); }
                                        }
                                    });
                                })
                            />
                        </Cluster>
                    </Pad>
                </Card>

                {move || {
                    let pls = state.playlists.get();
                    if pls.is_empty() {
                        view! {
                            <Card>
                                <Pad>
                                    <Empty
                                        icon=IconName::ALBUM
                                        title="还没有自建歌单"
                                        desc="在上方输入名称创建一个歌单"
                                    />
                                </Pad>
                            </Card>
                        }.into_any()
                    } else {
                        let current_pl = selected_playlist.get();
                        let current_id = current_pl.as_ref().map(|p| p.id.clone()).unwrap_or_default();
                        view! {
                            <Stack>
                                <div class="aria-chips">
                                    {pls.into_iter().map(|pl| {
                                        let pid = pl.id.clone();
                                        let is_sel = pid == current_id;
                                        view! {
                                            <Chip
                                                label=format!("{} ({})", pl.name, pl.tracks.len())
                                                selected=is_sel
                                                on_click=Callback::new(move |_| selected_id.set(Some(pid.clone())))
                                            />
                                        }
                                    }).collect_view()}
                                </div>

                                {current_pl.map(|pl| {
                                    let pid = pl.id.clone();
                                    let pid_ctx = pl.id.clone();
                                    let pid_del = pl.id.clone();
                                    let tracks = pl.tracks.clone();
                                    let tracks_play = pl.tracks.clone();
                                    view! {
                                        <Card>
                                            <Pad>
                                                <Stack>
                                                    <Cluster between=true>
                                                        <SectionTitle>{pl.name.clone()}</SectionTitle>
                                                        <Cluster>
                                                            <Button
                                                                label="播放全部"
                                                                icon=IconName::PLAY
                                                                variant=ButtonVariant::Primary
                                                                size=Size::Sm
                                                                disabled=tracks.is_empty()
                                                                on_click=Callback::new(move |_| {
                                                                    state.play_tracks(tracks_play.clone(), 0);
                                                                })
                                                            />
                                                            <Button
                                                                label="删除歌单"
                                                                icon=IconName::TRASH
                                                                variant=ButtonVariant::Danger
                                                                size=Size::Sm
                                                                on_click=Callback::new(move |_| {
                                                                    let pid_del = pid_del.clone();
                                                                    spawn_local(async move {
                                                                        if let Ok(true) = tauri_bridge::library_delete_playlist(&pid_del).await {
                                                                            state.playlists.update(|all| all.retain(|p| p.id != pid_del));
                                                                            selected_id.set(None);
                                                                            toast("已删除歌单");
                                                                        }
                                                                    });
                                                                })
                                                            />
                                                        </Cluster>
                                                    </Cluster>

                                                    <TrackList
                                                        items=items
                                                        active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                                                        is_playing=Signal::derive(move || state.playing.get())
                                                        on_play=Callback::new(move |key: String| {
                                                            let list = selected_playlist.get_untracked().map(|p| p.tracks).unwrap_or_default();
                                                            if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                                state.play_tracks(list, idx);
                                                            }
                                                        })
                                                        on_like=Callback::new(move |key: String| {
                                                            if let Some(t) = selected_playlist.get_untracked().and_then(|p| p.tracks.into_iter().find(|x| x.key() == key)) {
                                                                state.toggle_favorite(t);
                                                            }
                                                        })
                                                        on_add_queue=Callback::new(move |key: String| {
                                                            if let Some(t) = selected_playlist.get_untracked().and_then(|p| p.tracks.into_iter().find(|x| x.key() == key)) {
                                                                state.add_to_queue(t);
                                                            }
                                                        })
                                                        on_more=Callback::new(move |key: String| {
                                                            let pid = pid.clone();
                                                            if let Some(t) = selected_playlist.get_untracked().and_then(|p| p.tracks.into_iter().find(|x| x.key() == key)) {
                                                                spawn_local(async move {
                                                                    if let Ok(updated) = tauri_bridge::library_remove_from_playlist(&pid, &t.id, &t.source).await {
                                                                        state.playlists.update(|all| {
                                                                            if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                                *slot = updated;
                                                                            }
                                                                        });
                                                                        toast("已从歌单移除");
                                                                    }
                                                                });
                                                            }
                                                        })
                                                        on_context_menu=Callback::new(move |(key, x, y): (String, f64, f64)| {
                                                            let list = selected_playlist.get_untracked().map(|p| p.tracks).unwrap_or_default();
                                                            if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                                let track = list[idx].clone();
                                                                ctx_menu.open_track(track, x, y, Some((list, idx)), None, Some(pid_ctx.clone()));
                                                            }
                                                        })
                                                        empty_text="歌单中暂无曲目"
                                                    />
                                                </Stack>
                                            </Pad>
                                        </Card>
                                    }
                                })}
                            </Stack>
                        }.into_any()
                    }
                }}
            </Stack>
        </Pad>
    }
}
