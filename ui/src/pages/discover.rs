use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::context_menu::ContextMenuController;
use crate::components::pagination_bar::{page_bounds, ListPaginationBar};
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::{ChartInfo, PlaylistDetail, PlaylistSummary, Track};

#[component]
pub fn DiscoverPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let source = RwSignal::new("wy".to_string());
    let playlists = RwSignal::new(Vec::<PlaylistSummary>::new());
    let charts = RwSignal::new(Vec::<ChartInfo>::new());
    let selected_chart_id = RwSignal::new(String::new());
    let chart_tracks = RwSignal::new(Vec::<Track>::new());
    let active_playlist = RwSignal::new(Option::<PlaylistDetail>::None);
    let loading_playlists = RwSignal::new(false);
    let loading_tracks = RwSignal::new(false);
    let source_gen = RwSignal::new(0u64);
    let tracks_gen = RwSignal::new(0u64);
    let page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());

    let load_chart_tracks = move |src: String, cid: String| {
        if cid.is_empty() {
            return;
        }
        let gen = tracks_gen.get_untracked() + 1;
        tracks_gen.set(gen);
        loading_tracks.set(true);
        spawn_local(async move {
            match tauri_bridge::music_get_chart_tracks(&src, &cid, 1, 50).await {
                Ok(res) => {
                    if tracks_gen.get_untracked() == gen {
                        chart_tracks.set(res.tracks);
                    }
                }
                Err(e) => {
                    if tracks_gen.get_untracked() == gen {
                        toast_with(format!("加载榜单失败：{e}"), Tone::Warning, None);
                    }
                }
            }
            if tracks_gen.get_untracked() == gen {
                loading_tracks.set(false);
            }
        });
    };

    Effect::new(move |_| {
        let src = source.get();
        let s_gen = source_gen.get_untracked() + 1;
        source_gen.set(s_gen);
        active_playlist.set(None);
        loading_playlists.set(true);
        loading_tracks.set(true);

        let src_pl = src.clone();
        spawn_local(async move {
            let res = tauri_bridge::music_get_hot_playlists(&src_pl, 1, 12).await;
            if source_gen.get_untracked() != s_gen {
                return;
            }
            if let Ok(pls) = res {
                playlists.set(pls);
            }
            loading_playlists.set(false);
        });

        let src_ch = src.clone();
        spawn_local(async move {
            let res = tauri_bridge::music_get_charts(&src_ch).await;
            if source_gen.get_untracked() != s_gen {
                return;
            }
            match res {
                Ok(ch) => {
                    let first_id = ch.first().map(|c| c.id.clone()).unwrap_or_default();
                    charts.set(ch);
                    selected_chart_id.set(first_id.clone());
                    if !first_id.is_empty() {
                        load_chart_tracks(src_ch, first_id);
                    } else {
                        chart_tracks.set(Vec::new());
                        loading_tracks.set(false);
                    }
                }
                Err(_) => {
                    charts.set(Vec::new());
                    chart_tracks.set(Vec::new());
                    loading_tracks.set(false);
                }
            }
        });
    });

    let open_playlist = move |src: String, pid: String| {
        let gen = tracks_gen.get_untracked() + 1;
        tracks_gen.set(gen);
        loading_tracks.set(true);
        spawn_local(async move {
            match tauri_bridge::music_get_playlist_tracks(&src, &pid).await {
                Ok(detail) => {
                    if tracks_gen.get_untracked() == gen {
                        active_playlist.set(Some(detail));
                    }
                }
                Err(e) => {
                    if tracks_gen.get_untracked() == gen {
                        toast_with(format!("加载歌单失败：{e}"), Tone::Warning, None);
                    }
                }
            }
            if tracks_gen.get_untracked() == gen {
                loading_tracks.set(false);
            }
        });
    };

    let source_options = vec![
        SegmentedOption::new("wy", "网易云"),
        SegmentedOption::new("kw", "酷我"),
        SegmentedOption::new("kg", "酷狗"),
        SegmentedOption::new("tx", "QQ音乐"),
    ];

    let filtered_playlists = Signal::derive(move || {
        let all = playlists.get();
        let q = state.page_search_query.get().trim().to_lowercase();
        if q.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|pl| {
                pl.name.to_lowercase().contains(&q) || pl.creator.to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let visible_tracks = Signal::derive(move || {
        let raw = if let Some(detail) = active_playlist.get() {
            detail.tracks
        } else {
            chart_tracks.get()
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
            })
            .collect()
    });

    Effect::new(move |_| {
        let _ = source.get();
        let _ = selected_chart_id.get();
        let _ = active_playlist.with(|p| p.as_ref().map(|d| d.summary.id.clone()));
        let _ = state.page_search_query.get();
        page.set(1);
    });

    let total_items = Signal::derive(move || visible_tracks.with(|l| l.len()));

    let track_items = Signal::derive(move || {
        let ps = page_size.get();
        let cur_p = page.get();
        visible_tracks.with(|list| {
            let (start, end, _, _) = page_bounds(list.len(), cur_p, ps);
            if start >= end {
                Vec::new()
            } else {
                state.to_track_items_offset(&list[start..end], start)
            }
        })
    });

    let find_track = move |key: &str| -> Option<Track> {
        visible_tracks.with_untracked(|list| list.iter().find(|t| t.key() == key).cloned())
    };

    view! {
        <Pad>
            <Stack>
                <div class="aria-hero">
                    {move || {
                        let cover = state.current_track.get().and_then(|t| t.cover_url);
                        view! {
                            <CoverArt
                                src=cover.unwrap_or_default()
                                size=CoverArtSize::Lg
                                alt="Aria"
                                playing=Signal::derive(move || state.playing.get())
                            />
                        }
                    }}
                    <div class="aria-hero__body">
                        <span class="aria-hero__eyebrow">"DISCOVER · 多音源聚合精选"</span>
                        <h1 class="aria-hero__title">
                            {move || {
                                if let Some(pl) = active_playlist.get() {
                                    pl.summary.name
                                } else {
                                    "探索高音质无损乐库".to_string()
                                }
                            }}
                        </h1>
                        <p class="aria-hero__desc">
                            {move || {
                                if let Some(pl) = active_playlist.get() {
                                    format!("创建者：{} · 共 {} 首曲目", pl.summary.creator, pl.tracks.len())
                                } else {
                                    "支持网易云 / 酷我 / 酷狗 / QQ 音乐榜单、热门歌单与 LX 自定义音源".to_string()
                                }
                            }}
                        </p>
                    </div>
                    <Cluster>
                        <Show when=move || active_playlist.get().is_some()>
                            <Button
                                label="返回发现"
                                icon=IconName::ARROW_LEFT
                                variant=ButtonVariant::Secondary
                                on_click=Callback::new(move |_| active_playlist.set(None))
                            />
                        </Show>
                        <Button
                            label="播放全部"
                            icon=IconName::PLAY
                            variant=ButtonVariant::Primary
                            disabled=Signal::derive(move || visible_tracks.with(|t| t.is_empty()))
                            on_click=Callback::new(move |_| {
                                let list = visible_tracks.get_untracked();
                                state.play_tracks(list, 0);
                            })
                        />
                    </Cluster>
                </div>

                <StickyBar
                    actions=Box::new(move || view! {
                        <Cluster>
                            {move || view! {
                                <Badge
                                    label=format!("{} 首", visible_tracks.with(|v| v.len()))
                                    variant=BadgeVariant::Neutral
                                />
                            }}
                            <Show when=move || active_playlist.get().is_some()>
                                <Button
                                    label="返回发现"
                                    icon=IconName::ARROW_LEFT
                                    variant=ButtonVariant::Secondary
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| active_playlist.set(None))
                                />
                            </Show>
                            <Button
                                label="播放全部"
                                icon=IconName::PLAY
                                variant=ButtonVariant::Primary
                                size=Size::Sm
                                disabled=Signal::derive(move || visible_tracks.with(|t| t.is_empty()))
                                on_click=Callback::new(move |_| {
                                    let list = visible_tracks.get_untracked();
                                    state.play_tracks(list, 0);
                                })
                            />
                        </Cluster>
                    }.into_any())
                >
                    <Segmented
                        options=source_options
                        value=Signal::derive(move || source.get())
                        label="选择音乐平台"
                        on_change=Callback::new(move |s| source.set(s))
                    />
                </StickyBar>

                <Show when=move || active_playlist.get().is_none()>
                    <Stack>
                        <SectionTitle>"热门歌单"</SectionTitle>
                        {move || {
                            if loading_playlists.get() && playlists.with(|p| p.is_empty()) {
                                view! {
                                    <Cluster>
                                        <Spinner label="加载歌单" />
                                        <span class="aria-muted">"正在获取热门歌单..."</span>
                                    </Cluster>
                                }.into_any()
                            } else if filtered_playlists.with(|p| p.is_empty()) {
                                let has_query = !state.page_search_query.get().trim().is_empty();
                                view! {
                                    <Empty
                                        icon=media_icons::MUSIC
                                        title=if has_query { "没有匹配的热门歌单" } else { "暂无歌单数据" }
                                        desc=if has_query { "可清空右上角搜索关键词查看全部歌单" } else { "请尝试切换音源平台" }
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <div class="aria-media-grid">
                                        {filtered_playlists.get().into_iter().map(|pl| {
                                            let src = pl.source.clone();
                                            let pid = pl.id.clone();
                                            let src2 = pl.source.clone();
                                            let pid2 = pl.id.clone();
                                            let src3 = pl.source.clone();
                                            let pid3 = pl.id.clone();
                                            view! {
                                                <div
                                                    role="button"
                                                    tabindex="0"
                                                    class="aria-playlist-card"
                                                    on:click=move |_| open_playlist(src.clone(), pid.clone())
                                                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                                                        if ev.key() == "Enter" || ev.key() == " " {
                                                            ev.prevent_default();
                                                            open_playlist(src3.clone(), pid3.clone());
                                                        }
                                                    }
                                                >
                                                    <CoverArt
                                                        src=pl.cover_url.clone().unwrap_or_default()
                                                        size=CoverArtSize::Lg
                                                        alt=pl.name.clone()
                                                        on_play=Callback::new(move |_| open_playlist(src2.clone(), pid2.clone()))
                                                    />
                                                    <div class="aria-playlist-card__name">{pl.name.clone()}</div>
                                                    <div class="aria-playlist-card__meta">
                                                        {format!("{} · {} 首", if pl.creator.is_empty() { "精选" } else { &pl.creator }, pl.track_count)}
                                                    </div>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }
                        }}

                        <SectionTitle>"官方排行榜"</SectionTitle>
                        {move || {
                            let ch = charts.get();
                            if ch.is_empty() {
                                view! { <div></div> }.into_any()
                            } else {
                                let tabs: Vec<TabItem> = ch
                                    .into_iter()
                                    .map(|c| TabItem::new(c.id, c.name))
                                    .collect();
                                view! {
                                    <Tabs
                                        tabs=tabs
                                        value=Signal::derive(move || selected_chart_id.get())
                                        label="榜单"
                                        on_change=Callback::new(move |cid: String| {
                                            selected_chart_id.set(cid.clone());
                                            load_chart_tracks(source.get_untracked(), cid);
                                        })
                                    />
                                }.into_any()
                            }
                        }}
                    </Stack>
                </Show>

                <Card>
                    <Pad>
                        <Show
                            when=move || !loading_tracks.get()
                            fallback=|| view! {
                                <Center>
                                    <Cluster>
                                        <Spinner label="加载曲目" />
                                        <span class="aria-muted">"正在加载曲目列表..."</span>
                                    </Cluster>
                                </Center>
                            }
                        >
                            <TrackList
                                items=track_items
                                active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                                is_playing=Signal::derive(move || state.playing.get())
                                on_play=Callback::new(move |key: String| {
                                    let list = visible_tracks.get_untracked();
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
                                    let list = visible_tracks.get_untracked();
                                    if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                        let track = list[idx].clone();
                                        ctx_menu.open_track(track, x, y, Some((list, idx)), None, None);
                                    }
                                })
                                empty_text="该榜单暂无曲目"
                            />
                            <ListPaginationBar
                                page=page
                                total_items=total_items
                                page_size=page_size
                                scroll_top=true
                            />
                        </Show>
                    </Pad>
                </Card>
            </Stack>
        </Pad>
    }
}
