use glass_design::prelude::*;
use leptos::prelude::*;

use crate::components::context_menu::ContextMenuController;
use crate::components::pagination_bar::{page_bounds, ListPaginationBar};
use crate::components::platform_icon::PlatformIcon;
use crate::state::PlayerState;
use crate::types::{format_duration, source_label};

#[component]
pub fn QueueDrawer() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());
    let total_items = Signal::derive(move || state.queue.with(|q| q.len()));

    // 打开队列抽屉时自动跳转到正在播放曲目所在页
    Effect::new(move |_| {
        if state.queue_open.get() {
            let ps = page_size.get_untracked().max(1);
            if let Some(idx) = state.queue_index.get_untracked() {
                page.set((idx / ps + 1) as u32);
            } else {
                page.set(1);
            }
        }
    });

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
                            let ps = page_size.get();
                            let (start, end, _, _) = page_bounds(list.len(), page.get(), ps);
                            let slice: Vec<_> = list[start..end].to_vec();
                            view! {
                                <div class="l-stack l-stack--2">
                                    {slice.into_iter().enumerate().map(|(offset, t)| {
                                        let i = start + offset;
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
                                                    <div class="aria-queue-item__artist aria-platform-inline">
                                                        <span>{format!("{} · ", t.artist)}</span>
                                                        <PlatformIcon source=t.source.clone() size=12 branded=true />
                                                        <span>{format!("{} · {}", src, dur)}</span>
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

                    <ListPaginationBar
                        page=page
                        total_items=total_items
                        page_size=page_size
                    />
                </Stack>
            </Pad>
        </Drawer>
    }
}
