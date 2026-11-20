use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::reactive::owner::LocalStorage;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::state::{play_mode_to_str, PlayerState};
use crate::tauri_bridge;
use crate::types::{AppPage, Track};

#[derive(Clone)]
pub enum ContextMenuKind {
    Track {
        track: Track,
        play_list: Option<(Vec<Track>, usize)>,
        queue_index: Option<usize>,
        playlist_id: Option<String>,
    },
    Editable {
        element: web_sys::HtmlElement,
        is_readonly: bool,
        has_selection: bool,
        has_value: bool,
        sel_start: usize,
        sel_end: usize,
        selected_text: String,
    },
    General {
        selected_text: String,
    },
}

#[derive(Clone)]
struct ContextMenuRequest {
    seq: u64,
    x: f64,
    y: f64,
    kind: ContextMenuKind,
}

#[derive(Clone, Copy)]
pub struct ContextMenuController {
    request: RwSignal<Option<ContextMenuRequest>, LocalStorage>,
    open: RwSignal<bool>,
    seq: RwSignal<u64>,
}

impl ContextMenuController {
    pub fn provide() -> Self {
        let ctrl = Self {
            request: RwSignal::new_local(None),
            open: RwSignal::new(false),
            seq: RwSignal::new(0),
        };
        provide_context(ctrl);
        ctrl
    }

    pub fn use_controller() -> Self {
        expect_context::<Self>()
    }

    pub fn close(self) {
        self.open.set(false);
    }

    fn show(self, x: f64, y: f64, kind: ContextMenuKind) {
        let next = self.seq.get_untracked().wrapping_add(1);
        self.seq.set(next);
        self.request.set(Some(ContextMenuRequest {
            seq: next,
            x,
            y,
            kind,
        }));
        self.open.set(true);
    }

    pub fn open_track(
        self,
        track: Track,
        x: f64,
        y: f64,
        play_list: Option<(Vec<Track>, usize)>,
        queue_index: Option<usize>,
        playlist_id: Option<String>,
    ) {
        self.show(
            x,
            y,
            ContextMenuKind::Track {
                track,
                play_list,
                queue_index,
                playlist_id,
            },
        );
    }

    pub fn open_editable(self, el: web_sys::HtmlElement, x: f64, y: f64) {
        let (val, is_readonly, sel_start, sel_end) = read_editable_state(&el);
        let selected_text = utf16_slice(&val, sel_start, sel_end);
        self.show(
            x,
            y,
            ContextMenuKind::Editable {
                element: el,
                is_readonly,
                has_selection: sel_end > sel_start,
                has_value: !val.is_empty(),
                sel_start,
                sel_end,
                selected_text,
            },
        );
    }

    pub fn open_general(self, x: f64, y: f64, selected_text: String) {
        self.show(x, y, ContextMenuKind::General { selected_text });
    }
}

fn utf16_slice(s: &str, start: usize, end: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    let lo = start.min(units.len());
    let hi = end.min(units.len()).max(lo);
    String::from_utf16_lossy(&units[lo..hi])
}

fn utf16_replace(s: &str, start: usize, end: usize, insert: &str) -> (String, usize) {
    let units: Vec<u16> = s.encode_utf16().collect();
    let lo = start.min(units.len());
    let hi = end.min(units.len()).max(lo);
    let ins: Vec<u16> = insert.encode_utf16().collect();
    let caret = lo + ins.len();
    let mut out = Vec::with_capacity(units.len() - (hi - lo) + ins.len());
    out.extend_from_slice(&units[..lo]);
    out.extend_from_slice(&ins);
    out.extend_from_slice(&units[hi..]);
    (String::from_utf16_lossy(&out), caret)
}

fn read_editable_state(el: &web_sys::HtmlElement) -> (String, bool, usize, usize) {
    if let Some(input) = el.dyn_ref::<web_sys::HtmlInputElement>() {
        let val = input.value();
        let ro = input.read_only() || input.disabled();
        let len = val.encode_utf16().count();
        let s = input.selection_start().ok().flatten().unwrap_or(len as u32) as usize;
        let e = input.selection_end().ok().flatten().unwrap_or(s as u32) as usize;
        return (val, ro, s.min(len), e.min(len));
    }
    if let Some(ta) = el.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        let val = ta.value();
        let ro = ta.read_only() || ta.disabled();
        let len = val.encode_utf16().count();
        let s = ta.selection_start().ok().flatten().unwrap_or(len as u32) as usize;
        let e = ta.selection_end().ok().flatten().unwrap_or(s as u32) as usize;
        return (val, ro, s.min(len), e.min(len));
    }
    (String::new(), true, 0, 0)
}

fn write_editable_value(el: &web_sys::HtmlElement, value: &str, caret: usize) {
    let caret_u32 = caret as u32;
    if let Some(input) = el.dyn_ref::<web_sys::HtmlInputElement>() {
        input.set_value(value);
        let _ = input.focus();
        let _ = input.set_selection_range(caret_u32, caret_u32);
    } else if let Some(ta) = el.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        ta.set_value(value);
        let _ = ta.focus();
        let _ = ta.set_selection_range(caret_u32, caret_u32);
    }
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    if let Ok(ev) = web_sys::Event::new_with_event_init_dict("input", &init) {
        let _ = el.dispatch_event(&ev);
    }
}

fn select_all_editable(el: &web_sys::HtmlElement) {
    if let Some(input) = el.dyn_ref::<web_sys::HtmlInputElement>() {
        let _ = input.focus();
        input.select();
    } else if let Some(ta) = el.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        let _ = ta.focus();
        ta.select();
    }
}

fn copy_to_clipboard(text: String, toast_msg: &'static str) {
    if text.is_empty() {
        return;
    }
    spawn_local(async move {
        let Some(win) = web_sys::window() else { return };
        let clipboard = win.navigator().clipboard();
        let promise = clipboard.write_text(&text);
        if JsFuture::from(promise).await.is_ok() {
            toast(toast_msg);
        }
    });
}

fn is_text_input(el: &web_sys::Element) -> Option<web_sys::HtmlElement> {
    let found = el.closest("input, textarea").ok().flatten()?;
    if let Some(input) = found.dyn_ref::<web_sys::HtmlInputElement>() {
        let kind = input.type_().to_ascii_lowercase();
        let text_like = matches!(
            kind.as_str(),
            "" | "text" | "search" | "url" | "email" | "password" | "tel" | "number"
        );
        if !text_like {
            return None;
        }
    }
    found.dyn_into::<web_sys::HtmlElement>().ok()
}

fn current_page_selection() -> String {
    web_sys::window()
        .and_then(|w| w.get_selection().ok().flatten())
        .and_then(|s| s.to_string().as_string())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn shorten(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn build_track_items(
    state: PlayerState,
    track: &Track,
    queue_index: Option<usize>,
    playlist_id: Option<&str>,
) -> Vec<MenuItem> {
    let key = track.key();
    let liked = state
        .favorites
        .with_untracked(|favs| favs.iter().any(|t| t.key() == key));
    let mut items = vec![MenuItem::new("track:play", "立即播放").icon(IconName::PLAY)];

    if queue_index.is_some() {
        items.push(
            MenuItem::new("track:remove_queue", "移出播放队列")
                .icon(IconName::TRASH)
                .danger(),
        );
    } else {
        items.push(MenuItem::new("track:add_queue", "加入播放队列").icon(IconName::PLUS));
    }

    items.push(
        MenuItem::new(
            "track:like",
            if liked {
                "取消喜欢"
            } else {
                "添加到我喜欢的音乐"
            },
        )
        .icon(if liked {
            media_icons::HEART_FILLED
        } else {
            IconName::HEART
        })
        .separator_before(),
    );
    items.push(MenuItem::new("track:add_playlist", "添加到歌单…").icon(media_icons::LIST_MUSIC));

    if track.source != "local" {
        items.push(MenuItem::new("track:download", "下载到本地").icon(IconName::DOWNLOAD));
    }

    if playlist_id.is_some() {
        items.push(
            MenuItem::new("track:remove_playlist", "从当前歌单移除")
                .icon(IconName::TRASH)
                .danger(),
        );
    }

    let artist_trimmed = track.artist.trim();
    if !artist_trimmed.is_empty() {
        items.push(
            MenuItem::new(
                "track:search_artist",
                format!("搜索歌手「{}」", shorten(artist_trimmed, 14)),
            )
            .icon(IconName::SEARCH)
            .separator_before(),
        );
        items.push(MenuItem::new("track:copy_info", "复制歌曲信息").icon(IconName::COPY));
    } else {
        items.push(
            MenuItem::new("track:copy_info", "复制歌曲信息")
                .icon(IconName::COPY)
                .separator_before(),
        );
    }

    items
}

fn build_editable_items(
    is_readonly: bool,
    has_selection: bool,
    has_value: bool,
) -> Vec<MenuItem> {
    let mut cut = MenuItem::new("edit:cut", "剪切")
        .icon(IconName::SQUARE_PEN)
        .shortcut("Ctrl+X");
    if is_readonly || !has_selection {
        cut = cut.disabled();
    }

    let mut copy = MenuItem::new("edit:copy", "复制")
        .icon(IconName::COPY)
        .shortcut("Ctrl+C");
    if !has_selection {
        copy = copy.disabled();
    }

    let mut paste = MenuItem::new("edit:paste", "粘贴")
        .icon(IconName::FILE_TEXT)
        .shortcut("Ctrl+V");
    if is_readonly {
        paste = paste.disabled();
    }

    let mut select_all = MenuItem::new("edit:select_all", "全选")
        .icon(IconName::SQUARE_CHECK)
        .shortcut("Ctrl+A")
        .separator_before();
    if !has_value {
        select_all = select_all.disabled();
    }

    let mut clear = MenuItem::new("edit:clear", "清空")
        .icon(IconName::TRASH)
        .danger();
    if is_readonly || !has_value {
        clear = clear.disabled();
    }

    vec![cut, copy, paste, select_all, clear]
}

fn build_general_items(state: PlayerState, selected_text: &str) -> Vec<MenuItem> {
    let has_track = state.current_track.with_untracked(|t| t.is_some());
    let has_queue = state.queue.with_untracked(|q| !q.is_empty());
    let playing = state.playing.get_untracked();
    let mode = state.play_mode.get_untracked();
    let np_open = state.now_playing_open.get_untracked();
    let queue_open = state.queue_open.get_untracked();
    let nav_hidden = state.nav_hidden.get_untracked();
    let theme_mode = state.settings.get_untracked().theme_mode;

    let mut items = Vec::new();

    if !selected_text.is_empty() {
        items.push(
            MenuItem::new("gen:copy_sel", "复制选中文本")
                .icon(IconName::COPY)
                .shortcut("Ctrl+C"),
        );
        items.push(
            MenuItem::new(
                "gen:search_sel",
                format!("搜索「{}」", shorten(selected_text, 14)),
            )
            .icon(IconName::SEARCH),
        );
    }

    let mut play_item = MenuItem::new(
        "gen:toggle_play",
        if playing { "暂停播放" } else { "继续播放" },
    )
    .icon(if playing { IconName::PAUSE } else { IconName::PLAY })
    .shortcut("Space");
    if !selected_text.is_empty() {
        play_item = play_item.separator_before();
    }
    if !has_track && !playing {
        play_item = play_item.disabled();
    }
    items.push(play_item);

    let mut prev_item = MenuItem::new("gen:prev", "上一曲")
        .icon(media_icons::SKIP_BACK)
        .shortcut("Ctrl+←");
    if !has_queue {
        prev_item = prev_item.disabled();
    }
    items.push(prev_item);

    let mut next_item = MenuItem::new("gen:next", "下一曲")
        .icon(media_icons::SKIP_FORWARD)
        .shortcut("Ctrl+→");
    if !has_queue {
        next_item = next_item.disabled();
    }
    items.push(next_item);

    items.push(
        MenuItem::new("gen:mode", "播放模式")
            .icon(mode.icon())
            .children(vec![
                MenuItem::new("mode:sequential", "顺序播放")
                    .checked(mode == PlayMode::Sequential),
                MenuItem::new("mode:loop_list", "列表循环").checked(mode == PlayMode::LoopList),
                MenuItem::new("mode:loop_one", "单曲循环").checked(mode == PlayMode::LoopOne),
                MenuItem::new("mode:shuffle", "随机播放").checked(mode == PlayMode::Shuffle),
            ]),
    );

    let mut np_item = MenuItem::new(
        "gen:toggle_np",
        if np_open {
            "收起沉浸播放"
        } else {
            "展开沉浸播放"
        },
    )
    .icon(media_icons::LYRICS)
    .separator_before();
    if !has_track && !np_open {
        np_item = np_item.disabled();
    }
    items.push(np_item);

    items.push(
        MenuItem::new(
            "gen:toggle_queue",
            if queue_open {
                "关闭播放队列"
            } else {
                "打开播放队列"
            },
        )
        .icon(media_icons::LIST_MUSIC),
    );
    items.push(MenuItem::new("gen:eq", "均衡器").icon(IconName::SLIDERS));

    if has_track {
        items.push(MenuItem::new("gen:copy_current", "复制当前歌曲信息").icon(IconName::COPY));
    }

    items.push(
        MenuItem::new("gen:theme", "外观主题")
            .icon(IconName::PALETTE)
            .separator_before()
            .children(vec![
                MenuItem::new("theme:light", "浅色模式").checked(theme_mode == "light"),
                MenuItem::new("theme:dark", "深色模式").checked(theme_mode == "dark"),
                MenuItem::new("theme:system", "跟随系统").checked(theme_mode == "system"),
            ]),
    );

    items.push(
        MenuItem::new(
            "gen:toggle_nav",
            if nav_hidden {
                "显示侧边栏"
            } else {
                "隐藏侧边栏"
            },
        )
        .icon(IconName::PANEL_LEFT),
    );
    items.push(MenuItem::new("gen:settings", "偏好设置").icon(IconName::SETTINGS));

    items
}

fn handle_select(state: PlayerState, kind: &ContextMenuKind, action: &str) {
    match kind {
        ContextMenuKind::Track {
            track,
            play_list,
            queue_index,
            playlist_id,
        } => match action {
            "track:play" => {
                if let Some(idx) = *queue_index {
                    state.play_at_index(idx);
                } else if let Some((list, idx)) = play_list {
                    state.play_tracks(list.clone(), *idx);
                } else {
                    state.play_single_track(track.clone());
                }
            }
            "track:add_queue" => state.add_to_queue(track.clone()),
            "track:remove_queue" => {
                if let Some(idx) = *queue_index {
                    state.remove_from_queue(idx);
                }
            }
            "track:like" => state.toggle_favorite(track.clone()),
            "track:add_playlist" => state.playlist_picker_track.set(Some(track.clone())),
            "track:download" => state.download_track(track.clone()),
            "track:remove_playlist" => {
                if let Some(pid) = playlist_id.clone() {
                    let t = track.clone();
                    spawn_local(async move {
                        if let Ok(updated) =
                            tauri_bridge::library_remove_from_playlist(&pid, &t.id, &t.source).await
                        {
                            state.playlists.update(|all| {
                                if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                    *slot = updated;
                                }
                            });
                            toast("已从歌单移除");
                        }
                    });
                }
            }
            "track:search_artist" => {
                let q = track.artist.trim().to_string();
                if !q.is_empty() {
                    state.now_playing_open.set(false);
                    state.search_query.set(q);
                    state.active_page.set(AppPage::Search);
                    state.search_trigger.update(|n| *n += 1);
                }
            }
            "track:copy_info" => {
                let info = if track.artist.trim().is_empty() {
                    track.name.clone()
                } else {
                    format!("{} - {}", track.name, track.artist)
                };
                copy_to_clipboard(info, "已复制歌曲信息");
            }
            _ => {}
        },
        ContextMenuKind::Editable {
            element,
            is_readonly,
            sel_start,
            sel_end,
            selected_text,
            ..
        } => match action {
            "edit:copy" => {
                copy_to_clipboard(selected_text.clone(), "已复制");
                let _ = element.focus();
            }
            "edit:cut" if !is_readonly => {
                if !selected_text.is_empty() {
                    copy_to_clipboard(selected_text.clone(), "已剪切");
                    let (val, _, _, _) = read_editable_state(element);
                    let (next, caret) = utf16_replace(&val, *sel_start, *sel_end, "");
                    write_editable_value(element, &next, caret);
                }
            }
            "edit:paste" if !is_readonly => {
                let el = element.clone();
                let s = *sel_start;
                let e = *sel_end;
                spawn_local(async move {
                    let Some(win) = web_sys::window() else { return };
                    let clipboard = win.navigator().clipboard();
                    if let Ok(text_val) = JsFuture::from(clipboard.read_text()).await {
                        if let Some(paste_text) = text_val.as_string() {
                            let (val, _, _, _) = read_editable_state(&el);
                            let (next, caret) = utf16_replace(&val, s, e, &paste_text);
                            write_editable_value(&el, &next, caret);
                        }
                    }
                });
            }
            "edit:select_all" => {
                select_all_editable(element);
            }
            "edit:clear" if !is_readonly => {
                write_editable_value(element, "", 0);
            }
            _ => {}
        },
        ContextMenuKind::General { selected_text } => match action {
            "gen:copy_sel" => copy_to_clipboard(selected_text.clone(), "已复制"),
            "gen:search_sel" => {
                if !selected_text.is_empty() {
                    state.now_playing_open.set(false);
                    state.search_query.set(selected_text.clone());
                    state.active_page.set(AppPage::Search);
                    state.search_trigger.update(|n| *n += 1);
                }
            }
            "gen:toggle_play" => state.toggle_play(),
            "gen:prev" => state.play_prev(),
            "gen:next" => state.play_next(),
            "mode:sequential" | "mode:loop_list" | "mode:loop_one" | "mode:shuffle" => {
                let next_mode = match action {
                    "mode:sequential" => PlayMode::Sequential,
                    "mode:loop_one" => PlayMode::LoopOne,
                    "mode:shuffle" => PlayMode::Shuffle,
                    _ => PlayMode::LoopList,
                };
                state.play_mode.set(next_mode);
                toast(format!("播放模式：{}", next_mode.label()));
                let mut settings = state.settings.get_untracked();
                settings.play_mode = play_mode_to_str(next_mode).to_string();
                state.apply_settings(settings);
            }
            "gen:toggle_np" => state.now_playing_open.update(|v| *v = !*v),
            "gen:toggle_queue" => state.queue_open.update(|v| *v = !*v),
            "gen:eq" => state.eq_open.set(true),
            "gen:copy_current" => {
                if let Some(t) = state.current_track.get_untracked() {
                    let info = if t.artist.trim().is_empty() {
                        t.name
                    } else {
                        format!("{} - {}", t.name, t.artist)
                    };
                    copy_to_clipboard(info, "已复制歌曲信息");
                }
            }
            "theme:light" | "theme:dark" | "theme:system" => {
                let mode = action.strip_prefix("theme:").unwrap_or("system");
                let mut next = state.settings.get_untracked();
                next.theme_mode = mode.to_string();
                state.apply_settings(next);
            }
            "gen:toggle_nav" => state.nav_hidden.update(|v| *v = !*v),
            "gen:settings" => {
                state.now_playing_open.set(false);
                state.active_page.set(AppPage::Settings);
            }
            _ => {}
        },
    }
}

#[component]
pub fn ContextMenuHost() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctrl = ContextMenuController::use_controller();

    // 全局接管右键菜单：彻底禁用浏览器/WebView2 默认右键菜单，全部替换为 GlassDesign 右键菜单。
    let listener = StoredValue::new_local(Option::<(
        web_sys::EventTarget,
        Closure<dyn FnMut(web_sys::MouseEvent)>,
    )>::None);

    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        let target: web_sys::EventTarget = doc.into();
        let cb = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |ev: web_sys::MouseEvent| {
            // 始终阻止浏览器默认右键菜单（无论命中页面空白区、文字、图片还是输入框）
            ev.prevent_default();

            let x = ev.client_x() as f64;
            let y = ev.client_y() as f64;

            if let Some(el) = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                // 在已打开的 GlassDesign 菜单上右键时不叠新菜单
                if el.closest(".c-menu").ok().flatten().is_some() {
                    return;
                }
                if let Some(editable) = is_text_input(&el) {
                    ctrl.open_editable(editable, x, y);
                    return;
                }
            }

            let selected_text = current_page_selection();
            ctrl.open_general(x, y, selected_text);
        });
        let _ = target.add_event_listener_with_callback("contextmenu", cb.as_ref().unchecked_ref());
        listener.set_value(Some((target, cb)));
    }

    on_cleanup(move || {
        listener.update_value(|slot| {
            if let Some((target, cb)) = slot.take() {
                let _ = target
                    .remove_event_listener_with_callback("contextmenu", cb.as_ref().unchecked_ref());
            }
        });
    });

    view! {
        {move || {
            let req = ctrl.request.get()?;
            let _seq = req.seq;
            let anchor = (req.x, req.y, 180.0);
            let items = match &req.kind {
                ContextMenuKind::Track {
                    track,
                    queue_index,
                    playlist_id,
                    ..
                } => build_track_items(state, track, *queue_index, playlist_id.as_deref()),
                ContextMenuKind::Editable {
                    is_readonly,
                    has_selection,
                    has_value,
                    ..
                } => build_editable_items(*is_readonly, *has_selection, *has_value),
                ContextMenuKind::General { selected_text } => {
                    build_general_items(state, selected_text)
                }
            };
            let kind_for_select = StoredValue::new_local(req.kind);
            Some(view! {
                <Menu
                    open=Signal::derive(move || ctrl.open.get())
                    anchor=anchor
                    items=items
                    label="上下文菜单"
                    focus_first=false
                    on_select=Callback::new(move |action: String| {
                        kind_for_select.with_value(|k| handle_select(state, k, &action));
                        ctrl.close();
                    })
                    on_close=Callback::new(move |_| ctrl.close())
                />
            })
        }}
    }
}
