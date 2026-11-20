use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::state::PlayerState;
use crate::tauri_bridge;

#[component]
pub fn PlaylistPickerDialog() -> impl IntoView {
    let state = PlayerState::use_state();
    let new_name = RwSignal::new(String::new());

    let close = move || state.playlist_picker_track.set(None);

    view! {
        <Dialog
            open=Signal::derive(move || state.playlist_picker_track.get().is_some())
            title="添加到歌单 / 操作"
            description="选择目标歌单，或下载到本地音乐目录"
            width=380
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(track) = state.playlist_picker_track.get() else {
                    return view! { <div></div> }.into_any();
                };
                let track_dl = track.clone();
                let track_create = track.clone();
                let track_store = StoredValue::new_local(track.clone());

                view! {
                    <Stack>
                        <div class="aira-muted">
                            {format!("{} — {}", track.name, track.artist)}
                        </div>

                        <Row label="新建歌单" wide=true>
                            <Cluster>
                                <Fill>
                                    <Field
                                        value=new_name
                                        placeholder="输入新歌单名称"
                                        on_input=Callback::new(move |v| new_name.set(v))
                                    />
                                </Fill>
                                <Button
                                    label="创建并添加"
                                    variant=ButtonVariant::Tonal
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| {
                                        let name = new_name.get_untracked().trim().to_string();
                                        if name.is_empty() {
                                            return;
                                        }
                                        let t = track_create.clone();
                                        spawn_local(async move {
                                            match tauri_bridge::library_create_playlist(&name).await {
                                                Ok(pl) => {
                                                    if let Ok(updated) = tauri_bridge::library_add_to_playlist(&pl.id, &t).await {
                                                        state.playlists.update(|all| all.push(updated));
                                                        new_name.set(String::new());
                                                        state.playlist_picker_track.set(None);
                                                        toast_with("已创建歌单并加入曲目", Tone::Success, None);
                                                    }
                                                }
                                                Err(e) => { toast_with(format!("创建失败：{e}"), Tone::Danger, None); }
                                            }
                                        });
                                    })
                                />
                            </Cluster>
                        </Row>

                        {move || {
                            let pls = state.playlists.get();
                            if pls.is_empty() {
                                view! {
                                    <div class="aira-muted">"暂无自建歌单，可在上方新建"</div>
                                }.into_any()
                            } else {
                                view! {
                                    <Stack>
                                        {pls.into_iter().map(|pl| {
                                            let pid = pl.id.clone();
                                            let pname = pl.name.clone();
                                            let t = track_store.get_value();
                                            view! {
                                                <Button
                                                    label=format!("{} ({}首)", pl.name, pl.tracks.len())
                                                    icon=IconName::PLUS_CIRCLE
                                                    variant=ButtonVariant::Secondary
                                                    on_click=Callback::new(move |_| {
                                                        let pid = pid.clone();
                                                        let pname = pname.clone();
                                                        let t = t.clone();
                                                        spawn_local(async move {
                                                            match tauri_bridge::library_add_to_playlist(&pid, &t).await {
                                                                Ok(updated) => {
                                                                    state.playlists.update(|all| {
                                                                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                            *slot = updated;
                                                                        }
                                                                    });
                                                                    state.playlist_picker_track.set(None);
                                                                    toast_with(format!("已加入歌单：{pname}"), Tone::Success, None);
                                                                }
                                                                Err(e) => { toast_with(format!("添加失败：{e}"), Tone::Danger, None); }
                                                            }
                                                        });
                                                    })
                                                />
                                            }
                                        }).collect_view()}
                                    </Stack>
                                }.into_any()
                            }
                        }}

                        <div class="c-dialog__actions">
                            <Button
                                label="下载歌曲"
                                icon=IconName::DOWNLOAD
                                variant=ButtonVariant::Tonal
                                on_click=Callback::new(move |_| {
                                    state.download_track(track_dl.clone());
                                    close();
                                })
                            />
                            <Button
                                label="关闭"
                                variant=ButtonVariant::Plain
                                on_click=Callback::new(move |_| close())
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>
    }
}
