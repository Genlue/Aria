use glass_design::prelude::*;
use leptos::prelude::*;

use crate::components::context_menu::ContextMenuController;
use crate::state::PlayerState;
use crate::types::{format_duration, source_label};

#[component]
pub fn QueueDrawer() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();

    view! {
        <Drawer
            open=Signal::derive(move || state.queue_open.get())
            side=DrawerSide::Right
            width=360
            on_close=Callback::new(move |_| state.queue_open.set(false))
        >
            <Pad>
                <Stack>
                    <Cluster between=true>
                        <SectionTitle>
                            {move || format!("播放队列 ({})", state.queue.with(|q| q.len()))}
                        </SectionTitle>
                        <Cluster>
                            <Button
                                label="清空"
                                icon=IconName::TRASH
                                variant=ButtonVariant::Plain
                                size=Size::Sm
                                disabled=Signal::derive(move || state.queue.with(|q| q.is_empty()))
                                on_click=Callback::new(move |_| state.clear_queue())
                            />
                            <IconButton
                                icon=IconName::X
                                label="关闭队列"
                                size=Size::Sm
                                on_click=Callback::new(move |_| state.queue_open.set(false))
                            />
                        </Cluster>
                    </Cluster>

                    <Divider />

                    {move || {
                        let list = state.queue.get();
                        let active_idx = state.queue_index.get();
                        if list.is_empty() {
                            view! {
                                <Empty
                                    icon=media_icons::LIST_MUSIC
                                    title="队列为空"
                                    desc="点击曲目即可加入播放队列"
                                />
                            }.into_any()
                        } else {
                            view! {
                                <div class="l-stack l-stack--2">
                                    {list.into_iter().enumerate().map(|(i, t)| {
                                        let is_active = active_idx == Some(i);
                                        let dur = format_duration(t.duration_ms);
                                        let src = source_label(&t.source);
                                        let track_for_ctx = t.clone();
                                        view! {
                                            <div
                                                class="aria-queue-item"
                                                data-active=is_active.then_some("1")
                                                on:click=move |_| state.play_at_index(i)
                                                on:contextmenu=move |ev: web_sys::MouseEvent| {
                                                    ev.prevent_default();
                                                    ev.stop_propagation();
                                                    ctx_menu.open_track(
                                                        track_for_ctx.clone(),
                                                        ev.client_x() as f64,
                                                        ev.client_y() as f64,
                                                        None,
                                                        Some(i),
                                                        None,
                                                    );
                                                }
                                            >
                                                <CoverArt
                                                    src=t.cover_url.clone().unwrap_or_default()
                                                    size=CoverArtSize::Xs
                                                    alt=t.name.clone()
                                                    playing=Signal::derive(move || is_active && state.playing.get())
                                                />
                                                <div class="aria-queue-item__info">
                                                    <div class="aria-queue-item__name">{t.name.clone()}</div>
                                                    <div class="aria-queue-item__artist">
                                                        {format!("{} · {} · {}", t.artist, src, dur)}
                                                    </div>
                                                </div>
                                                <div on:click=move |ev| ev.stop_propagation()>
                                                    <IconButton
                                                        icon=IconName::X
                                                        label="移出队列"
                                                        size=Size::Sm
                                                        on_click=Callback::new(move |_| state.remove_from_queue(i))
                                                    />
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                    }}
                </Stack>
            </Pad>
        </Drawer>
    }
}
