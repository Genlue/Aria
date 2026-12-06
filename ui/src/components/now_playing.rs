use glass_design::prelude::*;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::state::PlayerState;
use crate::types::{
    default_lyric_active_scale, default_lyric_align, default_lyric_blur_strength,
    default_lyric_dim_strength, default_lyric_font_size, default_lyric_line_gap,
    default_np_bg_effect, default_np_bg_intensity, default_np_bg_speed, format_duration,
};

const BG_EFFECT_OPTIONS: &[(&str, &str, &str)] = &[
    ("fluid", "流体弥散", "多层色彩游走融合"),
    ("aurora", "极光潮汐", "光幕流转与呼吸"),
    ("vortex", "星云旋涡", "封面星云双轨盘旋"),
    ("pulse", "声波律动", "随音频低频脉冲扩散"),
    ("prism", "棱镜折光", "对角光影色散漂移"),
];

const FLUID_BG_ICON: IconName = IconName::custom(
    r#"<path d="M2 8c2.2-2 4.4-2 6.6 0s4.4 2 6.6 0 4.4-2 6.8 0"/><path d="M2 13.5c2.2-2 4.4-2 6.6 0s4.4 2 6.6 0 4.4-2 6.8 0"/><path d="M2 19c2.2-2 4.4-2 6.6 0s4.4 2 6.6 0 4.4-2 6.8 0"/>"#,
);

fn normalize_bg_effect(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "aurora" => "aurora",
        "vortex" => "vortex",
        "pulse" => "pulse",
        "prism" => "prism",
        _ => "fluid",
    }
}

/// 抽屉收起动画持续时长（ms），略大于 CSS 的 340ms 退场过渡，确保完全落定后再隐藏。
const DRAWER_EXIT_MS: i32 = 380;
/// 甩动收起速度阈值（px/ms）：快速下滑即使位移未达阈值也直接收起。
const DRAWER_FLICK_PX_MS: f64 = 0.45;

#[derive(Clone, Copy)]
struct DragTrack {
    pointer_id: i32,
    start_x: f64,
    start_y: f64,
    last_y: f64,
    last_t: f64,
    velocity_y: f64,
    engaged: bool,
    from_grabber: bool,
}

fn viewport_height() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_height().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0)
        .max(320.0)
}

fn is_interactive_target(ev: &web_sys::PointerEvent) -> bool {
    let Some(target) = ev.target() else {
        return false;
    };
    let Ok(el) = target.dyn_into::<web_sys::Element>() else {
        return false;
    };
    el.closest(
        "button, a, input, textarea, select, [role='slider'], .c-slider, .aria-np-lyrics, .aria-np-topbar",
    )
    .ok()
    .flatten()
    .is_some()
}

#[component]
pub fn NowPlayingView() -> impl IntoView {
    let state = PlayerState::use_state();

    let section_ref = NodeRef::<html::Section>::new();
    let grabber_ref = NodeRef::<html::Button>::new();
    let cover_wrap_ref = NodeRef::<html::Div>::new();
    let lyrics_stage_ref = NodeRef::<html::Div>::new();

    // 封面形态持久化在设置中：重启后保持上次选择（正方形封面 / 黑胶唱片）
    let vinyl_mode = Signal::derive(move || state.settings.get().np_cover_mode == "vinyl");
    let toggle_cover_mode = move || {
        let mut next = state.settings.get_untracked();
        next.np_cover_mode = if next.np_cover_mode == "vinyl" {
            "square".to_string()
        } else {
            "vinyl".to_string()
        };
        state.apply_settings(next);
    };
    // 支持「左右歌词分栏」与「纯粹居中封面」两种沉浸形态
    let show_lyrics = RwSignal::new(true);
    // 柔和频谱氛围条
    let show_spectrum = RwSignal::new(true);
    // 右侧时间戳默认展示 Apple Music 风格剩余时长（-mm:ss），点击可切换总时长
    let show_remaining = RwSignal::new(true);
    // 歌词样式调节气泡开关
    let lyric_style_open = RwSignal::new(false);
    // 流动背景动效调节气泡开关
    let bg_style_open = RwSignal::new(false);
    // 当前歌词相对歌词容器的垂直锚点比例与上下留白（实时对齐左侧专辑封面中心高度）
    let lyric_anchor_ratio = RwSignal::new(0.36f64);
    let lyric_pad_px = RwSignal::new((220.0f64, 380.0f64));
    let lyric_recenter = RwSignal::new(0u64);
    // 拖拽进度条时的本地预览时间，避免与播放时间回推打架
    let scrubbing_ms = RwSignal::new(Option::<u64>::None);

    // 切歌时立刻清除残留的拖拽预览，避免新歌初始进度条停留在旧歌位置
    let track_key = Memo::new(move |_| {
        state
            .current_track
            .with(|t| t.as_ref().map(|x| x.key()))
    });
    Effect::new(move |_| {
        let _ = track_key.get();
        scrubbing_ms.set(None);
    });

    // 抽屉双状态机（完全展开 / 完全收起 + 退场过渡期 + 跟手拖拽态）
    let closing = RwSignal::new(false);
    let close_seq = RwSignal::new(0u32);
    let prev_active = RwSignal::new(false);
    let drag_track = StoredValue::new_local(None::<DragTrack>);

    let is_open = Signal::derive(move || state.now_playing_open.get());
    let drag_p = Signal::derive(move || state.now_playing_drag_p.get());
    let is_dragging = Signal::derive(move || drag_p.get().is_some());
    let is_visible = Signal::derive(move || is_open.get() || is_dragging.get() || closing.get());
    let drawer_progress = Signal::derive(move || {
        drag_p
            .get()
            .unwrap_or_else(|| if is_open.get() { 1.0 } else { 0.0 })
            .clamp(0.0, 1.0)
    });
    let drawer_state = Signal::derive(move || {
        if is_dragging.get() {
            "dragging"
        } else if is_open.get() {
            "open"
        } else if closing.get() {
            "closing"
        } else {
            "closed"
        }
    });

    Effect::new(move |_| {
        let active = is_open.get() || is_dragging.get();
        let was_active = prev_active.get_untracked();
        prev_active.set(active);

        if active {
            close_seq.update(|n| *n = n.wrapping_add(1));
            closing.set(false);
        } else if was_active {
            drag_track.set_value(None);
            closing.set(true);
            let token = close_seq.get_untracked().wrapping_add(1);
            close_seq.set(token);
            if let Some(win) = web_sys::window() {
                let cb = Closure::once_into_js(move || {
                    if close_seq.try_get_untracked() == Some(token) {
                        let _ = closing.try_set(false);
                    }
                });
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    DRAWER_EXIT_MS,
                );
            }
        }
    });

    let active_idx_prop = MaybeProp::derive(move || state.active_lyric_idx.get());
    let show_trans = Signal::derive(move || state.settings.get().show_translation);
    let has_translation = Signal::derive(move || {
        state.lyrics.with(|lines| {
            lines
                .iter()
                .any(|l| l.translation.as_deref().is_some_and(|t| !t.trim().is_empty()))
        })
    });
    let has_lyrics = Signal::derive(move || state.lyrics.with(|lines| !lines.is_empty()));
    let is_playing = Signal::derive(move || state.playing.get());
    let is_loading = Signal::derive(move || state.loading.get());
    let has_track = Signal::derive(move || state.current_track.with(|t| t.is_some()));

    // 实时测量左侧封面中心与右侧歌词容器的相对高度，让当前歌词精准对齐封面中心线
    let measure_lyric_anchor = move || {
        let (Some(cover_el), Some(stage_el)) = (
            cover_wrap_ref.get_untracked(),
            lyrics_stage_ref.get_untracked(),
        ) else {
            return;
        };
        let c_rect = cover_el.get_bounding_client_rect();
        let s_rect = stage_el.get_bounding_client_rect();
        if c_rect.height() <= 0.0 || s_rect.height() <= 0.0 {
            return;
        }
        // 窄屏上下堆叠布局时（歌词在封面下方），回落居中对齐（0.45）
        let stacked = (s_rect.top() - c_rect.bottom()) > -20.0 && c_rect.left() < s_rect.left() + 40.0 && (c_rect.left() - s_rect.left()).abs() < 120.0;
        let base_ratio = if stacked {
            0.45
        } else {
            let cover_center_y = c_rect.top() + c_rect.height() * 0.5;
            ((cover_center_y - s_rect.top()) / s_rect.height()).clamp(0.22, 0.56)
        };
        let offset = state
            .settings
            .get_untracked()
            .lyric_anchor_offset
            .clamp(-0.20, 0.30);
        let next = (base_ratio + offset).clamp(0.16, 0.72);
        if (lyric_anchor_ratio.get_untracked() - next).abs() > 0.004 {
            lyric_anchor_ratio.set(next);
        }
        let pad_top = (s_rect.height() * next - 28.0).max(56.0);
        let pad_bottom = (s_rect.height() * (1.0 - next)).max(180.0);
        let (prev_top, prev_bot) = lyric_pad_px.get_untracked();
        if (prev_top - pad_top).abs() > 1.0 || (prev_bot - pad_bottom).abs() > 1.0 {
            lyric_pad_px.set((pad_top, pad_bottom));
        }
    };

    // 抽屉打开、歌词参数变化或布局变化时重测封面中心高度并平滑重新居中
    Effect::new(move |_| {
        let open_now = is_open.get();
        let lyrics_on = show_lyrics.get();
        let _spec = show_spectrum.get();
        let _vinyl = vinyl_mode.get();
        let s = state.settings.get();
        let _ = (
            s.lyric_font_size,
            s.lyric_line_gap,
            s.lyric_align.len(),
            s.lyric_anchor_offset.to_bits(),
            s.lyric_active_scale.to_bits(),
            s.show_translation,
        );
        if !open_now {
            lyric_style_open.set(false);
            bg_style_open.set(false);
            return;
        }
        if !lyrics_on {
            return;
        }
        if let Some(win) = web_sys::window() {
            let cb = Closure::once_into_js(move || {
                measure_lyric_anchor();
                lyric_recenter.update(|n| *n = n.wrapping_add(1));
            });
            let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
        } else {
            measure_lyric_anchor();
            lyric_recenter.update(|n| *n = n.wrapping_add(1));
        }
    });

    // 窗口缩放时重新测量封面中心高度
    let resize_listener = window_event_listener(leptos::ev::resize, move |_| {
        if is_open.get_untracked() && show_lyrics.get_untracked() {
            measure_lyric_anchor();
            lyric_recenter.update(|n| *n = n.wrapping_add(1));
        }
    });
    on_cleanup(move || resize_listener.remove());

    let cover_src = Signal::derive(move || {
        state
            .current_track
            .get()
            .and_then(|t| t.cover_url)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    });

    let safe_duration = Signal::derive(move || state.duration_ms.get().max(1));
    let seek_max_ms = Signal::derive(move || safe_duration.get() as f64);
    let seek_disabled = Signal::derive(move || !has_track.get() || state.duration_ms.get() == 0);
    let shown_ms = Signal::derive(move || {
        let dur = state.duration_ms.get();
        match scrubbing_ms.get() {
            Some(ms) => {
                if dur > 0 {
                    ms.min(dur)
                } else {
                    ms
                }
            }
            None => {
                if dur > 0 {
                    state.current_ms.get().min(dur)
                } else {
                    0
                }
            }
        }
    });
    let seek_slider_val = Signal::derive(move || shown_ms.get() as f64);

    let effective_volume = Signal::derive(move || {
        if state.muted.get() {
            0.0
        } else {
            state.volume.get().clamp(0.0, 1.0)
        }
    });

    // 从频谱低频段提取柔和的氛围律动能量（0.0 ~ 1.0），仅抽屉可见且播放时采样
    let ambient_energy = Signal::derive(move || {
        if !is_visible.get() || !state.playing.get() {
            return 0.0f32;
        }
        state.spectrum.with(|bars| {
            if bars.is_empty() {
                return 0.0;
            }
            let n = bars.len().min(6);
            let sum: f32 = bars[..n].iter().copied().sum();
            (sum / n as f32).clamp(0.0, 1.0)
        })
    });

    // 结束拖拽后严格吸附到「完全展开」或「完全收起」双状态，不保留半开停靠态
    let finish_drag = move |cancelled: bool, pointer_id: i32| {
        let Some(tr) = drag_track.get_value() else {
            return;
        };
        if tr.pointer_id != pointer_id {
            return;
        }
        drag_track.set_value(None);
        state.now_playing_drag_p.set(None);

        if cancelled {
            return;
        }
        if !tr.engaged {
            // 轻点顶部抓握条直接收起
            if tr.from_grabber {
                state.now_playing_open.set(false);
            }
            return;
        }

        let vh = viewport_height();
        let dy = (tr.last_y - tr.start_y).max(0.0);
        let threshold = (vh * 0.18).min(120.0);
        let recent = (js_sys::Date::now() - tr.last_t) < 110.0;
        let flick = recent && tr.velocity_y > DRAWER_FLICK_PX_MS && dy > 16.0;

        if dy >= threshold || flick {
            state.now_playing_open.set(false);
        } else {
            state.now_playing_open.set(true);
        }
    };

    let update_drag = move |ev: &web_sys::PointerEvent, capture_section: bool| {
        let Some(mut tr) = drag_track.get_value() else {
            return;
        };
        if ev.pointer_id() != tr.pointer_id {
            return;
        }
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        let now = js_sys::Date::now();
        let dx = x - tr.start_x;
        let dy = y - tr.start_y;

        if !tr.engaged {
            if tr.from_grabber {
                if dy.abs() < 4.0 {
                    return;
                }
                tr.engaged = true;
            } else if dy > 10.0 && dy > dx.abs() * 1.35 {
                tr.engaged = true;
                if capture_section {
                    if let Some(sec) = section_ref.get() {
                        let _ = sec.set_pointer_capture(tr.pointer_id);
                    }
                }
            } else if dx.abs() > 10.0 || dy < -10.0 {
                drag_track.set_value(None);
                return;
            } else {
                return;
            }
        }

        let dt = now - tr.last_t;
        if dt >= 4.0 {
            let inst_v = (y - tr.last_y) / dt;
            tr.velocity_y = tr.velocity_y * 0.4 + inst_v * 0.6;
            tr.last_t = now;
        }
        tr.last_y = y;
        drag_track.set_value(Some(tr));

        let vh = viewport_height();
        let next_p = (1.0 - dy.max(0.0) / vh).clamp(0.0, 1.0);
        state.now_playing_drag_p.set(Some(next_p));
    };

    let on_grabber_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 || !state.now_playing_open.get_untracked() {
            return;
        }
        ev.stop_propagation();
        ev.prevent_default();
        if let Some(el) = grabber_ref.get() {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        drag_track.set_value(Some(DragTrack {
            pointer_id: ev.pointer_id(),
            start_x: x,
            start_y: y,
            last_y: y,
            last_t: js_sys::Date::now(),
            velocity_y: 0.0,
            engaged: false,
            from_grabber: true,
        }));
    };

    let on_grabber_move = move |ev: web_sys::PointerEvent| {
        update_drag(&ev, false);
    };

    let on_grabber_up = move |ev: web_sys::PointerEvent| {
        if let Some(el) = grabber_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_drag(false, ev.pointer_id());
    };

    let on_grabber_cancel = move |ev: web_sys::PointerEvent| {
        if let Some(el) = grabber_ref.get() {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        finish_drag(true, ev.pointer_id());
    };

    let on_section_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0
            || !state.now_playing_open.get_untracked()
            || drag_track.get_value().is_some()
            || is_interactive_target(&ev)
        {
            return;
        }
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        drag_track.set_value(Some(DragTrack {
            pointer_id: ev.pointer_id(),
            start_x: x,
            start_y: y,
            last_y: y,
            last_t: js_sys::Date::now(),
            velocity_y: 0.0,
            engaged: false,
            from_grabber: false,
        }));
    };

    let on_section_move = move |ev: web_sys::PointerEvent| {
        update_drag(&ev, true);
    };

    let on_section_up = move |ev: web_sys::PointerEvent| {
        if let Some(sec) = section_ref.get() {
            let _ = sec.release_pointer_capture(ev.pointer_id());
        }
        finish_drag(false, ev.pointer_id());
    };

    let on_section_cancel = move |ev: web_sys::PointerEvent| {
        if let Some(sec) = section_ref.get() {
            let _ = sec.release_pointer_capture(ev.pointer_id());
        }
        finish_drag(true, ev.pointer_id());
    };

    view! {
        <div
            class="aria-np-drawer"
            data-open=move || if is_open.get() { "1" } else { "0" }
            data-dragging=move || is_dragging.get().then_some("1")
            data-state=move || drawer_state.get()
            aria-hidden=move || (!is_open.get() && !is_dragging.get()).then_some("true")
            inert=move || !is_open.get() && !is_dragging.get()
            style=move || format!("--np-p:{:.4}", drawer_progress.get())
        >
            <div
                class="aria-np-scrim"
                aria-hidden="true"
                on:pointerdown=move |_| {
                    if is_open.get_untracked() {
                        state.now_playing_open.set(false);
                    }
                }
            ></div>
            <section
                class="aria-now-playing"
                node_ref=section_ref
                role="region"
                aria-label="沉浸播放"
                data-playing=move || if is_visible.get() && is_playing.get() { "true" } else { "false" }
                data-lyrics=move || if show_lyrics.get() { "true" } else { "false" }
                data-bg-flow=move || if state.settings.get().np_bg_flow { "true" } else { "false" }
                data-bg-effect=move || normalize_bg_effect(&state.settings.get().np_bg_effect)
                style=move || {
                    let s = state.settings.get();
                    let intensity = s.np_bg_intensity.clamp(0.2, 1.8);
                    let speed = s.np_bg_speed.clamp(0.4, 2.5);
                    let energy = (ambient_energy.get() as f64 * intensity).clamp(0.0, 1.6);
                    format!(
                        "--np-energy:{energy:.3};--np-bg-intensity:{intensity:.2};--np-bg-speed:{speed:.2};"
                    )
                }
                on:pointerdown=on_section_down
                on:pointermove=on_section_move
                on:pointerup=on_section_up
                on:pointercancel=on_section_cancel
            >
                // 多层动态封面流体弥散背景（Apple Music Animated Mesh + 多动效流动模式）
                <div class="aria-np-bg" aria-hidden="true">
                    <div class="aria-np-bg__aurora aria-np-bg__aurora--1"></div>
                    <div class="aria-np-bg__aurora aria-np-bg__aurora--2"></div>
                    <div class="aria-np-bg__aurora aria-np-bg__aurora--3"></div>
                    <div class="aria-np-bg__ribbon"></div>
                    {move || {
                        let url = cover_src.get();
                        (!url.is_empty()).then(|| {
                            let url_b = url.clone();
                            let url_c = url.clone();
                            view! {
                                <img
                                    class="aria-np-bg__art aria-np-bg__art--a"
                                    src=url
                                    alt=""
                                    draggable="false"
                                />
                                <img
                                    class="aria-np-bg__art aria-np-bg__art--b"
                                    src=url_b
                                    alt=""
                                    draggable="false"
                                />
                                <img
                                    class="aria-np-bg__art aria-np-bg__art--c"
                                    src=url_c
                                    alt=""
                                    draggable="false"
                                />
                            }
                        })
                    }}
                    <div class="aria-np-bg__pulse"></div>
                    <div class="aria-np-bg__scrim"></div>
                </div>

                // 悬浮顶栏：左侧留出全局顶层红绿灯占位与收起胶囊，中央抓握条支持下拉拖拽收起，右侧收拢为一枚液态玻璃胶囊
                <header
                    class="aria-np-topbar"
                    data-tauri-drag-region=move || is_open.get().then_some("deep")
                >
                    <div class="aria-np-topbar__left" data-no-drag="true">
                        {move || {
                            (state.settings.get().window_controls_style != "windows").then(|| {
                                view! { <div class="aria-lights-spacer" aria-hidden="true"></div> }
                            })
                        }}
                        <Capsule size=CapsuleSize::Round class="aria-np-capsule">
                            <IconButton
                                icon=IconName::CHEVRON_DOWN
                                label="收起沉浸播放 (Esc)"
                                on_click=Callback::new(move |_| state.now_playing_open.set(false))
                            />
                        </Capsule>
                    </div>

                    <button
                        type="button"
                        class="aria-np-grabber"
                        node_ref=grabber_ref
                        data-no-drag="true"
                        data-tauri-drag-region="false"
                        aria-label="下拉或点击收起沉浸播放"
                        title="下拉或点击收起沉浸播放 (Esc)"
                        on:pointerdown=on_grabber_down
                        on:pointermove=on_grabber_move
                        on:pointerup=on_grabber_up
                        on:pointercancel=on_grabber_cancel
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ev.key() == "Enter" || ev.key() == " " {
                                ev.prevent_default();
                                state.now_playing_open.set(false);
                            }
                        }
                    >
                        <span></span>
                    </button>

                    <div class="aria-np-topbar__right" data-no-drag="true">
                        <Capsule size=CapsuleSize::Auto class="aria-np-capsule aria-np-pill">
                            {move || {
                                let is_vinyl = vinyl_mode.get();
                                view! {
                                    <IconButton
                                        icon=media_icons::DISC
                                        label=if is_vinyl { "切换为封面模式" } else { "切换为唱片模式" }
                                        variant=if is_vinyl { IconButtonVariant::Tonal } else { IconButtonVariant::Plain }
                                        toggle=true
                                        active=is_vinyl
                                        on_click=Callback::new(move |_| toggle_cover_mode())
                                    />
                                }
                            }}
                            {move || {
                                let lyrics_on = show_lyrics.get();
                                view! {
                                    <IconButton
                                        icon=media_icons::LYRICS
                                        label=if lyrics_on { "隐藏歌词（纯享封面）" } else { "显示逐行歌词" }
                                        variant=if lyrics_on { IconButtonVariant::Tonal } else { IconButtonVariant::Plain }
                                        toggle=true
                                        active=lyrics_on
                                        on_click=Callback::new(move |_| show_lyrics.update(|v| *v = !*v))
                                    />
                                }
                            }}
                            <Show when=move || show_lyrics.get()>
                                {move || {
                                    let show_tr = state.settings.get().show_translation;
                                    let has_tr = has_translation.get();
                                    let has_lrc = has_lyrics.get();
                                    let cls = if show_tr {
                                        "c-iconbtn c-iconbtn--tonal aria-np-pill-text"
                                    } else {
                                        "c-iconbtn aria-np-pill-text"
                                    };
                                    let tip = if has_lrc && !has_tr {
                                        if show_tr {
                                            "双语翻译已开启（当前曲目暂无译文）"
                                        } else {
                                            "开启双语翻译（当前曲目暂无译文）"
                                        }
                                    } else if show_tr {
                                        "隐藏双语歌词翻译"
                                    } else {
                                        "显示双语歌词翻译"
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            class=cls
                                            aria-label=tip
                                            title=tip
                                            aria-pressed=show_tr.to_string()
                                            data-has-trans=if has_tr { "1" } else { "0" }
                                            on:click=move |_| {
                                                let mut next = state.settings.get_untracked();
                                                next.show_translation = !next.show_translation;
                                                state.apply_settings(next);
                                            }
                                        >
                                            <span class="aria-np-pill-text__label">"译"</span>
                                        </button>
                                    }
                                }}
                                <Popover
                                    open=Signal::derive(move || lyric_style_open.get())
                                    placement=PopoverPlacement::BottomEnd
                                    width=292
                                    label="歌词显示设置"
                                    on_close=Callback::new(move |_| lyric_style_open.set(false))
                                    trigger=Box::new(move || {
                                        view! {
                                            {move || {
                                                let active = lyric_style_open.get();
                                                let cls = if active {
                                                    "c-iconbtn c-iconbtn--tonal aria-np-pill-text"
                                                } else {
                                                    "c-iconbtn aria-np-pill-text"
                                                };
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=cls
                                                        aria-label="歌词排版与景深"
                                                        title="歌词排版与景深"
                                                        aria-pressed=active.to_string()
                                                        on:click=move |_| {
                                                            bg_style_open.set(false);
                                                            lyric_style_open.update(|v| *v = !*v);
                                                        }
                                                    >
                                                        <span class="aria-np-pill-text__label">"Aa"</span>
                                                    </button>
                                                }
                                            }}
                                        }.into_any()
                                    })
                                >
                                    <div class="aria-np-lyric-popover">
                                        <div class="aria-np-lyric-popover__head">
                                            <span class="aria-np-lyric-popover__title">"歌词排版与景深"</span>
                                            <Button
                                                label="恢复默认"
                                                variant=ButtonVariant::Plain
                                                size=Size::Sm
                                                on_click=Callback::new(move |_| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_font_size = default_lyric_font_size();
                                                    next.lyric_line_gap = default_lyric_line_gap();
                                                    next.lyric_blur_strength = default_lyric_blur_strength();
                                                    next.lyric_align = default_lyric_align();
                                                    next.lyric_anchor_offset = 0.0;
                                                    next.lyric_active_scale = default_lyric_active_scale();
                                                    next.lyric_dim_strength = default_lyric_dim_strength();
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"歌词字号"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || format!("{:.0} px", state.settings.get().lyric_font_size)}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_font_size)
                                                min=16.0
                                                max=40.0
                                                step=1.0
                                                label="歌词字号"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = v.clamp(16.0, 40.0).round();
                                                    state.settings.update(|s| s.lyric_font_size = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_font_size = v.clamp(16.0, 40.0).round();
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"行间距"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || format!("{:.0} px", state.settings.get().lyric_line_gap)}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_line_gap)
                                                min=8.0
                                                max=44.0
                                                step=2.0
                                                label="歌词行间距"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = v.clamp(8.0, 44.0).round();
                                                    state.settings.update(|s| s.lyric_line_gap = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_line_gap = v.clamp(8.0, 44.0).round();
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"当前行放大"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || {
                                                        let sc = state.settings.get().lyric_active_scale.clamp(1.0, 1.36);
                                                        if sc <= 1.005 {
                                                            "关闭 (1.00×)".to_string()
                                                        } else {
                                                            format!("{:.2}×", sc)
                                                        }
                                                    }}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_active_scale)
                                                min=1.0
                                                max=1.36
                                                step=0.02
                                                label="当前歌词放大程度"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = (v.clamp(1.0, 1.36) * 50.0).round() / 50.0;
                                                    state.settings.update(|s| s.lyric_active_scale = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_active_scale = (v.clamp(1.0, 1.36) * 50.0).round() / 50.0;
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"非当前行压暗"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || {
                                                        let d = state.settings.get().lyric_dim_strength.clamp(0.0, 1.5);
                                                        if d <= 0.01 {
                                                            "关闭".to_string()
                                                        } else {
                                                            format!("{:.0}%", d * 100.0)
                                                        }
                                                    }}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_dim_strength)
                                                min=0.0
                                                max=1.5
                                                step=0.05
                                                label="非当前歌词压暗程度"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                                    state.settings.update(|s| s.lyric_dim_strength = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_dim_strength = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"远景柔焦"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || {
                                                        let b = state.settings.get().lyric_blur_strength;
                                                        if b <= 0.01 {
                                                            "关闭".to_string()
                                                        } else {
                                                            format!("{:.0}%", b * 100.0)
                                                        }
                                                    }}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_blur_strength)
                                                min=0.0
                                                max=1.5
                                                step=0.05
                                                label="远景柔焦强度"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                                    state.settings.update(|s| s.lyric_blur_strength = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_blur_strength = (v.clamp(0.0, 1.5) * 20.0).round() / 20.0;
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__row">
                                            <div class="aria-np-lyric-popover__meta">
                                                <span class="aria-np-lyric-popover__label">"当前行高度"</span>
                                                <span class="aria-np-lyric-popover__val">
                                                    {move || {
                                                        let off = state.settings.get().lyric_anchor_offset;
                                                        if off.abs() < 0.005 {
                                                            "封面中心".to_string()
                                                        } else if off < 0.0 {
                                                            format!("偏高 -{:.0}%", off.abs() * 100.0)
                                                        } else {
                                                            format!("偏低 +{:.0}%", off * 100.0)
                                                        }
                                                    }}
                                                </span>
                                            </div>
                                            <Slider
                                                value=Signal::derive(move || state.settings.get().lyric_anchor_offset)
                                                min=-0.20
                                                max=0.30
                                                step=0.02
                                                label="当前歌词行高度"
                                                on_input=Callback::new(move |v: f64| {
                                                    let clamped = (v.clamp(-0.20, 0.30) * 50.0).round() / 50.0;
                                                    state.settings.update(|s| s.lyric_anchor_offset = clamped);
                                                })
                                                on_change=Callback::new(move |v: f64| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_anchor_offset = (v.clamp(-0.20, 0.30) * 50.0).round() / 50.0;
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__inline">
                                            <span class="aria-np-lyric-popover__label">"对齐方式"</span>
                                            <Segmented
                                                options=vec![
                                                    SegmentedOption::new("left", "左对齐"),
                                                    SegmentedOption::new("center", "居中"),
                                                ]
                                                value=Signal::derive(move || {
                                                    let a = state.settings.get().lyric_align;
                                                    if a == "center" { "center".to_string() } else { "left".to_string() }
                                                })
                                                label="歌词对齐方式"
                                                on_change=Callback::new(move |align: String| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.lyric_align = if align == "center" {
                                                        "center".to_string()
                                                    } else {
                                                        "left".to_string()
                                                    };
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>

                                        <div class="aria-np-lyric-popover__inline">
                                            <span class="aria-np-lyric-popover__label">"显示双语翻译"</span>
                                            <Switch
                                                checked=Signal::derive(move || state.settings.get().show_translation)
                                                label="显示双语翻译"
                                                on_change=Callback::new(move |v: bool| {
                                                    let mut next = state.settings.get_untracked();
                                                    next.show_translation = v;
                                                    state.apply_settings(next);
                                                })
                                            />
                                        </div>
                                    </div>
                                </Popover>
                            </Show>
                            <Popover
                                open=Signal::derive(move || bg_style_open.get())
                                placement=PopoverPlacement::BottomEnd
                                width=304
                                label="背景流动动效"
                                on_close=Callback::new(move |_| bg_style_open.set(false))
                                trigger=Box::new(move || {
                                    view! {
                                        {move || {
                                            let flow_on = state.settings.get().np_bg_flow;
                                            let pop_open = bg_style_open.get();
                                            let active = flow_on || pop_open;
                                            view! {
                                                <IconButton
                                                    icon=FLUID_BG_ICON
                                                    label=if flow_on { "背景流动模式与动效（已开启）" } else { "背景流动模式与动效（已关闭）" }
                                                    variant=if active { IconButtonVariant::Tonal } else { IconButtonVariant::Plain }
                                                    toggle=true
                                                    active=flow_on
                                                    on_click=Callback::new(move |_| {
                                                        lyric_style_open.set(false);
                                                        bg_style_open.update(|v| *v = !*v);
                                                    })
                                                />
                                            }
                                        }}
                                    }.into_any()
                                })
                            >
                                <div class="aria-np-lyric-popover">
                                    <div class="aria-np-lyric-popover__head">
                                        <span class="aria-np-lyric-popover__title">"流动背景动效"</span>
                                        <Button
                                            label="默认流光"
                                            variant=ButtonVariant::Plain
                                            size=Size::Sm
                                            on_click=Callback::new(move |_| {
                                                let mut next = state.settings.get_untracked();
                                                next.np_bg_flow = true;
                                                next.np_bg_effect = default_np_bg_effect();
                                                next.np_bg_intensity = default_np_bg_intensity();
                                                next.np_bg_speed = default_np_bg_speed();
                                                state.apply_settings(next);
                                            })
                                        />
                                    </div>

                                    <div class="aria-np-lyric-popover__inline">
                                        <span class="aria-np-lyric-popover__label">"流动模式（随播放持续流动）"</span>
                                        <Switch
                                            checked=Signal::derive(move || state.settings.get().np_bg_flow)
                                            label="流动模式"
                                            on_change=Callback::new(move |v: bool| {
                                                let mut next = state.settings.get_untracked();
                                                next.np_bg_flow = v;
                                                state.apply_settings(next);
                                            })
                                        />
                                    </div>

                                    <div class="aria-np-bg-effects">
                                        {BG_EFFECT_OPTIONS
                                            .iter()
                                            .map(|&(id, name, desc)| {
                                                let is_selected = move || {
                                                    let s = state.settings.get();
                                                    s.np_bg_flow && normalize_bg_effect(&s.np_bg_effect) == id
                                                };
                                                view! {
                                                    <button
                                                        type="button"
                                                        class="aria-np-bg-effect-btn"
                                                        data-active=move || if is_selected() { "1" } else { "0" }
                                                        on:click=move |_| {
                                                            let mut next = state.settings.get_untracked();
                                                            next.np_bg_flow = true;
                                                            next.np_bg_effect = id.to_string();
                                                            state.apply_settings(next);
                                                        }
                                                    >
                                                        <span class="aria-np-bg-effect-btn__name">{name}</span>
                                                        <span class="aria-np-bg-effect-btn__desc">{desc}</span>
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>

                                    <div class="aria-np-lyric-popover__row">
                                        <div class="aria-np-lyric-popover__meta">
                                            <span class="aria-np-lyric-popover__label">"动效强度"</span>
                                            <span class="aria-np-lyric-popover__val">
                                                {move || format!("{:.0}%", state.settings.get().np_bg_intensity.clamp(0.2, 1.8) * 100.0)}
                                            </span>
                                        </div>
                                        <Slider
                                            value=Signal::derive(move || state.settings.get().np_bg_intensity)
                                            min=0.2
                                            max=1.8
                                            step=0.05
                                            label="背景动效强度"
                                            on_input=Callback::new(move |v: f64| {
                                                let clamped = (v.clamp(0.2, 1.8) * 20.0).round() / 20.0;
                                                state.settings.update(|s| s.np_bg_intensity = clamped);
                                            })
                                            on_change=Callback::new(move |v: f64| {
                                                let mut next = state.settings.get_untracked();
                                                next.np_bg_intensity = (v.clamp(0.2, 1.8) * 20.0).round() / 20.0;
                                                state.apply_settings(next);
                                            })
                                        />
                                    </div>

                                    <div class="aria-np-lyric-popover__row">
                                        <div class="aria-np-lyric-popover__meta">
                                            <span class="aria-np-lyric-popover__label">"流动速度"</span>
                                            <span class="aria-np-lyric-popover__val">
                                                {move || format!("{:.1}×", state.settings.get().np_bg_speed.clamp(0.4, 2.5))}
                                            </span>
                                        </div>
                                        <Slider
                                            value=Signal::derive(move || state.settings.get().np_bg_speed)
                                            min=0.4
                                            max=2.5
                                            step=0.1
                                            label="背景流动速度"
                                            on_input=Callback::new(move |v: f64| {
                                                let clamped = (v.clamp(0.4, 2.5) * 10.0).round() / 10.0;
                                                state.settings.update(|s| s.np_bg_speed = clamped);
                                            })
                                            on_change=Callback::new(move |v: f64| {
                                                let mut next = state.settings.get_untracked();
                                                next.np_bg_speed = (v.clamp(0.4, 2.5) * 10.0).round() / 10.0;
                                                state.apply_settings(next);
                                            })
                                        />
                                    </div>
                                </div>
                            </Popover>
                            {move || {
                                let spec_on = show_spectrum.get();
                                view! {
                                    <IconButton
                                        icon=IconName::SPARKLES
                                        label=if spec_on { "隐藏频谱氛围" } else { "显示频谱氛围" }
                                        variant=if spec_on { IconButtonVariant::Tonal } else { IconButtonVariant::Plain }
                                        toggle=true
                                        active=spec_on
                                        on_click=Callback::new(move |_| show_spectrum.update(|v| *v = !*v))
                                    />
                                }
                            }}
                            <span class="aria-np-pill__sep" aria-hidden="true"></span>
                            <IconButton
                                icon=IconName::SLIDERS
                                label="均衡器"
                                on_click=Callback::new(move |_| state.eq_open.set(true))
                            />
                            {move || {
                                let q_open = state.queue_open.get();
                                view! {
                                    <IconButton
                                        icon=media_icons::LIST_MUSIC
                                        label="播放队列"
                                        variant=if q_open { IconButtonVariant::Tonal } else { IconButtonVariant::Plain }
                                        toggle=true
                                        active=q_open
                                        on_click=Callback::new(move |_| state.queue_open.update(|v| *v = !*v))
                                    />
                                }
                            }}
                        </Capsule>
                        {move || {
                            (state.settings.get().window_controls_style == "windows").then(|| {
                                view! { <div class="aria-wincontrols-spacer" aria-hidden="true"></div> }
                            })
                        }}
                    </div>
                </header>

                // 沉浸主舞台：左侧 Apple Music 封面与液态玻璃播控台 + 右侧景深大字歌词
                <div class="aria-np-stage">
                    <div class="aria-np-deck">
                        // 1. 英雄级封面舞台（播放微弹放大 / 暂停收敛微缩 + 环境光晕）
                        <div
                            class="aria-np-art-wrap"
                            node_ref=cover_wrap_ref
                            data-playing=move || if is_playing.get() { "true" } else { "false" }
                            data-vinyl=move || if vinyl_mode.get() { "true" } else { "false" }
                        >
                            {move || {
                                let url = cover_src.get();
                                if !url.is_empty() {
                                    view! {
                                        <img
                                            class="aria-np-art-glow"
                                            src=url
                                            alt=""
                                            aria-hidden="true"
                                            draggable="false"
                                        />
                                    }.into_any()
                                } else {
                                    view! {
                                        <div class="aria-np-art-glow aria-np-art-glow--fallback" aria-hidden="true"></div>
                                    }.into_any()
                                }
                            }}
                            <CoverArt
                                src=cover_src
                                size=CoverArtSize::Hero
                                alt="专辑封面"
                                spinning=Signal::derive(move || vinyl_mode.get())
                                playing=is_playing
                                on_play=Callback::new(move |_| state.toggle_play())
                                class="aria-np-cover"
                            />
                        </div>

                        // 2. 曲目元信息 + 快捷收藏/歌单操作
                        <div class="aria-np-meta-row">
                            <div class="aria-np-meta-text">
                                {move || match state.current_track.get() {
                                    Some(t) => {
                                        let sub = if t.album.is_empty() {
                                            t.artist.clone()
                                        } else {
                                            format!("{} — {}", t.artist, t.album)
                                        };
                                        let quality = state
                                            .active_quality_label
                                            .get()
                                            .or_else(|| Some(state.settings.get().quality));
                                        let title_attr = t.name.clone();
                                        let sub_attr = sub.clone();
                                        let track_detail = t.clone();
                                        let quality_detail = quality.clone();
                                        let source_detail = state.active_source_badge(&t.source);
                                        view! {
                                            <h1 class="aria-np-title" title=title_attr>{t.name}</h1>
                                            <p class="aria-np-sub" title=sub_attr>{sub}</p>
                                            <div class="aria-np-badges">
                                                <Badge label=source_detail variant=BadgeVariant::Neutral />
                                                {quality.filter(|q| !q.is_empty()).map(|q| {
                                                    let label = format_quality_badge(&q);
                                                    view! {
                                                        <span class="aria-np-lossless" title="当前播放音质">
                                                            {label}
                                                        </span>
                                                    }
                                                })}
                                                <ExpandCard
                                                    trigger_mode=ExpandTrigger::Both
                                                    origin=ExpandOrigin::BottomStart
                                                    surface=ExpandSurface::Sheet
                                                    width=310
                                                    max_height=320
                                                    closable=true
                                                    label="曲目音频与缓存详情"
                                                    trigger=Box::new(move || {
                                                        let count = state.current_track.with(|cur| {
                                                            cur.as_ref()
                                                                .map(|x| state.play_count_of(&x.key()))
                                                                .unwrap_or(0)
                                                        });
                                                        view! {
                                                            <span
                                                                class="aria-np-lossless aria-np-detail-trigger"
                                                                title="悬停预览 / 点击锁定音频与缓存详情"
                                                            >
                                                                {format!("播放 {count} 次 · 详情")}
                                                            </span>
                                                        }
                                                        .into_any()
                                                    })
                                                    header=Box::new(move || view! {
                                                        <Cluster>
                                                            <Icon name=IconName::INFO size=15 />
                                                            <strong>"音频与缓存详情"</strong>
                                                        </Cluster>
                                                    }.into_any())
                                                >
                                                    {move || {
                                                        let src_text = state.active_source_badge(&track_detail.source);
                                                        let count_text = format!("{} 次", state.play_count_of(&track_detail.key()));
                                                        let cache_text = if state.current_is_cached.get() {
                                                            if state.current_cache_kind.get().as_deref() == Some("library") {
                                                                "收藏/歌单独立下载缓存（免解析）"
                                                            } else {
                                                                "普通本地音频缓存（免解析）"
                                                            }
                                                        } else {
                                                            "在线流媒体直连"
                                                        };
                                                        let q_text = quality_detail
                                                            .as_deref()
                                                            .filter(|q| !q.is_empty())
                                                            .map(format_quality_badge)
                                                            .unwrap_or_else(|| "默认音质".to_string());
                                                        let alb_text = if track_detail.album.trim().is_empty() {
                                                            "—".to_string()
                                                        } else {
                                                            track_detail.album.clone()
                                                        };
                                                        let dur_text = format_duration(track_detail.duration_ms);
                                                        view! {
                                                            <PropList title="曲目参数">
                                                                <PropRow label="当前音源"><span>{src_text}</span></PropRow>
                                                                <PropRow label="播放音质"><span>{q_text}</span></PropRow>
                                                                <PropRow label="缓存来源"><span>{cache_text}</span></PropRow>
                                                                <PropRow label="累计播放"><span>{count_text}</span></PropRow>
                                                                <PropRow label="所属专辑"><span>{alb_text}</span></PropRow>
                                                                <PropRow label="时长"><span>{dur_text}</span></PropRow>
                                                            </PropList>
                                                        }
                                                    }}
                                                </ExpandCard>
                                                {move || state.current_is_cached.get().then(|| {
                                                    let is_lib = state
                                                        .current_cache_kind
                                                        .get()
                                                        .as_deref()
                                                        == Some("library");
                                                    let title = if is_lib {
                                                        "来自收藏/歌单下载缓存 · 直接调用歌曲文件免解析"
                                                    } else {
                                                        "来自本地缓存 · 免解析瞬时播放"
                                                    };
                                                    let label = if is_lib { "下载缓存" } else { "已缓存" };
                                                    view! {
                                                        <span class="aria-np-cached" title=title>
                                                            {label}
                                                        </span>
                                                    }
                                                })}
                                            </div>
                                        }.into_any()
                                    }
                                    None => view! {
                                        <h1 class="aria-np-title aria-np-title--idle">"未在播放"</h1>
                                        <p class="aria-np-sub">"从曲库或搜索中选择一首歌曲开始聆听"</p>
                                    }.into_any(),
                                }}
                            </div>

                            <div class="aria-np-meta-actions">
                                {move || {
                                    let track = state.current_track.get();
                                    let liked = track
                                        .as_ref()
                                        .is_some_and(|t| state.is_favorite(&t.key()));
                                    let disabled = track.is_none();
                                    let icon = if liked {
                                        media_icons::HEART_FILLED
                                    } else {
                                        IconName::HEART
                                    };
                                    let cls = if liked {
                                        "aria-np-iconbtn aria-np-like aria-np-like--on"
                                    } else {
                                        "aria-np-iconbtn aria-np-like"
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            class=cls
                                            disabled=disabled
                                            aria-label=if liked { "取消喜欢" } else { "喜欢" }
                                            aria-pressed=liked.to_string()
                                            title=if liked { "取消喜欢" } else { "喜欢" }
                                            on:click=move |_| {
                                                if let Some(t) = state.current_track.get_untracked() {
                                                    state.toggle_favorite(t);
                                                }
                                            }
                                        >
                                            <Icon name=icon size=18 />
                                        </button>
                                    }
                                }}
                                <button
                                    type="button"
                                    class="aria-np-iconbtn"
                                    disabled=move || !has_track.get()
                                    aria-label="添加到歌单"
                                    title="添加到歌单"
                                    on:click=move |_| {
                                        if let Some(t) = state.current_track.get_untracked() {
                                            state.playlist_picker_track.set(Some(t));
                                        }
                                    }
                                >
                                    <Icon name=IconName::PLUS size=18 />
                                </button>
                            </div>
                        </div>

                        // 3. Apple Music 风格进度条（调用 GlassDesign Liquid Glass Slider）
                        <div class="aria-np-progress">
                            <div class="aria-np-progress__slider">
                                <Slider
                                    value=seek_slider_val
                                    min=0.0
                                    max=seek_max_ms
                                    step=100.0
                                    label="播放进度"
                                    disabled=seek_disabled
                                    on_input=Callback::new(move |val: f64| {
                                        scrubbing_ms.set(Some(val.max(0.0).round() as u64));
                                    })
                                    on_change=Callback::new(move |val: f64| {
                                        let target = val.max(0.0).round() as u64;
                                        scrubbing_ms.set(None);
                                        state.seek_ms(target);
                                    })
                                    on_cancel=Callback::new(move |_| {
                                        scrubbing_ms.set(None);
                                    })
                                />
                            </div>
                            <div class="aria-np-times">
                                <span class="aria-np-time">{move || format_duration(shown_ms.get())}</span>
                                <button
                                    type="button"
                                    class="aria-np-time aria-np-time--toggle"
                                    title="点击切换剩余时长 / 总时长"
                                    on:click=move |_| show_remaining.update(|v| *v = !*v)
                                >
                                    {move || {
                                        let dur = state.duration_ms.get();
                                        let cur = shown_ms.get();
                                        if show_remaining.get() && dur > 0 {
                                            format!("-{}", format_duration(dur.saturating_sub(cur)))
                                        } else {
                                            format_duration(dur)
                                        }
                                    }}
                                </button>
                            </div>
                        </div>

                        // 4. 播控中心（模式 / 上一曲 / 液态玻璃播放大钮 / 下一曲 / 队列）
                        <div class="aria-np-controls">
                            <button
                                type="button"
                                class="aria-np-ctrl aria-np-ctrl--subtle"
                                aria-label=move || state.play_mode.get().label()
                                title=move || state.play_mode.get().label()
                                on:click=move |_| state.cycle_play_mode()
                            >
                                {move || view! { <Icon name=state.play_mode.get().icon() size=17 /> }}
                            </button>

                            <button
                                type="button"
                                class="aria-np-ctrl aria-np-ctrl--skip"
                                aria-label="上一曲"
                                title="上一曲"
                                on:click=move |_| state.play_prev()
                            >
                                <Icon name=media_icons::SKIP_BACK size=23 />
                            </button>

                            <button
                                type="button"
                                class="aria-np-playbtn"
                                aria-label=move || if is_playing.get() { "暂停" } else { "播放" }
                                title=move || if is_playing.get() { "暂停 (Space)" } else { "播放 (Space)" }
                                disabled=move || !has_track.get() && !is_playing.get()
                                on:click=move |_| state.toggle_play()
                            >
                                {move || {
                                    if is_loading.get() {
                                        view! { <Spinner label="缓冲中" /> }.into_any()
                                    } else {
                                        let icon = if is_playing.get() {
                                            IconName::PAUSE
                                        } else {
                                            IconName::PLAY
                                        };
                                        view! { <Icon name=icon size=24 /> }.into_any()
                                    }
                                }}
                            </button>

                            <button
                                type="button"
                                class="aria-np-ctrl aria-np-ctrl--skip"
                                aria-label="下一曲"
                                title="下一曲"
                                on:click=move |_| state.play_next()
                            >
                                <Icon name=media_icons::SKIP_FORWARD size=23 />
                            </button>

                            <button
                                type="button"
                                class="aria-np-ctrl aria-np-ctrl--subtle"
                                aria-label="播放队列"
                                aria-pressed=move || state.queue_open.get().to_string()
                                title="播放队列"
                                on:click=move |_| state.queue_open.update(|v| *v = !*v)
                            >
                                <Icon name=media_icons::LIST_MUSIC size=17 />
                            </button>
                        </div>

                        // 5. 静音与音量滑块（调用 GlassDesign Slider）
                        <div class="aria-np-volume">
                            <button
                                type="button"
                                class="aria-np-volbtn"
                                aria-label=move || if state.muted.get() { "取消静音" } else { "静音" }
                                title=move || if state.muted.get() { "取消静音" } else { "静音" }
                                on:click=move |_| state.toggle_mute()
                            >
                                {move || {
                                    let icon = if state.muted.get() || state.volume.get() <= 0.001 {
                                        IconName::VOLUME_X
                                    } else {
                                        media_icons::VOLUME_1
                                    };
                                    view! { <Icon name=icon size=15 /> }
                                }}
                            </button>
                            <div class="aria-np-volume__slider">
                                <Slider
                                    value=effective_volume
                                    min=0.0
                                    max=1.0
                                    step=0.01
                                    label="音量"
                                    on_input=Callback::new(move |v: f64| state.set_volume(v))
                                    on_change=Callback::new(move |v: f64| state.set_volume(v))
                                />
                            </div>
                            <button
                                type="button"
                                class="aria-np-volbtn"
                                aria-label="提高音量"
                                title="提高音量"
                                on:click=move |_| {
                                    let next = (state.volume.get_untracked() + 0.1).min(1.0);
                                    state.set_volume(next);
                                }
                            >
                                <Icon name=IconName::VOLUME_2 size=15 />
                            </button>
                        </div>

                        // 6. 柔和频谱氛围（调用 GlassDesign AudioSpectrum）
                        <Show when=move || show_spectrum.get()>
                            <div class="aria-np-spectrum-wrap">
                                <AudioSpectrum
                                    bars=Signal::derive(move || {
                                        if is_visible.get() {
                                            state.spectrum.get()
                                        } else {
                                            Vec::new()
                                        }
                                    })
                                    active=Signal::derive(move || is_visible.get() && is_playing.get())
                                    size=SpectrumSize::Normal
                                    class="aria-np-spectrum"
                                />
                            </div>
                        </Show>
                    </div>

                    // 右侧：与封面中心齐平的渐进景深非线性滚动歌词（调用 GlassDesign LyricView）
                    <Show when=move || show_lyrics.get()>
                        <div
                            class="aria-np-lyrics-stage"
                            node_ref=lyrics_stage_ref
                            data-lyric-align=move || {
                                if state.settings.get().lyric_align == "center" {
                                    "center"
                                } else {
                                    "left"
                                }
                            }
                            style=move || {
                                let s = state.settings.get();
                                let fs = s.lyric_font_size.clamp(16.0, 40.0);
                                let gap = s.lyric_line_gap.clamp(8.0, 44.0);
                                let blur = s.lyric_blur_strength.clamp(0.0, 1.5);
                                let active_scale = s.lyric_active_scale.clamp(1.0, 1.36);
                                let dim = s.lyric_dim_strength.clamp(0.0, 1.5);
                                let (pad_top, pad_bot) = lyric_pad_px.get();
                                format!(
                                    "--lyric-fs:{fs:.1}px;--lyric-gap:{gap:.1}px;--lyric-blur-scale:{blur:.2};--lyric-active-scale:{active_scale:.2};--lyric-dim:{dim:.2};--lyric-pad-top:{pad_top:.1}px;--lyric-pad-bottom:{pad_bot:.1}px;"
                                )
                            }
                        >
                            <LyricView
                                lines=Signal::derive(move || state.lyrics.get())
                                active_index=active_idx_prop
                                show_translation=show_trans
                                anchor_ratio=Signal::derive(move || lyric_anchor_ratio.get())
                                recenter_trigger=Signal::derive(move || lyric_recenter.get())
                                on_seek=Callback::new(move |ms| state.seek_ms(ms))
                                empty_text="暂无歌词 · 纯享音乐时光"
                                class="aria-np-lyrics"
                            />
                        </div>
                    </Show>
                </div>
            </section>
        </div>
    }
}

fn format_quality_badge(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "flac24bit" | "hires" | "hi-res" => "Hi-Res Lossless".to_string(),
        "flac" | "ape" | "wav" | "sq" => "Lossless".to_string(),
        "320k" | "hq" => "HQ 320k".to_string(),
        "128k" => "128k".to_string(),
        other => other.to_ascii_uppercase(),
    }
}
