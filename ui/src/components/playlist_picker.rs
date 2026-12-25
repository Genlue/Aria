use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::platform_icon::PlatformIcon;
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::source_label;

#[component]
pub fn PlaylistPickerDialog() -> impl IntoView {
    let state = PlayerState::use_state();
    let new_name = RwSignal::new(String::new());

    let close = move || state.playlist_picker_track.set(None);

    view! {
        <Dialog
            open=Signal::derive(move || state.playlist_picker_track.get().is_some())
            title="添加到歌单 / 曲目操作"
            description="将歌曲加入或移出自建歌单，或下载到本地音乐目录"
            width=420
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(track) = state.playlist_picker_track.get() else {
                    return view! { <div></div> }.into_any();
                };
                let track_dl = track.clone();
                let track_create = track.clone();
                let track_create_enter = track.clone();
                let track_store = StoredValue::new_local(track.clone());
                let cover = track.cover_url.clone().unwrap_or_default();

                let do_create_and_add = move |t: crate::types::Track| {
                    let name = new_name.get_untracked().trim().to_string();
                    if name.is_empty() {
                        toast_with("请输入新歌单名称", Tone::Warning, None);
                        return;
                    }
                    spawn_local(async move {
                        match tauri_bridge::library_create_playlist_with_meta(
                            &name,
                            None,
                            None,
                            false,
                            Some(&[t.clone()]),
                        )
                        .await
                        {
                            Ok(pl) => {
                                state.selected_playlist_id.set(Some(pl.id.clone()));
                                state.playlists.update(|all| all.push(pl));
                                state.cache_library_tracks_in_background(vec![t]);
                                new_name.set(String::new());
                                state.playlist_picker_track.set(None);
                                toast_with(
                                    format!("已创建歌单「{name}」并加入曲目"),
                                    Tone::Success,
                                    None,
                                );
                            }
                            Err(e) => {
                                toast_with(format!("创建失败：{e}"), Tone::Danger, None);
                            }
                        }
                    });
                };

                view! {
                    <Stack>
                        <div class="aria-queue-item" data-active="1">
                            <CoverArt src=cover size=CoverArtSize::Sm alt=track.name.clone() />
                            <div class="aria-queue-item__info">
                                <div class="aria-queue-item__name">{track.name.clone()}</div>
                                <div class="aria-queue-item__artist">
                                    {if track.album.trim().is_empty() {
                                        track.artist.clone()
                                    } else {
                                        format!("{} · {}", track.artist, track.album)
                                    }}
                                </div>
                            </div>
                            <span class="aria-platform-pill">
                                <PlatformIcon source=track.source.clone() size=12 branded=true />
                                <span>{source_label(&track.source)}</span>
                            </span>
                        </div>

                        <Row label="新建歌单" wide=true>
                            <Cluster>
                                <Fill>
                                    <Field
                                        value=new_name
                                        placeholder="输入新歌单名称（回车直接创建）"
                                        on_input=Callback::new(move |v| new_name.set(v))
                                        on_enter=Callback::new(move |_| {
                                            do_create_and_add(track_create_enter.clone());
                                        })
                                    />
                                </Fill>
                                <Button
                                    label="创建并添加"
                                    icon=IconName::PLUS
                                    variant=ButtonVariant::Tonal
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| {
                                        do_create_and_add(track_create.clone());
                                    })
                                />
                            </Cluster>
                        </Row>

                        {move || {
                            let pls = state.playlists.get();
                            if pls.is_empty() {
                                view! {
                                    <div class="aria-muted">"暂无自建歌单，可在上方直接新建"</div>
                                }.into_any()
                            } else {
                                view! {
                                    <div class="aria-cache-list">
                                        <Stack>
                                            {pls.into_iter().map(|pl| {
                                                let pid = pl.id.clone();
                                                let pid_jump = pl.id.clone();
                                                let pname = pl.name.clone();
                                                let t = track_store.get_value();
                                                let already_in = pl
                                                    .tracks
                                                    .iter()
                                                    .any(|x| x.id == t.id && x.source == t.source);
                                                let pl_cover = pl.effective_cover_url().unwrap_or_default();
                                                let track_len = pl.tracks.len();
                                                view! {
                                                    <div class="aria-pl-picker-row">
                                                        <CoverArt
                                                            src=pl_cover
                                                            size=CoverArtSize::Xs
                                                            alt=pl.name.clone()
                                                        />
                                                        <div class="aria-pl-picker-row__info">
                                                            <div class="aria-pl-picker-row__name">
                                                                {pl.name.clone()}
                                                                {pl.pinned.then(|| view! {
                                                                    <Badge label="置顶" variant=BadgeVariant::Accent />
                                                                })}
                                                            </div>
                                                            <div class="aria-pl-picker-row__meta">
                                                                {format!("{track_len} 首曲目")}
                                                            </div>
                                                        </div>
                                                        <Cluster>
                                                            <Button
                                                                label=if already_in { "已收录 · 移除" } else { "加入歌单" }
                                                                icon=if already_in { IconName::CHECK } else { IconName::PLUS_CIRCLE }
                                                                variant=if already_in { ButtonVariant::Tonal } else { ButtonVariant::Secondary }
                                                                size=Size::Sm
                                                                on_click=Callback::new(move |_| {
                                                                    let pid = pid.clone();
                                                                    let pname = pname.clone();
                                                                    let t = t.clone();
                                                                    if already_in {
                                                                        spawn_local(async move {
                                                                            match tauri_bridge::library_remove_from_playlist(&pid, &t.id, &t.source).await {
                                                                                Ok(updated) => {
                                                                                    state.playlists.update(|all| {
                                                                                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                                            *slot = updated;
                                                                                        }
                                                                                    });
                                                                                    state.refresh_cache_stats();
                                                                                    toast_with(format!("已从「{pname}」移除"), Tone::Success, None);
                                                                                }
                                                                                Err(e) => {
                                                                                    toast_with(format!("移除失败：{e}"), Tone::Danger, None);
                                                                                }
                                                                            }
                                                                        });
                                                                    } else {
                                                                        spawn_local(async move {
                                                                            match tauri_bridge::library_add_to_playlist(&pid, &t).await {
                                                                                Ok(updated) => {
                                                                                    state.playlists.update(|all| {
                                                                                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                                            *slot = updated;
                                                                                        }
                                                                                    });
                                                                                    state.cache_library_tracks_in_background(vec![t]);
                                                                                    state.playlist_picker_track.set(None);
                                                                                    toast_with(format!("已加入歌单：{pname}"), Tone::Success, None);
                                                                                }
                                                                                Err(e) => {
                                                                                    toast_with(format!("添加失败：{e}"), Tone::Danger, None);
                                                                                }
                                                                            }
                                                                        });
                                                                    }
                                                                })
                                                            />
                                                            <IconButton
                                                                icon=IconName::ARROW_UP_RIGHT
                                                                label="前往此歌单"
                                                                size=Size::Sm
                                                                on_click=Callback::new(move |_| {
                                                                    state.playlist_picker_track.set(None);
                                                                    state.navigate_to_playlist(pid_jump.clone());
                                                                })
                                                            />
                                                        </Cluster>
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </Stack>
                                    </div>
                                }.into_any()
                            }
                        }}

                        <div class="c-dialog__actions">
                            {move || (track_dl.source != "local").then(|| {
                                let t_dl = track_dl.clone();
                                view! {
                                    <Button
                                        label="下载到本地"
                                        icon=IconName::DOWNLOAD
                                        variant=ButtonVariant::Tonal
                                        on_click=Callback::new(move |_| {
                                            state.download_track(t_dl.clone());
                                            close();
                                        })
                                    />
                                }
                            })}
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
