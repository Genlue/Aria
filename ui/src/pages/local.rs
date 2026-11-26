use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::context_menu::ContextMenuController;
use crate::components::pagination_bar::{page_bounds, ListPaginationBar};
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::{DownloadRecord, Track};

#[component]
pub fn LocalPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let tab = RwSignal::new("local".to_string());
    let folder_input = RwSignal::new(String::new());
    let local_tracks = RwSignal::new(Vec::<Track>::new());
    let downloads = RwSignal::new(Vec::<DownloadRecord>::new());
    let scanning = RwSignal::new(false);
    let page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(list) = tauri_bridge::local_list_tracks().await {
                local_tracks.set(list);
            }
            if let Ok(dls) = tauri_bridge::downloads_list().await {
                downloads.set(dls);
            }
        });
    });

    let scan_now = move || {
        let dir = folder_input.get_untracked().trim().to_string();
        if dir.is_empty() {
            toast_with("请输入本地音乐目录路径", Tone::Warning, None);
            return;
        }
        scanning.set(true);
        spawn_local(async move {
            match tauri_bridge::local_scan_folder(&dir).await {
                Ok(found) => {
                    toast_with(format!("扫描完成，共 {} 首曲目", found.len()), Tone::Success, None);
                    state.settings.update(|s| {
                        if !s.local_folders.iter().any(|f| f.eq_ignore_ascii_case(&dir)) {
                            s.local_folders.push(dir.clone());
                        }
                    });
                    if let Ok(all) = tauri_bridge::local_list_tracks().await {
                        local_tracks.set(all);
                    } else {
                        local_tracks.set(found);
                    }
                    folder_input.set(String::new());
                }
                Err(e) => { toast_with(format!("扫描失败：{e}"), Tone::Danger, None); }
            }
            scanning.set(false);
        });
    };

    let dl_tracks = Signal::derive(move || {
        downloads
            .get()
            .into_iter()
            .map(|d| {
                // Play downloaded songs straight from local disk instead of re-parsing online
                let mut t = d.track;
                if !d.file_path.trim().is_empty() {
                    t.source = "local".to_string();
                    t.id = d.file_path.clone();
                    t.qualities = vec![d.quality];
                    t.extra = serde_json::json!({ "filePath": d.file_path });
                }
                t
            })
            .collect::<Vec<_>>()
    });

    let displayed = Signal::derive(move || {
        let raw = if tab.get() == "downloads" {
            dl_tracks.get()
        } else {
            local_tracks.get()
        };
        let q = state.page_search_query.get().trim().to_lowercase();
        if q.is_empty() {
            return raw;
        }
        raw.into_iter()
            .filter(|t| {
                t.name.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
                    || t.id.to_lowercase().contains(&q)
            })
            .collect()
    });

    Effect::new(move |_| {
        let _ = tab.get();
        let _ = state.page_search_query.get();
        page.set(1);
    });

    let total_items = Signal::derive(move || displayed.with(|l| l.len()));

    let items = Signal::derive(move || {
        let ps = page_size.get();
        let cur_p = page.get();
        displayed.with(|list| {
            let (start, end, _, _) = page_bounds(list.len(), cur_p, ps);
            if start >= end {
                Vec::new()
            } else {
                state.to_track_items_offset(&list[start..end], start)
            }
        })
    });

    let find_track = move |key: &str| -> Option<Track> {
        displayed.with_untracked(|list| list.iter().find(|t| t.key() == key).cloned())
    };

    view! {
        <Pad>
            <Stack>
                <StickyBar
                    actions=Box::new(move || view! {
                        <Button
                            label="播放全部"
                            icon=IconName::PLAY
                            variant=ButtonVariant::Primary
                            size=Size::Sm
                            disabled=Signal::derive(move || displayed.with(|l| l.is_empty()))
                            on_click=Callback::new(move |_| {
                                let list = displayed.get_untracked();
                                state.play_tracks(list, 0);
                            })
                        />
                    }.into_any())
                >
                    <Tabs
                        tabs=vec![
                            TabItem::new("local", "本地音乐"),
                            TabItem::new("downloads", "已下载歌曲"),
                        ]
                        value=Signal::derive(move || tab.get())
                        label="本地与下载"
                        on_change=Callback::new(move |t| tab.set(t))
                    />
                </StickyBar>

                <Show when=move || tab.get() == "local">
                    <Card>
                        <Pad>
                            <Stack>
                                <Cluster>
                                    <Fill>
                                        <Field
                                            value=folder_input
                                            placeholder="输入本地文件夹路径，例如 C:\\Music"
                                            icon=IconName::FOLDER_SEARCH
                                            label="本地音乐文件夹"
                                            on_input=Callback::new(move |v| folder_input.set(v))
                                            on_enter=Callback::new(move |_| scan_now())
                                        />
                                    </Fill>
                                    {move || view! {
                                        <Button
                                            label=if scanning.get() { "扫描中..." } else { "扫描文件夹" }
                                            icon=IconName::FOLDER_OPEN
                                            variant=ButtonVariant::Primary
                                            disabled=Signal::derive(move || scanning.get())
                                            on_click=Callback::new(move |_| scan_now())
                                        />
                                    }}
                                </Cluster>

                                {move || {
                                    let folders = state.settings.get().local_folders;
                                    (!folders.is_empty()).then(|| view! {
                                        <div class="aria-chips">
                                            <span class="aria-muted">"已添加目录："</span>
                                            {folders.into_iter().map(|f| {
                                                let folder_rm = f.clone();
                                                view! {
                                                    <Chip
                                                        label=f
                                                        size=Size::Sm
                                                        icon=IconName::FOLDER
                                                        removable=true
                                                        on_remove=Callback::new(move |_| {
                                                            let target = folder_rm.clone();
                                                            spawn_local(async move {
                                                                if let Ok(updated) = tauri_bridge::local_remove_folder(&target).await {
                                                                    state.settings.set(updated);
                                                                    if let Ok(all) = tauri_bridge::local_list_tracks().await {
                                                                        local_tracks.set(all);
                                                                    }
                                                                    toast("已移除本地目录");
                                                                }
                                                            });
                                                        })
                                                    />
                                                }
                                            }).collect_view()}
                                        </div>
                                    })
                                }}
                            </Stack>
                        </Pad>
                    </Card>
                </Show>

                <Card>
                    <Pad>
                        <TrackList
                            items=items
                            active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                            is_playing=Signal::derive(move || state.playing.get())
                            on_play=Callback::new(move |key: String| {
                                let list = displayed.get_untracked();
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
                                let list = displayed.get_untracked();
                                if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                    let track = list[idx].clone();
                                    ctx_menu.open_track(track, x, y, Some((list, idx)), None, None);
                                }
                            })
                            empty_text="暂无本地或已下载曲目"
                        />
                        <ListPaginationBar
                            page=page
                            total_items=total_items
                            page_size=page_size
                            scroll_top=true
                        />
                    </Pad>
                </Card>
            </Stack>
        </Pad>
    }
}
