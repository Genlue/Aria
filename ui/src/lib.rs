mod components;
mod pages;
mod state;
mod tauri_bridge;
mod types;

use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use components::eq_dialog::EqDialog;
use components::now_playing::NowPlayingView;
use components::playlist_picker::PlaylistPickerDialog;
use components::queue_drawer::QueueDrawer;
use pages::discover::DiscoverPage;
use pages::library::{FavoritesPage, PlaylistsPage};
use pages::local::LocalPage;
use pages::search::SearchPage;
use pages::settings::SettingsPage;
use pages::sources::SourcesPage;
use state::PlayerState;
use types::AppPage;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    bootstrap(App);
}

#[component]
fn App() -> impl IntoView {
    let state = PlayerState::provide();

    // Global keyboard shortcuts (Space, ArrowLeft/Right, ArrowUp/Down)
    let kb_listener = window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
        if ev.is_composing() || ev.ctrl_key() || ev.meta_key() || ev.alt_key() {
            return;
        }
        if let Some(target) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let tag = target.tag_name().to_ascii_uppercase();
            if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                return;
            }
            if let Ok(html) = target.dyn_into::<web_sys::HtmlElement>() {
                if html.is_content_editable() {
                    return;
                }
            }
        }

        match ev.key().as_str() {
            " " => {
                ev.prevent_default();
                state.toggle_play();
            }
            "ArrowLeft" => {
                ev.prevent_default();
                let cur = state.current_ms.get_untracked();
                state.seek_ms(cur.saturating_sub(5000));
            }
            "ArrowRight" => {
                ev.prevent_default();
                let cur = state.current_ms.get_untracked();
                let dur = state.duration_ms.get_untracked();
                let next = if dur > 0 {
                    (cur + 5000).min(dur)
                } else {
                    cur + 5000
                };
                state.seek_ms(next);
            }
            "ArrowUp" => {
                ev.prevent_default();
                let vol = (state.volume.get_untracked() + 0.05).min(1.0);
                state.set_volume(vol);
            }
            "ArrowDown" => {
                ev.prevent_default();
                let vol = (state.volume.get_untracked() - 0.05).max(0.0);
                state.set_volume(vol);
            }
            _ => {}
        }
    });
    on_cleanup(move || kb_listener.remove());

    let theme_options = vec![
        SegmentedOption::new("light", "").icon(IconName::SUN).title("浅色模式"),
        SegmentedOption::new("dark", "").icon(IconName::MOON).title("深色模式"),
        SegmentedOption::new("system", "").icon(IconName::MONITOR).title("跟随系统"),
    ];

    let track_info = Signal::derive(move || state.player_track_info());

    view! {
        <AppShell nav_hidden=Signal::derive(move || state.nav_hidden.get()) class="aira-shell">
            <Toolbar>
                <ToolbarChrome>
                    <TrafficLights
                        maximized=Signal::derive(move || state.maximized.get())
                        on_close=Callback::new(|_| spawn_local(tauri_bridge::window_close()))
                        on_minimize=Callback::new(|_| spawn_local(tauri_bridge::window_minimize()))
                        on_zoom=Callback::new(move |_| {
                            spawn_local(async move {
                                if let Some(maxed) = tauri_bridge::window_toggle_maximize().await {
                                    state.maximized.set(maxed);
                                }
                            });
                        })
                    />
                    <Capsule size=CapsuleSize::Round class="l-chrome__toggle">
                        <IconButton
                            icon=IconName::PANEL_LEFT
                            label="切换侧边栏"
                            on_click=Callback::new(move |_| state.nav_hidden.update(|v| *v = !*v))
                        />
                    </Capsule>
                </ToolbarChrome>

                <ToolbarLead>
                    <ToolbarTitle title="Aira" subtitle="Liquid Glass" />
                </ToolbarLead>

                <ToolbarPills>
                    <Capsule size=CapsuleSize::Md>
                        <div
                            on:keydown=move |ev: web_sys::KeyboardEvent| {
                                if ev.key() == "Enter" && !ev.is_composing() {
                                    state.now_playing_open.set(false);
                                    state.active_page.set(AppPage::Search);
                                    state.search_trigger.update(|n| *n += 1);
                                }
                            }
                        >
                            <SearchField
                                value=Signal::derive(move || state.search_query.get())
                                placeholder="搜索歌曲 / 歌手"
                                width=172
                                on_input=Callback::new(move |v| state.search_query.set(v))
                            />
                        </div>
                    </Capsule>

                    <Capsule size=CapsuleSize::Auto>
                        <Segmented
                            options=theme_options
                            value=Signal::derive(move || state.settings.get().theme_mode)
                            label="主题切换"
                            on_change=Callback::new(move |m| {
                                let mut next = state.settings.get_untracked();
                                next.theme_mode = m;
                                state.apply_settings(next);
                            })
                        />
                    </Capsule>

                    <Capsule size=CapsuleSize::Round>
                        <IconButton
                            icon=IconName::SLIDERS
                            label="均衡器"
                            on_click=Callback::new(move |_| state.eq_open.set(true))
                        />
                    </Capsule>
                </ToolbarPills>
            </Toolbar>

            <NavColumn>
                <NavGroup>
                    <NavSection label="在线音乐" />
                    <NavItem
                        icon=IconName::COMPASS
                        label="发现音乐"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Discover && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Discover);
                        })
                    />
                    <NavItem
                        icon=IconName::SEARCH
                        label="聚合搜索"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Search && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Search);
                        })
                    />
                </NavGroup>

                <NavGroup>
                    <NavSection label="我的音乐" />
                    <NavItem
                        icon=IconName::HEART
                        label="我的收藏"
                        count=state.favorites.with(|f| f.len() as u32)
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Favorites && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Favorites);
                        })
                    />
                    <NavItem
                        icon=IconName::ALBUM
                        label="自建歌单"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Playlists && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Playlists);
                        })
                    />
                    <NavItem
                        icon=IconName::HARD_DRIVE
                        label="本地与下载"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Local && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Local);
                        })
                    />
                </NavGroup>

                <NavGroup>
                    <NavSection label="扩展与系统" />
                    <NavItem
                        icon=IconName::PUZZLE
                        label="音源管理"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Sources && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Sources);
                        })
                    />
                    <NavItem
                        icon=IconName::SETTINGS
                        label="设置"
                        selected=Signal::derive(move || state.active_page.get() == AppPage::Settings && !state.now_playing_open.get())
                        on_click=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Settings);
                        })
                    />
                </NavGroup>
            </NavColumn>

            <Main>
                <ScrollArea>
                    <Page>
                        <PageInset>
                            {move || match state.active_page.get() {
                                AppPage::Discover => view! { <DiscoverPage /> }.into_any(),
                                AppPage::Search => view! { <SearchPage /> }.into_any(),
                                AppPage::Favorites => view! { <FavoritesPage /> }.into_any(),
                                AppPage::Playlists => view! { <PlaylistsPage /> }.into_any(),
                                AppPage::Local => view! { <LocalPage /> }.into_any(),
                                AppPage::Sources => view! { <SourcesPage /> }.into_any(),
                                AppPage::Settings => view! { <SettingsPage /> }.into_any(),
                            }}
                        </PageInset>
                    </Page>
                </ScrollArea>
                <div class="c-topveil"></div>

                <NowPlayingView />

                <div class="aira-player-dock">
                    <PlayerBar
                        track=track_info
                        playing=Signal::derive(move || state.playing.get())
                        loading=Signal::derive(move || state.loading.get())
                        current_ms=Signal::derive(move || state.current_ms.get())
                        duration_ms=Signal::derive(move || state.duration_ms.get())
                        volume=Signal::derive(move || state.volume.get())
                        muted=Signal::derive(move || state.muted.get())
                        play_mode=Signal::derive(move || state.play_mode.get())
                        lyrics_open=Signal::derive(move || state.now_playing_open.get())
                        queue_open=Signal::derive(move || state.queue_open.get())
                        spectrum=Signal::derive(move || state.spectrum.get())
                        on_toggle_play=Callback::new(move |_| state.toggle_play())
                        on_prev=Callback::new(move |_| state.play_prev())
                        on_next=Callback::new(move |_| state.play_next())
                        on_seek=Callback::new(move |ms| state.seek_ms(ms))
                        on_volume=Callback::new(move |v| state.set_volume(v))
                        on_toggle_mute=Callback::new(move |_| state.toggle_mute())
                        on_cycle_mode=Callback::new(move |_| state.cycle_play_mode())
                        on_toggle_like=Callback::new(move |_| {
                            if let Some(t) = state.current_track.get_untracked() {
                                state.toggle_favorite(t);
                            }
                        })
                        on_toggle_lyrics=Callback::new(move |_| {
                            state.now_playing_open.update(|v| *v = !*v);
                        })
                        on_toggle_queue=Callback::new(move |_| {
                            state.queue_open.update(|v| *v = !*v);
                        })
                        on_open_now_playing=Callback::new(move |_| {
                            state.now_playing_open.update(|v| *v = !*v);
                        })
                        on_open_quality=Callback::new(move |_| {
                            state.now_playing_open.set(false);
                            state.active_page.set(AppPage::Settings);
                        })
                    />
                </div>
            </Main>

            <QueueDrawer />
            <EqDialog />
            <PlaylistPickerDialog />
        </AppShell>
    }
}
