mod components;
mod pages;
mod state;
mod tauri_bridge;
mod types;

use glass_design::prelude::*;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use components::context_menu::{ContextMenuController, ContextMenuHost};
use components::eq_dialog::EqDialog;
use components::fallback_picker::FallbackPickerDialog;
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
    let ctx_menu = ContextMenuController::provide();
    let is_win_controls = move || state.settings.get().window_controls_style == "windows";

    // 切换页面时清空当前页搜索过滤词，避免跨页残留
    Effect::new(move |_| {
        let _ = state.active_page.get();
        state.page_search_query.set(String::new());
    });

    // 切换深浅主题时同步清理 GlassDesign v1.0.0 镜片上可能残留的旧 data-gd-contrast 属性，
    // 防止从深色切回浅色时顶栏胶囊仍保持白字低对比状态。
    Effect::new(move |_| {
        let mode = state.settings.get().theme_mode;
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            let target_contrast = if mode == "dark" {
                Some("dark")
            } else if mode == "light" {
                Some("light")
            } else {
                doc.document_element()
                    .and_then(|r| r.get_attribute("data-theme"))
                    .as_deref()
                    .map(|t| if t == "dark" { "dark" } else { "light" })
            };
            if let Some(c) = target_contrast {
                if let Ok(nodes) = doc.query_selector_all(".aria-shell [data-gd-contrast]") {
                    for i in 0..nodes.length() {
                        if let Some(el) = nodes.get(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) {
                            let _ = el.set_attribute("data-gd-contrast", c);
                        }
                    }
                }
            }
        }
    });

    // Global keyboard shortcuts (Space, ArrowLeft/Right, Ctrl+ArrowLeft/Right, Alt+ArrowLeft/Right, ArrowUp/Down, M)
    let kb_listener = window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
        if ev.is_composing() || ev.meta_key() {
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

        if ev.alt_key() {
            match ev.key().as_str() {
                "ArrowLeft" => {
                    ev.prevent_default();
                    state.go_back();
                }
                "ArrowRight" => {
                    ev.prevent_default();
                    state.go_forward();
                }
                _ => {}
            }
            return;
        }

        if ev.ctrl_key() {
            match ev.key().as_str() {
                "ArrowLeft" => {
                    ev.prevent_default();
                    state.play_prev();
                }
                "ArrowRight" => {
                    ev.prevent_default();
                    state.play_next();
                }
                _ => {}
            }
            return;
        }

        match ev.key().as_str() {
            "Escape" => {
                if !ev.default_prevented() && state.now_playing_open.get_untracked() {
                    ev.prevent_default();
                    state.now_playing_open.set(false);
                }
            }
            " " => {
                ev.prevent_default();
                state.toggle_play();
            }
            "m" | "M" => {
                ev.prevent_default();
                state.toggle_mute();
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

    let track_info = Signal::derive(move || state.player_track_info());

    // 底部播放栏上拉抽屉手势状态（收起态 → 上拉实时预览 → 松手吸附至完全展开或完全收起）
    #[derive(Clone, Copy)]
    struct DockDrag {
        pointer_id: i32,
        start_x: f64,
        start_y: f64,
        last_y: f64,
        last_t: f64,
        velocity_up: f64,
        engaged: bool,
        from_grabber: bool,
    }
    let dock_ref = NodeRef::<html::Div>::new();
    let dock_grabber_ref = NodeRef::<html::Button>::new();
    let dock_drag = StoredValue::new_local(None::<DockDrag>);
    let suppress_dock_click = StoredValue::new_local(false);

    let dock_vh = || {
        web_sys::window()
            .and_then(|w| w.inner_height().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(720.0)
            .max(320.0)
    };

    let finish_dock_drag = move |cancelled: bool, pointer_id: i32| {
        let Some(tr) = dock_drag.get_value() else {
            return;
        };
        if tr.pointer_id != pointer_id {
            return;
        }
        dock_drag.set_value(None);
        state.now_playing_drag_p.set(None);

        if cancelled {
            return;
        }
        if !tr.engaged {
            if tr.from_grabber {
                state.now_playing_open.set(true);
            }
            return;
        }

        // 已触发上拉拖拽，吃掉松手后可能冒泡的 click（避免取消回弹后又被 trackbtn 打开）
        suppress_dock_click.set_value(true);
        let vh = dock_vh();
        let travel = (vh * 0.72).max(320.0);
        let up = (tr.start_y - tr.last_y).max(0.0);
        let threshold = (vh * 0.16).min(110.0);
        let recent = (js_sys::Date::now() - tr.last_t) < 110.0;
        let vel_p = if recent {
            (tr.velocity_up * 1000.0 / travel).clamp(-6.0, 6.0)
        } else {
            0.0
        };
        state.now_playing_drag_vel.set(vel_p);
        let flick = recent && tr.velocity_up > 0.45 && up > 16.0;

        if up >= threshold || flick {
            state.now_playing_open.set(true);
        } else {
            state.now_playing_open.set(false);
        }
    };

    let update_dock_drag = move |ev: &web_sys::PointerEvent, capture_dock: bool| {
        let Some(mut tr) = dock_drag.get_value() else {
            return;
        };
        if ev.pointer_id() != tr.pointer_id {
            return;
        }
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        let now = js_sys::Date::now();
        let dx = x - tr.start_x;
        let up = tr.start_y - y;

        if !tr.engaged {
            if tr.from_grabber {
                if up.abs() < 4.0 {
                    return;
                }
                tr.engaged = true;
            } else if up > 10.0 && up > dx.abs() * 1.35 {
                tr.engaged = true;
                if capture_dock {
                    if let Some(el) = dock_ref.get() {
                        let _ = el.set_pointer_capture(tr.pointer_id);
                    }
                }
            } else if dx.abs() > 10.0 || up < -10.0 {
                dock_drag.set_value(None);
                return;
            } else {
                return;
            }
        }

        let dt = now - tr.last_t;
        if dt >= 4.0 {
            let inst_v = (tr.last_y - y) / dt;
            tr.velocity_up = tr.velocity_up * 0.4 + inst_v * 0.6;
            tr.last_t = now;
        }
        tr.last_y = y;
        dock_drag.set_value(Some(tr));

        let travel = (dock_vh() * 0.72).max(320.0);
        let raw = up / travel;
        let next_p = if raw > 1.0 {
            1.0 + ((raw - 1.0) * 0.14).min(0.08)
        } else if raw < 0.0 {
            (raw * 0.14).max(-0.08)
        } else {
            raw
        };
        state.now_playing_drag_p.set(Some(next_p));
    };

    let on_dock_grabber_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 || state.now_playing_open.get_untracked() {
            return;
        }
        ev.stop_propagation();
        ev.prevent_default();
        if let Some(el) = dock_grabber_ref.get() {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        dock_drag.set_value(Some(DockDrag {
            pointer_id: ev.pointer_id(),
            start_x: x,
            start_y: y,
            last_y: y,
            last_t: js_sys::Date::now(),
            velocity_up: 0.0,
            engaged: false,
            from_grabber: true,
        }));
    };

    let on_dock_grabber_move = move |ev: web_sys::PointerEvent| {
        update_dock_drag(&ev, false);
    };

    let on_dock_grabber_up = move |ev: web_sys::PointerEvent| {
        if let Some(el) = dock_grabber_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_dock_drag(false, ev.pointer_id());
    };

    let on_dock_grabber_cancel = move |ev: web_sys::PointerEvent| {
        if let Some(el) = dock_grabber_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_dock_drag(true, ev.pointer_id());
    };

    let on_dock_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0
            || state.now_playing_open.get_untracked()
            || dock_drag.get_value().is_some()
        {
            return;
        }
        if let Some(target) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            if target
                .closest("[role='slider'], .c-slider, input, textarea, select")
                .ok()
                .flatten()
                .is_some()
            {
                return;
            }
        }
        suppress_dock_click.set_value(false);
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        dock_drag.set_value(Some(DockDrag {
            pointer_id: ev.pointer_id(),
            start_x: x,
            start_y: y,
            last_y: y,
            last_t: js_sys::Date::now(),
            velocity_up: 0.0,
            engaged: false,
            from_grabber: false,
        }));
    };

    let on_dock_move = move |ev: web_sys::PointerEvent| {
        update_dock_drag(&ev, true);
    };

    let on_dock_up = move |ev: web_sys::PointerEvent| {
        if let Some(el) = dock_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_dock_drag(false, ev.pointer_id());
    };

    let on_dock_cancel = move |ev: web_sys::PointerEvent| {
        if let Some(el) = dock_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_dock_drag(true, ev.pointer_id());
    };

    let command_palette_open = RwSignal::new(false);
    let command_actions = Signal::derive(move || {
        let playing = state.playing.get();
        vec![
            GlassCommandAction::new("nav:discover", "前往发现音乐").icon(IconName::COMPASS),
            GlassCommandAction::new("nav:search", "前往聚合搜索").icon(IconName::SEARCH),
            GlassCommandAction::new("nav:favorites", "前往我的收藏").icon(IconName::HEART),
            GlassCommandAction::new("nav:playlists", "前往自建歌单").icon(IconName::ALBUM),
            GlassCommandAction::new("nav:local", "前往本地与下载").icon(IconName::HARD_DRIVE),
            GlassCommandAction::new("nav:sources", "前往音源管理").icon(IconName::PUZZLE),
            GlassCommandAction::new("nav:settings", "前往设置").icon(IconName::SETTINGS),
            GlassCommandAction::new("play:toggle", if playing { "暂停播放" } else { "开始播放" })
                .icon(if playing { IconName::PAUSE } else { IconName::PLAY })
                .shortcut("Space"),
            GlassCommandAction::new("play:prev", "上一首").icon(media_icons::SKIP_BACK).shortcut("Ctrl+←"),
            GlassCommandAction::new("play:next", "下一首").icon(media_icons::SKIP_FORWARD).shortcut("Ctrl+→"),
            GlassCommandAction::new("ui:eq", "打开均衡器").icon(IconName::SLIDERS),
            GlassCommandAction::new("ui:now_playing", "切换沉浸播放").icon(media_icons::MUSIC),
        ]
    });
    let on_command_execute = Callback::new(move |id: String| match id.as_str() {
        "nav:discover" => state.navigate_to(AppPage::Discover),
        "nav:search" => state.navigate_to(AppPage::Search),
        "nav:favorites" => state.navigate_to(AppPage::Favorites),
        "nav:playlists" => state.navigate_to(AppPage::Playlists),
        "nav:local" => state.navigate_to(AppPage::Local),
        "nav:sources" => state.navigate_to(AppPage::Sources),
        "nav:settings" => state.navigate_to(AppPage::Settings),
        "play:toggle" => state.toggle_play(),
        "play:prev" => state.play_prev(),
        "play:next" => state.play_next(),
        "ui:eq" => state.eq_open.set(true),
        "ui:now_playing" => state.now_playing_open.update(|v| *v = !*v),
        _ => {}
    });

    let active_title = Signal::derive(move || match state.active_page.get() {
        AppPage::Discover => "发现音乐".to_string(),
        AppPage::Search => "聚合搜索".to_string(),
        AppPage::Favorites => "我的收藏".to_string(),
        AppPage::Playlists => "自建歌单".to_string(),
        AppPage::Local => "本地与下载".to_string(),
        AppPage::Sources => "音源管理".to_string(),
        AppPage::Settings => "设置".to_string(),
    });

    let chrome_slot: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            // 红绿灯已提升至最顶层（.aria-window-lights），Windows 样式时控件位于右上角，此处按需占位
            {move || (!is_win_controls()).then(|| view! { <div class="aria-lights-spacer" aria-hidden="true"></div> })}
        }
        .into_any()
    });

    let toolbar_lead_slot: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <NavPair
                can_back=Signal::derive(move || state.can_go_back())
                can_forward=Signal::derive(move || state.can_go_forward())
                on_back=Callback::new(move |_| state.go_back())
                on_forward=Callback::new(move |_| state.go_forward())
            />
        }
        .into_any()
    });

    let toolbar_actions_slot: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <Capsule size=CapsuleSize::Md>
                {move || {
                    let page = state.active_page.get();
                    let placeholder = match page {
                        AppPage::Discover => "搜索榜单 / 热门歌单",
                        AppPage::Search => "聚合搜索歌曲 / 歌手",
                        AppPage::Favorites => "搜索我的收藏",
                        AppPage::Playlists => "搜索当前歌单曲目",
                        AppPage::Local => "搜索本地 / 已下载",
                        AppPage::Sources => "搜索自定义音源",
                        AppPage::Settings => "搜索设置项",
                    };
                    let is_global_search = page == AppPage::Search;
                    view! {
                        <div
                            on:keydown=move |ev: web_sys::KeyboardEvent| {
                                if ev.key() == "Enter" && !ev.is_composing() && is_global_search {
                                    state.search_trigger.update(|n| *n += 1);
                                }
                            }
                        >
                            <SearchField
                                value=Signal::derive(move || {
                                    if is_global_search {
                                        state.search_query.get()
                                    } else {
                                        state.page_search_query.get()
                                    }
                                })
                                placeholder=placeholder
                                on_input=Callback::new(move |v| {
                                    if is_global_search {
                                        state.search_query.set(v);
                                    } else {
                                        state.page_search_query.set(v);
                                    }
                                })
                            />
                        </div>
                    }
                }}
            </Capsule>

            <Capsule size=CapsuleSize::Round>
                <IconButton
                    icon=IconName::SPARKLES
                    label="命令面板 (Ctrl+K)"
                    on_click=Callback::new(move |_| command_palette_open.set(true))
                />
            </Capsule>

            <Capsule size=CapsuleSize::Round>
                <ThemeToggle
                    on_change=Callback::new(move |mode: ThemeMode| {
                        let mut next = state.settings.get_untracked();
                        next.theme_mode = mode.as_str().to_string();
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
            {move || is_win_controls().then(|| view! { <div class="aria-wincontrols-spacer" aria-hidden="true"></div> })}
        }
        .into_any()
    });

    let sidebar_slot: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <div class="aria-nav-brand">
                {move || {
                    let ver = state.app_version.get();
                    let sub = if ver.is_empty() {
                        "Music Player".to_string()
                    } else {
                        format!("v{ver}")
                    };
                    view! {
                        <NavInfo
                            avatar="favicon.ico"
                            app_icon=true
                            title="Aria"
                            subtitle=sub
                            on_click=Callback::new(move |_| state.navigate_to(AppPage::Discover))
                        />
                    }
                }}
            </div>

            <NavGroup>
                <NavSection label="在线音乐" />
                <NavItem
                    icon=IconName::COMPASS
                    label="发现音乐"
                    selected=Signal::derive(move || state.active_page.get() == AppPage::Discover && !state.now_playing_open.get())
                    on_click=Callback::new(move |_| state.navigate_to(AppPage::Discover))
                />
                <NavItem
                    icon=IconName::SEARCH
                    label="聚合搜索"
                    selected=Signal::derive(move || state.active_page.get() == AppPage::Search && !state.now_playing_open.get())
                    on_click=Callback::new(move |_| state.navigate_to(AppPage::Search))
                />
            </NavGroup>

            <NavGroup>
                <NavSection label="我的音乐" />
                {move || {
                    let fav_count = state.favorites.with(|f| f.len() as u32);
                    view! {
                        <NavItem
                            icon=IconName::HEART
                            label="我的收藏"
                            count=fav_count
                            selected=Signal::derive(move || state.active_page.get() == AppPage::Favorites && !state.now_playing_open.get())
                            on_click=Callback::new(move |_| state.navigate_to(AppPage::Favorites))
                        />
                    }
                }}
                {move || {
                    let pl_count = state.playlists.with(|p| p.len() as u32);
                    view! {
                        <NavItem
                            icon=IconName::ALBUM
                            label="自建歌单"
                            count=pl_count
                            selected=Signal::derive(move || {
                                if state.active_page.get() != AppPage::Playlists || state.now_playing_open.get() {
                                    return false;
                                }
                                let sel_id = state.selected_playlist_id.get();
                                !sel_id.as_deref().is_some_and(|id| {
                                    state.playlists.with(|pls| pls.iter().any(|p| p.pinned && p.id == id))
                                })
                            })
                            on_click=Callback::new(move |_| state.navigate_to(AppPage::Playlists))
                        />
                    }
                }}
                <NavItem
                    icon=IconName::HARD_DRIVE
                    label="本地与下载"
                    selected=Signal::derive(move || state.active_page.get() == AppPage::Local && !state.now_playing_open.get())
                    on_click=Callback::new(move |_| state.navigate_to(AppPage::Local))
                />
            </NavGroup>

            {move || {
                let pinned = state.playlists.with(|pls| {
                    pls.iter().filter(|p| p.pinned).cloned().collect::<Vec<_>>()
                });
                (!pinned.is_empty()).then(|| {
                    view! {
                        <NavGroup>
                            <NavSection label="快捷歌单" />
                            {pinned.into_iter().map(|pl| {
                                let pid_sel = pl.id.clone();
                                let pid_nav = pl.id.clone();
                                let pid_ctx = pl.id.clone();
                                let count = pl.tracks.len() as u32;
                                view! {
                                    <div
                                        on:contextmenu=move |ev: web_sys::MouseEvent| {
                                            ev.prevent_default();
                                            ev.stop_propagation();
                                            ctx_menu.open_playlist(
                                                pid_ctx.clone(),
                                                ev.client_x() as f64,
                                                ev.client_y() as f64,
                                            );
                                        }
                                    >
                                        <NavItem
                                            icon=IconName::PIN
                                            label=pl.name
                                            count=count
                                            selected=Signal::derive(move || {
                                                state.active_page.get() == AppPage::Playlists
                                                    && state.selected_playlist_id.get().as_deref() == Some(pid_sel.as_str())
                                                    && !state.now_playing_open.get()
                                            })
                                            on_click=Callback::new(move |_| state.navigate_to_playlist(pid_nav.clone()))
                                        />
                                    </div>
                                }
                            }).collect_view()}
                        </NavGroup>
                    }
                })
            }}

            <NavGroup>
                <NavSection label="扩展与系统" />
                <NavItem
                    icon=IconName::PUZZLE
                    label="音源管理"
                    selected=Signal::derive(move || state.active_page.get() == AppPage::Sources && !state.now_playing_open.get())
                    on_click=Callback::new(move |_| state.navigate_to(AppPage::Sources))
                />
                <NavItem
                    icon=IconName::SETTINGS
                    label="设置"
                    selected=Signal::derive(move || state.active_page.get() == AppPage::Settings && !state.now_playing_open.get())
                    on_click=Callback::new(move |_| state.navigate_to(AppPage::Settings))
                />
            </NavGroup>
        }
        .into_any()
    });

    let bottom_bar_slot: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <GlassBottomBar class="aria-bottom-bar">
                <div
                    class="aria-player-dock"
                    node_ref=dock_ref
                    on:pointerdown=on_dock_down
                    on:pointermove=on_dock_move
                    on:pointerup=on_dock_up
                    on:pointercancel=on_dock_cancel
                    on:click=move |ev: web_sys::MouseEvent| {
                        if suppress_dock_click.get_value() {
                            suppress_dock_click.set_value(false);
                            return;
                        }
                        if state.now_playing_open.get_untracked() {
                            return;
                        }
                        if let Some(target) = ev
                            .target()
                            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        {
                            if target
                                .closest("button, a, input, textarea, select, [role='slider'], .c-slider, [role='button'], .c-btn, .c-icon-btn, .c-iconbtn, .c-range")
                                .ok()
                                .flatten()
                                .is_some()
                            {
                                return;
                            }
                        }
                        state.now_playing_open.set(true);
                    }
                >
                    <button
                        type="button"
                        class="aria-dock-grabber"
                        node_ref=dock_grabber_ref
                        aria-label="上拉或点击展开沉浸播放"
                        title="上拉或点击展开沉浸播放"
                        on:pointerdown=on_dock_grabber_down
                        on:pointermove=on_dock_grabber_move
                        on:pointerup=on_dock_grabber_up
                        on:pointercancel=on_dock_grabber_cancel
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ev.key() == "Enter" || ev.key() == " " {
                                ev.prevent_default();
                                state.now_playing_open.set(true);
                            }
                        }
                    >
                        <span></span>
                    </button>
                    <GlassSurface kind=GlassSurfaceKind::Panel class="aria-player-dock__glass">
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
                                if suppress_dock_click.get_value() {
                                    suppress_dock_click.set_value(false);
                                    return;
                                }
                                state.now_playing_open.update(|v| *v = !*v);
                            })
                            on_open_quality=Callback::new(move |_| {
                                state.navigate_to(AppPage::Settings);
                            })
                        />
                    </GlassSurface>
                </div>
            </GlassBottomBar>
        }
        .into_any()
    });

    view! {
        <div class="aria-shell-root aria-shell">
            <GlassFrameworkApp
                title=active_title
                nav_hidden=Signal::derive(move || state.nav_hidden.get())
                on_nav_hidden_change=Callback::new(move |v| state.nav_hidden.set(v))
                chrome=chrome_slot
                toolbar_lead=toolbar_lead_slot
                toolbar_actions=toolbar_actions_slot
                sidebar=sidebar_slot
                bottom_bar=bottom_bar_slot
                bottom_auto_minimize=false
            >
                {move || match state.active_page.get() {
                    AppPage::Discover => view! { <DiscoverPage /> }.into_any(),
                    AppPage::Search => view! { <SearchPage /> }.into_any(),
                    AppPage::Favorites => view! { <FavoritesPage /> }.into_any(),
                    AppPage::Playlists => view! { <PlaylistsPage /> }.into_any(),
                    AppPage::Local => view! { <LocalPage /> }.into_any(),
                    AppPage::Sources => view! { <SourcesPage /> }.into_any(),
                    AppPage::Settings => view! { <SettingsPage /> }.into_any(),
                }}
            </GlassFrameworkApp>

            <GlassCommandPalette
                open=command_palette_open
                on_open_change=Callback::new(move |v| command_palette_open.set(v))
                on_close=Callback::new(move |_| command_palette_open.set(false))
                actions=command_actions
                placeholder="输入命令或页面名称 (Ctrl+K)..."
                on_execute=on_command_execute
            />

            // 沉浸播放页抽屉（z-index: 60）：拉起时插入在红绿灯次一层
            <NowPlayingView />

            // 全局唯一窗口控件（z-index: 70）：永远位于顶栏与沉浸播放页最上层
            {move || {
                let np_open = move || {
                    (state.now_playing_open.get()
                        || state.now_playing_drag_p.get().is_some_and(|p| p > 0.5))
                        .then_some("1")
                };
                if is_win_controls() {
                    view! {
                        <div class="aria-window-controls" data-np-open=np_open>
                            <WindowsControlsCapsule
                                maximized=Signal::derive(move || state.maximized.get())
                                on_minimize=Callback::new(|_| spawn_local(tauri_bridge::window_minimize()))
                                on_maximize=Callback::new(move |_| {
                                    spawn_local(async move {
                                        if let Some(maxed) = tauri_bridge::window_toggle_maximize().await {
                                            state.maximized.set(maxed);
                                        }
                                    });
                                })
                                on_close=Callback::new(|_| spawn_local(tauri_bridge::window_close()))
                            />
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="aria-window-lights" data-np-open=np_open>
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
                        </div>
                    }.into_any()
                }
            }}

            <QueueDrawer />
            <EqDialog />
            <PlaylistPickerDialog />
            <FallbackPickerDialog />
            <ContextMenuHost />
        </div>
    }
}

/// 自绘全局 Windows 三控件液态玻璃胶囊（最小化 / 最大化或还原 / 关闭）。
#[component]
fn WindowsControlsCapsule(
    #[prop(into, optional)] maximized: MaybeProp<bool>,
    #[prop(optional)] on_minimize: Option<Callback<()>>,
    #[prop(optional)] on_maximize: Option<Callback<()>>,
    #[prop(optional)] on_close: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <Capsule size=CapsuleSize::Sm class="c-capsule--wincontrols">
            <button
                type="button"
                class="c-wincontrols__btn c-wincontrols__btn--min"
                title="最小化"
                aria-label="最小化窗口"
                on:click=move |_| {
                    if let Some(cb) = on_minimize {
                        cb.run(());
                    }
                }
            >
                <svg class="c-wincontrols__svg" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                    <line x1="3.5" y1="8" x2="12.5" y2="8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
                </svg>
            </button>
            <button
                type="button"
                class="c-wincontrols__btn c-wincontrols__btn--max"
                title=move || if maximized.get().unwrap_or(false) { "还原" } else { "最大化" }
                aria-label=move || if maximized.get().unwrap_or(false) { "还原窗口" } else { "最大化窗口" }
                on:click=move |_| {
                    if let Some(cb) = on_maximize {
                        cb.run(());
                    }
                }
            >
                {move || {
                    if maximized.get().unwrap_or(false) {
                        view! {
                            <svg class="c-wincontrols__svg" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                                <rect x="3.2" y="5.2" width="7.6" height="7.6" rx="1.3" fill="none" stroke="currentColor" stroke-width="1.3" />
                                <path d="M5.5 5.2V4.3c0-.72.58-1.3 1.3-1.3h4.9c.72 0 1.3.58 1.3 1.3v4.9c0 .72-.58 1.3-1.3 1.3h-.9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
                            </svg>
                        }.into_any()
                    } else {
                        view! {
                            <svg class="c-wincontrols__svg" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                                <rect x="3.5" y="3.5" width="9" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" />
                            </svg>
                        }.into_any()
                    }
                }}
            </button>
            <button
                type="button"
                class="c-wincontrols__btn c-wincontrols__btn--close"
                title="关闭"
                aria-label="关闭窗口"
                on:click=move |_| {
                    if let Some(cb) = on_close {
                        cb.run(());
                    }
                }
            >
                <svg class="c-wincontrols__svg" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                    <path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
                </svg>
            </button>
        </Capsule>
    }
}
