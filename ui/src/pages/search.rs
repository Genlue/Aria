use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::context_menu::ContextMenuController;
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::Track;

const HOT_KEYWORDS: &[&str] = &["周杰伦", "林俊杰", "陈奕迅", "邓紫棋", "薛之谦", "Taylor Swift", "Yoasobi", "纯音乐"];
const PAGE_LIMIT: u32 = 30;

#[component]
pub fn SearchPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let initial_source = {
        let s = state.settings.get_untracked().default_source;
        if s.is_empty() { "all".to_string() } else { s }
    };
    let source = RwSignal::new(initial_source);
    let results = RwSignal::new(Vec::<Track>::new());
    let total = RwSignal::new(0u32);
    let page = RwSignal::new(1u32);
    let loading = RwSignal::new(false);
    let has_searched = RwSignal::new(false);
    let search_gen = RwSignal::new(0u64);

    let run_search = move |kw: String, src: String, pg: u32| {
        let trimmed = kw.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let gen = search_gen.get_untracked() + 1;
        search_gen.set(gen);
        loading.set(true);
        has_searched.set(true);
        spawn_local(async move {
            match tauri_bridge::music_search(&src, &trimmed, pg, PAGE_LIMIT).await {
                Ok(res) => {
                    if search_gen.get_untracked() == gen {
                        total.set(res.total);
                        results.set(res.tracks);
                    }
                }
                Err(e) => {
                    if search_gen.get_untracked() == gen {
                        toast_with(format!("搜索失败：{e}"), Tone::Danger, None);
                    }
                }
            }
            if search_gen.get_untracked() == gen {
                loading.set(false);
            }
        });
    };

    // Trigger search when topbar quick search submits
    Effect::new(move |_| {
        let trig = state.search_trigger.get();
        if trig > 0 {
            let kw = state.search_query.get_untracked();
            page.set(1);
            run_search(kw, source.get_untracked(), 1);
        }
    });

    let source_tabs = vec![
        TabItem::new("all", "聚合搜索"),
        TabItem::new("wy", "网易云"),
        TabItem::new("kw", "酷我"),
        TabItem::new("kg", "酷狗"),
        TabItem::new("tx", "QQ音乐"),
    ];

    let track_items = Signal::derive(move || {
        let list = results.get();
        state.to_track_items(&list)
    });

    let find_track = move |key: &str| -> Option<Track> {
        results.with_untracked(|list| list.iter().find(|t| t.key() == key).cloned())
    };

    view! {
        <Pad>
            <Stack>
                <SectionTitle>"聚合搜索"</SectionTitle>

                <Card>
                    <Pad>
                        <Stack>
                            <Cluster>
                                <Fill>
                                    <Field
                                        value=Signal::derive(move || state.search_query.get())
                                        placeholder="搜索歌曲、歌手、专辑（按回车搜索）"
                                        icon=IconName::SEARCH
                                        label="搜索音乐"
                                        on_input=Callback::new(move |v| state.search_query.set(v))
                                        on_enter=Callback::new(move |v: String| {
                                            state.search_query.set(v.clone());
                                            page.set(1);
                                            run_search(v, source.get_untracked(), 1);
                                        })
                                    />
                                </Fill>
                                <Button
                                    label="搜索"
                                    icon=IconName::SEARCH
                                    variant=ButtonVariant::Primary
                                    on_click=Callback::new(move |_| {
                                        page.set(1);
                                        run_search(state.search_query.get_untracked(), source.get_untracked(), 1);
                                    })
                                />
                            </Cluster>

                            <Cluster between=true>
                                <Tabs
                                    tabs=source_tabs
                                    value=Signal::derive(move || source.get())
                                    label="搜索音源"
                                    on_change=Callback::new(move |s: String| {
                                        source.set(s.clone());
                                        page.set(1);
                                        let kw = state.search_query.get_untracked();
                                        if !kw.trim().is_empty() {
                                            run_search(kw, s, 1);
                                        }
                                    })
                                />
                                <Show when=move || has_searched.get()>
                                    {move || view! {
                                        <Badge
                                            label=format!("共 {} 条结果", total.get())
                                            variant=BadgeVariant::Neutral
                                        />
                                    }}
                                </Show>
                            </Cluster>

                            <div class="aria-chips">
                                <span class="aria-muted">"热门搜索："</span>
                                {HOT_KEYWORDS.iter().map(|&kw| {
                                    view! {
                                        <Chip
                                            label=kw
                                            size=Size::Sm
                                            on_click=Callback::new(move |_| {
                                                state.search_query.set(kw.to_string());
                                                page.set(1);
                                                run_search(kw.to_string(), source.get_untracked(), 1);
                                            })
                                        />
                                    }
                                }).collect_view()}
                            </div>
                        </Stack>
                    </Pad>
                </Card>

                <Card>
                    <Pad>
                        <Show
                            when=move || !loading.get()
                            fallback=|| view! {
                                <Center>
                                    <Cluster>
                                        <Spinner label="正在搜索" />
                                        <span class="aria-muted">"正在检索多平台音源..."</span>
                                    </Cluster>
                                </Center>
                            }
                        >
                            {move || {
                                if !has_searched.get() && results.with(|r| r.is_empty()) {
                                    view! {
                                        <Empty
                                            icon=IconName::SEARCH
                                            title="输入关键词开始搜索"
                                            desc="支持网易云、酷我、酷狗、QQ 音乐聚合检索"
                                        />
                                    }.into_any()
                                } else {
                                    view! {
                                        <Stack>
                                            <TrackList
                                                items=track_items
                                                active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                                                is_playing=Signal::derive(move || state.playing.get())
                                                on_play=Callback::new(move |key: String| {
                                                    let list = results.get_untracked();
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
                                                    let list = results.get_untracked();
                                                    if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                        let track = list[idx].clone();
                                                        ctx_menu.open_track(track, x, y, Some((list, idx)), None, None);
                                                    }
                                                })
                                                empty_text="没有找到相关歌曲"
                                            />

                                            {move || {
                                                let tot = total.get();
                                                let total_pages = tot.div_ceil(PAGE_LIMIT).max(1);
                                                (tot > PAGE_LIMIT).then(|| view! {
                                                    <Cluster end=true>
                                                        <Pagination
                                                            page=Signal::derive(move || page.get())
                                                            total_pages=total_pages
                                                            on_change=Callback::new(move |p: u32| {
                                                                page.set(p);
                                                                run_search(state.search_query.get_untracked(), source.get_untracked(), p);
                                                            })
                                                        />
                                                    </Cluster>
                                                })
                                            }}
                                        </Stack>
                                    }.into_any()
                                }
                            }}
                        </Show>
                    </Pad>
                </Card>
            </Stack>
        </Pad>
    }
}
