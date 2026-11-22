use std::collections::HashSet;

use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::components::context_menu::{
    build_playlist_items, run_playlist_menu_action, ContextMenuController,
};
use crate::components::pagination_bar::{page_bounds, ListPaginationBar};
use crate::state::PlayerState;
use crate::tauri_bridge;
use crate::types::{
    format_duration, format_epoch_date, format_total_duration_cn, source_label, AppPage,
    PlaylistModalRequest, Track, TrackPlayStat, UserPlaylist,
};

#[derive(Clone, Copy)]
struct BatchSelection {
    active: RwSignal<bool>,
    selected: RwSignal<HashSet<String>>,
    anchor: RwSignal<Option<String>>,
}

impl BatchSelection {
    fn new() -> Self {
        Self {
            active: RwSignal::new(false),
            selected: RwSignal::new(HashSet::new()),
            anchor: RwSignal::new(None),
        }
    }

    fn clear(self) {
        self.selected.set(HashSet::new());
        self.anchor.set(None);
    }

    fn exit(self) {
        self.active.set(false);
        self.clear();
    }

    fn toggle_mode(self) {
        if self.active.get_untracked() {
            self.exit();
        } else {
            self.active.set(true);
        }
    }

    fn toggle_key(self, key: &str, shift: bool, ordered_keys: &[String]) {
        if shift {
            if let Some(anchor_key) = self.anchor.get_untracked() {
                if let (Some(a), Some(b)) = (
                    ordered_keys.iter().position(|k| k == &anchor_key),
                    ordered_keys.iter().position(|k| k == key),
                ) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    let target_state = self.selected.with_untracked(|s| s.contains(&anchor_key));
                    self.selected.update(|s| {
                        for k in &ordered_keys[lo..=hi] {
                            if target_state {
                                s.insert(k.clone());
                            } else {
                                s.remove(k);
                            }
                        }
                    });
                    return;
                }
            }
        }

        self.selected.update(|s| {
            if !s.remove(key) {
                s.insert(key.to_string());
            }
        });
        self.anchor.set(Some(key.to_string()));
    }

    fn select_all(self, ordered_keys: &[String]) {
        self.selected.set(ordered_keys.iter().cloned().collect());
        self.anchor.set(ordered_keys.last().cloned());
    }

    fn invert(self, ordered_keys: &[String]) {
        self.selected.update(|s| {
            for k in ordered_keys {
                if !s.remove(k) {
                    s.insert(k.clone());
                }
            }
        });
        self.anchor.set(None);
    }

    fn remove_keys(self, keys: &HashSet<String>) {
        self.selected.update(|s| {
            s.retain(|k| !keys.contains(k));
        });
        if let Some(a) = self.anchor.get_untracked() {
            if keys.contains(&a) {
                self.anchor.set(None);
            }
        }
    }

    fn prune(self, valid_keys: &HashSet<String>) {
        let needs_prune = self
            .selected
            .with_untracked(|s| s.iter().any(|k| !valid_keys.contains(k)));
        if needs_prune {
            self.selected.update(|s| s.retain(|k| valid_keys.contains(k)));
        }
        if let Some(a) = self.anchor.get_untracked() {
            if !valid_keys.contains(&a) {
                self.anchor.set(None);
            }
        }
    }

    fn selected_tracks(self, tracks: &[Track]) -> Vec<Track> {
        self.selected.with_untracked(|set| {
            tracks
                .iter()
                .filter(|t| set.contains(&t.key()))
                .cloned()
                .collect()
        })
    }
}

fn batch_add_to_queue(state: PlayerState, tracks: Vec<Track>) {
    state.add_tracks_to_queue(tracks);
}

fn batch_like_tracks(state: PlayerState, tracks: Vec<Track>) {
    if tracks.is_empty() {
        return;
    }
    let existing: HashSet<String> = state
        .favorites
        .with_untracked(|favs| favs.iter().map(|t| t.key()).collect());
    let mut seen = existing;
    let mut to_like = Vec::new();
    for t in tracks {
        if seen.insert(t.key()) {
            to_like.push(t);
        }
    }

    if to_like.is_empty() {
        toast("所选曲目均已在「我喜欢的音乐」中");
        return;
    }

    state.favorites.update(|favs| {
        for t in to_like.iter().rev() {
            let k = t.key();
            if !favs.iter().any(|x| x.key() == k) {
                favs.insert(0, t.clone());
            }
        }
    });

    let total = to_like.len();
    spawn_local(async move {
        let mut ok = 0usize;
        let mut liked_ok = Vec::new();
        let mut last_err = None;
        for t in to_like {
            match tauri_bridge::library_toggle_favorite(&t).await {
                Ok(_) => {
                    ok += 1;
                    liked_ok.push(t);
                }
                Err(e) => last_err = Some(e),
            }
        }
        if !liked_ok.is_empty() {
            state.cache_library_tracks_in_background(liked_ok);
        }
        if let Some(err) = last_err {
            toast_with(
                format!("部分曲目喜欢失败（成功 {ok}/{total} 首）：{err}"),
                Tone::Warning,
                None,
            );
        } else {
            toast_with(format!("已添加 {ok} 首曲目到「我喜欢的音乐」"), Tone::Success, None);
        }
    });
}

fn batch_unfavorite_tracks(state: PlayerState, selection: BatchSelection, tracks: Vec<Track>) {
    if tracks.is_empty() {
        return;
    }
    let existing: HashSet<String> = state
        .favorites
        .with_untracked(|favs| favs.iter().map(|t| t.key()).collect());
    let to_remove: Vec<Track> = tracks
        .into_iter()
        .filter(|t| existing.contains(&t.key()))
        .collect();
    if to_remove.is_empty() {
        return;
    }

    let remove_keys: HashSet<String> = to_remove.iter().map(|t| t.key()).collect();
    state
        .favorites
        .update(|favs| favs.retain(|t| !remove_keys.contains(&t.key())));
    selection.remove_keys(&remove_keys);

    let total = to_remove.len();
    spawn_local(async move {
        let mut ok = 0usize;
        let mut last_err = None;
        for t in to_remove {
            match tauri_bridge::library_toggle_favorite(&t).await {
                Ok(_) => ok += 1,
                Err(e) => last_err = Some(e),
            }
        }
        state.refresh_cache_stats();
        if let Some(err) = last_err {
            toast_with(
                format!("部分曲目取消喜欢失败（成功 {ok}/{total} 首）：{err}"),
                Tone::Warning,
                None,
            );
        } else {
            toast_with(format!("已取消喜欢 {ok} 首曲目"), Tone::Success, None);
        }
    });
}

fn batch_download_tracks(state: PlayerState, tracks: Vec<Track>) {
    if tracks.is_empty() {
        return;
    }
    let total_selected = tracks.len();
    let downloadable: Vec<Track> = tracks
        .into_iter()
        .filter(|t| t.source != "local")
        .collect();
    if downloadable.is_empty() {
        toast("所选曲目均为本地文件，无需下载");
        return;
    }

    let skipped_local = total_selected - downloadable.len();
    let count = downloadable.len();
    if skipped_local > 0 {
        toast(format!(
            "开始批量下载 {count} 首曲目（已跳过 {skipped_local} 首本地曲目）…"
        ));
    } else {
        toast(format!("开始批量下载 {count} 首曲目…"));
    }

    let quality = state.settings.get_untracked().quality;
    let ordered_lx = state.ordered_ok_lx_ids();

    spawn_local(async move {
        let mut ok = 0usize;
        let mut failed = 0usize;
        let mut last_err = None;

        for track in downloadable {
            let mut lx_stream_url: Option<String> = None;
            let mut download_quality = quality.clone();
            if !ordered_lx.is_empty() {
                if let Some((u, res_q, _, _)) = state
                    .try_lx_resolve_with_list(&ordered_lx, &track.source, &track, &quality)
                    .await
                {
                    lx_stream_url = Some(u);
                    download_quality = res_q;
                }
                if lx_stream_url.is_none() {
                    if let Ok(candidates) =
                        tauri_bridge::music_find_fallback_candidates(&track).await
                    {
                        for cand in candidates {
                            if let Some((u, res_q, _, _)) = state
                                .try_lx_resolve_with_list(&ordered_lx, &cand.source, &cand, &quality)
                                .await
                            {
                                lx_stream_url = Some(u);
                                download_quality = res_q;
                                break;
                            }
                        }
                    }
                }
            }

            match tauri_bridge::track_download(
                &track,
                Some(&download_quality),
                lx_stream_url.as_deref(),
            )
            .await
            {
                Ok(_) => ok += 1,
                Err(err) => {
                    failed += 1;
                    last_err = Some(err);
                }
            }
        }

        if failed == 0 {
            toast_with(format!("批量下载完成：成功 {ok} 首"), Tone::Success, None);
        } else if ok == 0 {
            toast_with(
                format!(
                    "批量下载失败（{failed} 首）：{}",
                    last_err.unwrap_or_default()
                ),
                Tone::Danger,
                None,
            );
        } else {
            toast_with(
                format!("批量下载完成：成功 {ok} 首，失败 {failed} 首"),
                Tone::Warning,
                None,
            );
        }
    });
}

fn batch_remove_from_playlist(
    state: PlayerState,
    selection: BatchSelection,
    playlist_id: String,
    tracks: Vec<Track>,
) {
    if tracks.is_empty() {
        return;
    }
    let keys: Vec<String> = tracks.iter().map(|t| t.key()).collect();
    let remove_keys: HashSet<String> = keys.iter().cloned().collect();
    let total = keys.len();
    spawn_local(async move {
        match tauri_bridge::library_remove_tracks_from_playlist(&playlist_id, &keys).await {
            Ok(updated) => {
                state.playlists.update(|all| {
                    if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                        *slot = updated;
                    }
                });
                selection.remove_keys(&remove_keys);
                state.refresh_cache_stats();
                toast_with(format!("已从歌单移除 {total} 首曲目"), Tone::Success, None);
            }
            Err(e) => {
                toast_with(format!("移除失败：{e}"), Tone::Danger, None);
            }
        }
    });
}

#[component]
fn BatchPlaylistPickerDialog(
    tracks: RwSignal<Option<Vec<Track>>>,
    #[prop(into, optional)] exclude_playlist_id: MaybeProp<String>,
) -> impl IntoView {
    let state = PlayerState::use_state();
    let new_name = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    let close = move || {
        if !busy.get_untracked() {
            new_name.set(String::new());
            tracks.set(None);
        }
    };

    view! {
        <Dialog
            open=Signal::derive(move || tracks.get().is_some())
            title="批量添加到歌单"
            description="选择目标自建歌单，或新建一个歌单"
            width=420
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(selected_list) = tracks.get() else {
                    return view! { <div></div> }.into_any();
                };
                let count = selected_list.len();
                let list_for_create = selected_list.clone();
                let list_store = StoredValue::new_local(selected_list);
                let excluded = exclude_playlist_id.get();

                view! {
                    <Stack>
                        <div class="aria-muted">
                            {format!("已选择 {count} 首曲目")}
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
                                    disabled=Signal::derive(move || busy.get())
                                    on_click=Callback::new(move |_| {
                                        let name = new_name.get_untracked().trim().to_string();
                                        if name.is_empty() || busy.get_untracked() {
                                            return;
                                        }
                                        let list = list_for_create.clone();
                                        busy.set(true);
                                        spawn_local(async move {
                                            match tauri_bridge::library_create_playlist_with_meta(
                                                &name,
                                                None,
                                                None,
                                                false,
                                                Some(&list),
                                            )
                                            .await
                                            {
                                                Ok(pl) => {
                                                    let added_len = pl.tracks.len();
                                                    let added_tracks = pl.tracks.clone();
                                                    state.selected_playlist_id.set(Some(pl.id.clone()));
                                                    state.playlists.update(|all| all.push(pl));
                                                    state.cache_library_tracks_in_background(added_tracks);
                                                    new_name.set(String::new());
                                                    busy.set(false);
                                                    tracks.set(None);
                                                    toast_with(
                                                        format!(
                                                            "已创建歌单「{name}」并加入 {added_len} 首曲目"
                                                        ),
                                                        Tone::Success,
                                                        None,
                                                    );
                                                }
                                                Err(e) => {
                                                    busy.set(false);
                                                    toast_with(
                                                        format!("创建失败：{e}"),
                                                        Tone::Danger,
                                                        None,
                                                    );
                                                }
                                            }
                                        });
                                    })
                                />
                            </Cluster>
                        </Row>

                        {move || {
                            let pls: Vec<_> = state
                                .playlists
                                .get()
                                .into_iter()
                                .filter(|p| excluded.as_deref() != Some(p.id.as_str()))
                                .collect();
                            if pls.is_empty() {
                                let hint = if excluded.is_some() {
                                    "暂无其他自建歌单，可在上方新建"
                                } else {
                                    "暂无自建歌单，可在上方新建"
                                };
                                view! { <div class="aria-muted">{hint}</div> }.into_any()
                            } else {
                                view! {
                                    <div class="aria-cache-list">
                                        <Stack>
                                            {pls.into_iter().map(|pl| {
                                                let pid = pl.id.clone();
                                                let pname = pl.name.clone();
                                                let list = list_store.get_value();
                                                let cover = pl.effective_cover_url().unwrap_or_default();
                                                view! {
                                                    <div class="aria-pl-picker-row">
                                                        <CoverArt src=cover size=CoverArtSize::Xs alt=pl.name.clone() />
                                                        <div class="aria-pl-picker-row__info">
                                                            <div class="aria-pl-picker-row__name">{pl.name.clone()}</div>
                                                            <div class="aria-pl-picker-row__meta">{format!("{} 首曲目", pl.tracks.len())}</div>
                                                        </div>
                                                        <Button
                                                            label="加入此歌单"
                                                            icon=IconName::PLUS_CIRCLE
                                                            variant=ButtonVariant::Secondary
                                                            size=Size::Sm
                                                            disabled=Signal::derive(move || busy.get())
                                                            on_click=Callback::new(move |_| {
                                                                if busy.get_untracked() {
                                                                    return;
                                                                }
                                                                let pid = pid.clone();
                                                                let pname = pname.clone();
                                                                let list = list.clone();
                                                                let count = list.len();
                                                                busy.set(true);
                                                                spawn_local(async move {
                                                                    match tauri_bridge::library_add_tracks_to_playlist(&pid, &list).await {
                                                                        Ok(updated) => {
                                                                            state.playlists.update(|all| {
                                                                                if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                                    *slot = updated;
                                                                                }
                                                                            });
                                                                            state.cache_library_tracks_in_background(list);
                                                                            busy.set(false);
                                                                            tracks.set(None);
                                                                            toast_with(
                                                                                format!("已将 {count} 首曲目加入歌单：{pname}"),
                                                                                Tone::Success,
                                                                                None,
                                                                            );
                                                                        }
                                                                        Err(e) => {
                                                                            busy.set(false);
                                                                            toast_with(
                                                                                format!("添加失败：{e}"),
                                                                                Tone::Danger,
                                                                                None,
                                                                            );
                                                                        }
                                                                    }
                                                                });
                                                            })
                                                        />
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </Stack>
                                    </div>
                                }.into_any()
                            }
                        }}

                        <div class="c-dialog__actions">
                            <Button
                                label="取消"
                                variant=ButtonVariant::Plain
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| close())
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>
    }
}

#[component]
fn BatchToolbar(
    selection: BatchSelection,
    tracks: Signal<Vec<Track>>,
    picker_tracks: RwSignal<Option<Vec<Track>>>,
    #[prop(into, optional)] show_like: MaybeProp<bool>,
    #[prop(into, optional)] show_unlike: MaybeProp<bool>,
    #[prop(into, optional)] remove_playlist_id: MaybeProp<String>,
) -> impl IntoView {
    let state = PlayerState::use_state();

    let total_count = move || tracks.with(|l| l.len());
    let selected_count = move || selection.selected.with(|s| s.len());
    let none_selected = Signal::derive(move || selected_count() == 0);
    let all_selected = Signal::derive(move || {
        let total = total_count();
        total == 0 || selected_count() >= total
    });
    let list_empty = Signal::derive(move || total_count() == 0);

    let take_selected = move || -> Vec<Track> {
        tracks.with_untracked(|list| selection.selected_tracks(list))
    };

    view! {
        <Card>
            <Pad>
                <Stack>
                    <Cluster between=true>
                        <div class="aria-chips">
                            {move || view! {
                                <Badge
                                    label=format!("已选 {} 首", selected_count())
                                    variant=BadgeVariant::Accent
                                />
                            }}
                            <span class="aria-muted">
                                {move || format!("当前列表 {} 首 · 支持 Shift + 点击连选", total_count())}
                            </span>
                        </div>
                        <div class="aria-chips">
                            <Button
                                label="全选"
                                size=Size::Sm
                                variant=ButtonVariant::Secondary
                                disabled=all_selected
                                on_click=Callback::new(move |_| {
                                    let keys: Vec<String> = tracks.with_untracked(|l| {
                                        l.iter().map(|t| t.key()).collect()
                                    });
                                    selection.select_all(&keys);
                                })
                            />
                            <Button
                                label="取消全选"
                                size=Size::Sm
                                variant=ButtonVariant::Secondary
                                disabled=none_selected
                                on_click=Callback::new(move |_| selection.clear())
                            />
                            <Button
                                label="反选"
                                size=Size::Sm
                                variant=ButtonVariant::Secondary
                                disabled=list_empty
                                on_click=Callback::new(move |_| {
                                    let keys: Vec<String> = tracks.with_untracked(|l| {
                                        l.iter().map(|t| t.key()).collect()
                                    });
                                    selection.invert(&keys);
                                })
                            />
                            <Button
                                label="退出多选"
                                icon=IconName::X
                                size=Size::Sm
                                variant=ButtonVariant::Plain
                                on_click=Callback::new(move |_| selection.exit())
                            />
                        </div>
                    </Cluster>

                    <Divider />

                    <div class="aria-chips">
                        <Button
                            label="加入播放队列"
                            icon=media_icons::LIST_MUSIC
                            size=Size::Sm
                            variant=ButtonVariant::Tonal
                            disabled=none_selected
                            on_click=Callback::new(move |_| {
                                batch_add_to_queue(state, take_selected());
                            })
                        />
                        <Button
                            label="添加到歌单"
                            icon=IconName::PLUS_CIRCLE
                            size=Size::Sm
                            variant=ButtonVariant::Secondary
                            disabled=none_selected
                            on_click=Callback::new(move |_| {
                                let picked = take_selected();
                                if !picked.is_empty() {
                                    picker_tracks.set(Some(picked));
                                }
                            })
                        />
                        {move || show_like.get().unwrap_or(false).then(|| view! {
                            <Button
                                label="喜欢"
                                icon=IconName::HEART
                                size=Size::Sm
                                variant=ButtonVariant::Secondary
                                disabled=none_selected
                                on_click=Callback::new(move |_| {
                                    batch_like_tracks(state, take_selected());
                                })
                            />
                        })}
                        <Button
                            label="下载到本地"
                            icon=IconName::DOWNLOAD
                            size=Size::Sm
                            variant=ButtonVariant::Secondary
                            disabled=none_selected
                            on_click=Callback::new(move |_| {
                                batch_download_tracks(state, take_selected());
                            })
                        />
                        {move || show_unlike.get().unwrap_or(false).then(|| view! {
                            <Button
                                label="取消喜欢"
                                icon=IconName::HEART
                                size=Size::Sm
                                variant=ButtonVariant::Danger
                                disabled=none_selected
                                on_click=Callback::new(move |_| {
                                    batch_unfavorite_tracks(state, selection, take_selected());
                                })
                            />
                        })}
                        {move || remove_playlist_id.get().map(|pid| view! {
                            <Button
                                label="移出当前歌单"
                                icon=IconName::TRASH
                                size=Size::Sm
                                variant=ButtonVariant::Danger
                                disabled=none_selected
                                on_click=Callback::new(move |_| {
                                    batch_remove_from_playlist(state, selection, pid.clone(), take_selected());
                                })
                            />
                        })}
                    </div>
                </Stack>
            </Pad>
        </Card>
    }
}

fn make_zh_collator() -> Option<js_sys::Function> {
    let locales = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str("zh-CN"));
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &opts,
        &wasm_bindgen::JsValue::from_str("numeric"),
        &wasm_bindgen::JsValue::from_bool(true),
    );
    let _ = js_sys::Reflect::set(
        &opts,
        &wasm_bindgen::JsValue::from_str("sensitivity"),
        &wasm_bindgen::JsValue::from_str("base"),
    );
    Some(js_sys::Intl::Collator::new(&locales, &opts).compare())
}

fn compare_locale_text(collator: Option<&js_sys::Function>, a: &str, b: &str) -> std::cmp::Ordering {
    if let Some(cmp_fn) = collator {
        if let Ok(val) = cmp_fn.call2(
            &wasm_bindgen::JsValue::UNDEFINED,
            &wasm_bindgen::JsValue::from_str(a),
            &wasm_bindgen::JsValue::from_str(b),
        ) {
            if let Some(num) = val.as_f64() {
                if num < 0.0 {
                    return std::cmp::Ordering::Less;
                } else if num > 0.0 {
                    return std::cmp::Ordering::Greater;
                } else {
                    return std::cmp::Ordering::Equal;
                }
            }
        }
    }
    a.to_lowercase().cmp(&b.to_lowercase())
}

fn sort_favorites_tracks(
    mut tracks: Vec<Track>,
    sort_mode: &str,
    cached_keys: &HashSet<String>,
    lib_cached_keys: &HashSet<String>,
) -> Vec<Track> {
    match sort_mode {
        "added_asc" => {
            tracks.reverse();
        }
        "name_asc" | "name_desc" | "artist_asc" | "artist_desc" | "album_asc" | "source_asc" => {
            let collator = make_zh_collator();
            let desc = matches!(sort_mode, "name_desc" | "artist_desc");
            tracks.sort_by(|a, b| {
                let ord = match sort_mode {
                    "artist_asc" | "artist_desc" => {
                        compare_locale_text(collator.as_ref(), &a.artist, &b.artist).then_with(|| {
                            compare_locale_text(collator.as_ref(), &a.name, &b.name)
                        })
                    }
                    "album_asc" => {
                        compare_locale_text(collator.as_ref(), &a.album, &b.album).then_with(|| {
                            compare_locale_text(collator.as_ref(), &a.name, &b.name)
                        })
                    }
                    "source_asc" => compare_locale_text(
                        collator.as_ref(),
                        source_label(&a.source),
                        source_label(&b.source),
                    )
                    .then_with(|| compare_locale_text(collator.as_ref(), &a.name, &b.name)),
                    _ => compare_locale_text(collator.as_ref(), &a.name, &b.name).then_with(|| {
                        compare_locale_text(collator.as_ref(), &a.artist, &b.artist)
                    }),
                };
                if desc {
                    ord.reverse()
                } else {
                    ord
                }
            });
        }
        "duration_asc" => {
            tracks.sort_by(|a, b| {
                a.duration_ms
                    .cmp(&b.duration_ms)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        "duration_desc" => {
            tracks.sort_by(|a, b| {
                b.duration_ms
                    .cmp(&a.duration_ms)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        "cached_first" => {
            let rank = |t: &Track| -> u8 {
                let k = t.key();
                if t.source == "local" || lib_cached_keys.contains(&k) {
                    0
                } else if cached_keys.contains(&k) {
                    1
                } else {
                    2
                }
            };
            tracks.sort_by_key(rank);
        }
        _ => {
            // "added_desc" (default): keep original newest-first collection order
        }
    }
    tracks
}

#[component]
pub fn FavoritesPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let tab = RwSignal::new("favorites".to_string());
    let selection = BatchSelection::new();
    let picker_tracks = RwSignal::new(Option::<Vec<Track>>::None);
    let page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());

    let fav_sort_mode = Signal::derive(move || {
        let s = state.settings.get().favorites_sort;
        if s.is_empty() {
            "added_desc".to_string()
        } else {
            s
        }
    });

    let base_tracks = Signal::derive(move || {
        if tab.get() == "history" {
            state.history.get()
        } else if tab.get() == "stats" {
            state
                .play_stats
                .get()
                .into_iter()
                .map(|s| s.track)
                .collect()
        } else {
            let favs = state.favorites.get();
            let mode = fav_sort_mode.get();
            if mode == "cached_first" {
                let cached = state.cached_keys.get();
                let lib_cached = state.library_cached_keys.get();
                sort_favorites_tracks(favs, &mode, &cached, &lib_cached)
            } else {
                sort_favorites_tracks(favs, &mode, &HashSet::new(), &HashSet::new())
            }
        }
    });

    let displayed_tracks = Signal::derive(move || {
        let list = base_tracks.get();
        let q = state.page_search_query.get().trim().to_lowercase();
        if q.is_empty() {
            return list;
        }
        list.into_iter()
            .filter(|t| {
                t.name.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
                    || source_label(&t.source).to_lowercase().contains(&q)
            })
            .collect()
    });

    Effect::new(move |_| {
        let _ = tab.get();
        let _ = fav_sort_mode.get();
        let _ = state.page_search_query.get();
        page.set(1);
    });

    Effect::new(move |_| {
        let valid: HashSet<String> = displayed_tracks
            .with(|list| list.iter().map(|t| t.key()).collect());
        selection.prune(&valid);
    });

    let total_items = Signal::derive(move || displayed_tracks.with(|l| l.len()));

    let items = Signal::derive(move || {
        let ps = page_size.get();
        let cur_p = page.get();
        displayed_tracks.with(|list| {
            let (start, end, _, _) = page_bounds(list.len(), cur_p, ps);
            if start >= end {
                Vec::new()
            } else {
                state.to_track_items_offset(&list[start..end], start)
            }
        })
    });

    let find_track = move |key: &str| -> Option<Track> {
        displayed_tracks.with_untracked(|list| list.iter().find(|t| t.key() == key).cloned())
    };

    // ---- 播放统计 ----
    let confirm_clear_stats = RwSignal::new(false);
    let stats_filtered = Signal::derive(move || {
        let q = state.page_search_query.get().trim().to_lowercase();
        state
            .play_stats
            .get()
            .into_iter()
            .filter(|s: &TrackPlayStat| {
                if q.is_empty() {
                    return true;
                }
                s.track.name.to_lowercase().contains(&q)
                    || s.track.artist.to_lowercase().contains(&q)
                    || s.track.album.to_lowercase().contains(&q)
                    || source_label(&s.track.source).to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });
    let stats_rows = Signal::derive(move || {
        let list = stats_filtered.get();
        let ps = page_size.get();
        let cur_p = page.get();
        let (start, end, _, _) = page_bounds(list.len(), cur_p, ps);
        if start >= end {
            return Vec::new();
        }
        list[start..end]
            .iter()
            .enumerate()
            .map(|(i, s)| {
                TableRow::new(
                    s.key(),
                    vec![
                        format!("{}", start + i + 1),
                        s.track.name.clone(),
                        s.track.artist.clone(),
                        format!("{} 次", s.play_count),
                        format_total_duration_cn(s.total_played_ms),
                        format_epoch_date(s.last_played_at),
                    ],
                )
            })
            .collect::<Vec<_>>()
    });
    let stats_total_items = Signal::derive(move || stats_filtered.with(|l| l.len()));
    let stats_is_empty = move || stats_total_items.get() == 0;
    let stats_not_empty = move || stats_total_items.get() > 0;

    let sort_options = vec![
        SelectOption::new("added_desc", "最近收藏 (默认)"),
        SelectOption::new("added_asc", "最早收藏"),
        SelectOption::new("name_asc", "按歌名 (A → Z)"),
        SelectOption::new("name_desc", "按歌名 (Z → A)"),
        SelectOption::new("artist_asc", "按歌手 (A → Z)"),
        SelectOption::new("artist_desc", "按歌手 (Z → A)"),
        SelectOption::new("album_asc", "按专辑 (A → Z)"),
        SelectOption::new("duration_asc", "按时长 (短 → 长)"),
        SelectOption::new("duration_desc", "按时长 (长 → 短)"),
        SelectOption::new("source_asc", "按音源平台"),
        SelectOption::new("cached_first", "已缓存优先"),
    ];

    view! {
        <Pad>
            <Stack>
                <Cluster between=true>
                    <Tabs
                        tabs=vec![
                            TabItem::new("favorites", "我喜欢的音乐"),
                            TabItem::new("history", "最近播放"),
                            TabItem::new("stats", "播放统计"),
                        ]
                        value=Signal::derive(move || tab.get())
                        label="收藏与历史"
                        on_change=Callback::new(move |t| {
                            tab.set(t);
                            selection.clear();
                        })
                    />
                    <Cluster>
                        <Show when=move || tab.get() == "favorites">
                            <Select
                                options=sort_options.clone()
                                value=fav_sort_mode
                                width=164
                                label="收藏排序方式"
                                on_change=Callback::new(move |val: String| {
                                    let mut next = state.settings.get_untracked();
                                    next.favorites_sort = val;
                                    state.apply_settings(next);
                                })
                            />
                        </Show>
                        <Show when=move || tab.get() == "stats">
                            <Button
                                label="清空统计"
                                icon=IconName::TRASH
                                variant=ButtonVariant::Secondary
                                disabled=Signal::derive(move || state.play_stats.with(|l| l.is_empty()))
                                on_click=Callback::new(move |_| confirm_clear_stats.set(true))
                            />
                        </Show>
                        <Show when=move || tab.get() != "stats">
                            {move || {
                                let is_multi = selection.active.get();
                                view! {
                                    <Button
                                        label=if is_multi { "完成" } else { "批量管理" }
                                        icon=if is_multi { IconName::CHECK } else { IconName::SQUARE_CHECK }
                                        variant=if is_multi { ButtonVariant::Tonal } else { ButtonVariant::Secondary }
                                        disabled=Signal::derive(move || {
                                            !selection.active.get() && displayed_tracks.with(|l| l.is_empty())
                                        })
                                        on_click=Callback::new(move |_| selection.toggle_mode())
                                    />
                                }
                            }}
                        </Show>
                        <Button
                            label="播放全部"
                            icon=IconName::PLAY
                            variant=ButtonVariant::Primary
                            disabled=Signal::derive(move || displayed_tracks.with(|l| l.is_empty()))
                            on_click=Callback::new(move |_| {
                                let list = displayed_tracks.get_untracked();
                                state.play_tracks(list, 0);
                            })
                        />
                    </Cluster>
                </Cluster>

                {move || {
                    let q = state.page_search_query.get();
                    let trimmed = q.trim().to_string();
                    (!trimmed.is_empty()).then(|| {
                        let shown = displayed_tracks.with(|l| l.len());
                        let total = base_tracks.with(|l| l.len());
                        view! {
                            <div class="aria-chips">
                                <Badge
                                    label=format!("搜索「{trimmed}」：{shown} / {total} 首")
                                    variant=BadgeVariant::Accent
                                />
                                <Chip
                                    label="清除搜索"
                                    icon=IconName::X
                                    size=Size::Sm
                                    on_click=Callback::new(move |_| state.page_search_query.set(String::new()))
                                />
                            </div>
                        }
                    })
                }}

                <Show when=move || selection.active.get()>
                    <BatchToolbar
                        selection=selection
                        tracks=displayed_tracks
                        picker_tracks=picker_tracks
                        show_like=Signal::derive(move || tab.get() == "history")
                        show_unlike=Signal::derive(move || tab.get() == "favorites")
                    />
                </Show>

                <Card>
                    <Pad>
                        {move || {
                            if tab.get() == "stats" {
                                view! {
                                    <div class="aria-stats-head">
                                        <span class="aria-muted">
                                            "按累计播放次数排序 · 点击任意行立即播放（累计有效收听 30 秒，短音频按一半时长计一次）"
                                        </span>
                                        <span class="aria-stats-head__sum">
                                            {move || {
                                                let stats = state.play_stats.get();
                                                let plays: u64 = stats.iter().map(|s| s.play_count).sum();
                                                format!("共 {} 首 · 累计 {} 次播放", stats.len(), plays)
                                            }}
                                        </span>
                                    </div>
                                    <Show when=stats_is_empty>
                                        <div class="aria-stats-empty">
                                            <Icon name=media_icons::MUSIC size=28 />
                                            <span>"还没有播放统计 · 多听几首歌就会自动记录"</span>
                                        </div>
                                    </Show>
                                    <Show when=stats_not_empty>
                                        {move || {
                                            let rows = stats_rows.get();
                                            view! {
                                                <Table
                                                    columns=vec![
                                                        TableColumn::new("rank", "#").right(),
                                                        TableColumn::new("title", "歌曲"),
                                                        TableColumn::new("artist", "歌手"),
                                                        TableColumn::new("count", "播放次数").right(),
                                                        TableColumn::new("total", "累计收听").right(),
                                                        TableColumn::new("last", "最近播放").right(),
                                                    ]
                                                    rows=rows
                                                    dense=true
                                                    selected_key=MaybeProp::derive(move || {
                                                        state.current_track.get().map(|t| t.key())
                                                    })
                                                    on_select=Callback::new(move |key: String| {
                                                        let list: Vec<Track> = stats_filtered
                                                            .get_untracked()
                                                            .into_iter()
                                                            .map(|s| s.track)
                                                            .collect();
                                                        if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                            state.play_tracks(list, idx);
                                                        }
                                                    })
                                                />
                                            }
                                        }}
                                    </Show>
                                    <ListPaginationBar
                                        page=page
                                        total_items=stats_total_items
                                        page_size=page_size
                                        scroll_top=true
                                    />
                                }
                                .into_any()
                            } else {
                                view! {
                                    <TrackList
                                        items=items
                                        active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                                        is_playing=Signal::derive(move || state.playing.get())
                                        selectable=Signal::derive(move || selection.active.get())
                                        selected_ids=Signal::derive(move || selection.selected.get())
                                        on_toggle_select=Callback::new(move |(key, shift): (String, bool)| {
                                            let ordered: Vec<String> = displayed_tracks.with_untracked(|list| {
                                                list.iter().map(|t| t.key()).collect()
                                            });
                                            selection.toggle_key(&key, shift, &ordered);
                                        })
                                        on_play=Callback::new(move |key: String| {
                                            let list = displayed_tracks.get_untracked();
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
                                            let list = displayed_tracks.get_untracked();
                                            if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                let track = list[idx].clone();
                                                ctx_menu.open_track(track, x, y, Some((list, idx)), None, None);
                                            }
                                        })
                                        empty_text="暂无曲目"
                                    />
                                    <ListPaginationBar
                                        page=page
                                        total_items=total_items
                                        page_size=page_size
                                        scroll_top=true
                                    />
                                }
                                .into_any()
                            }
                        }}
                    </Pad>
                </Card>

                <Dialog
                    open=Signal::derive(move || confirm_clear_stats.get())
                    title="清空播放统计？"
                    description="所有歌曲的播放次数与累计收听时长都会被清空，此操作无法撤销。"
                    width=380
                    on_close=Callback::new(move |_| confirm_clear_stats.set(false))
                    actions=Box::new(move || {
                        view! {
                            <Cluster>
                                <Button
                                    label="取消"
                                    variant=ButtonVariant::Plain
                                    on_click=Callback::new(move |_| confirm_clear_stats.set(false))
                                />
                                <Button
                                    label="清空统计"
                                    variant=ButtonVariant::Primary
                                    on_click=Callback::new(move |_| {
                                        confirm_clear_stats.set(false);
                                        state.clear_play_stats();
                                    })
                                />
                            </Cluster>
                        }
                        .into_any()
                    })
                />

                <BatchPlaylistPickerDialog tracks=picker_tracks />
            </Stack>
        </Pad>
    }
}

/// 歌单封面组件：支持自定义封面、4 宫格专辑封面拼贴（Mosaic）与单张封面自动回退。
#[component]
fn PlaylistCover(
    playlist: UserPlaylist,
    #[prop(optional)] size: CoverArtSize,
    #[prop(into, optional)] playing: MaybeProp<bool>,
    #[prop(optional)] on_play: Option<Callback<()>>,
) -> impl IntoView {
    let custom = playlist.custom_cover();
    let mosaic = if custom.is_none() {
        playlist.distinct_track_covers(4)
    } else {
        Vec::new()
    };

    if mosaic.len() >= 4 {
        let size_cls = match size {
            CoverArtSize::Xs => "c-cover--xs",
            CoverArtSize::Sm => "c-cover--sm",
            CoverArtSize::Md => "c-cover--md",
            CoverArtSize::Lg => "c-cover--lg",
            CoverArtSize::Hero => "c-cover--hero",
        };
        let play_px = match size {
            CoverArtSize::Xs => 12u16,
            CoverArtSize::Sm => 14,
            CoverArtSize::Md => 18,
            CoverArtSize::Lg => 22,
            CoverArtSize::Hero => 26,
        };
        let mut cls = format!("c-cover {size_cls} aria-pl-mosaic");
        if on_play.is_some() {
            cls.push_str(" c-cover--interactive");
        }
        let is_playing = move || playing.get().unwrap_or(false);
        view! {
            <div
                class=cls
                data-playing=move || is_playing().then_some("true")
            >
                <div class="aria-pl-mosaic__grid">
                    {mosaic.into_iter().take(4).map(|url| {
                        view! {
                            <img
                                class="aria-pl-mosaic__cell"
                                src=url
                                alt=""
                                loading="lazy"
                                draggable="false"
                            />
                        }
                    }).collect_view()}
                </div>
                {move || {
                    (is_playing() && size != CoverArtSize::Xs).then(|| view! {
                        <span class="c-cover__eq" aria-hidden="true">
                            <span></span>
                            <span></span>
                            <span></span>
                        </span>
                    })
                }}
                {on_play.map(|cb| {
                    view! {
                        <button
                            type="button"
                            class="c-cover__play"
                            aria-label="播放歌单"
                            on:click=move |ev| {
                                ev.stop_propagation();
                                cb.run(());
                            }
                        >
                            <Icon name=IconName::PLAY size=play_px />
                        </button>
                    }
                })}
            </div>
        }
        .into_any()
    } else {
        let src = playlist.effective_cover_url().unwrap_or_default();
        if let Some(cb) = on_play {
            view! {
                <CoverArt
                    src=src
                    size=size
                    alt=playlist.name
                    playing=Signal::derive(move || playing.get().unwrap_or(false))
                    on_play=cb
                />
            }
            .into_any()
        } else {
            view! {
                <CoverArt
                    src=src
                    size=size
                    alt=playlist.name
                    playing=Signal::derive(move || playing.get().unwrap_or(false))
                />
            }
            .into_any()
        }
    }
}

fn trigger_file_download(filename: &str, content: &str, mime: &str) {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(content));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = doc.create_element("a") {
        if let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
            anchor.set_href(&url);
            anchor.set_download(filename);
            anchor.click();
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn copy_text_to_clipboard(text: String, success_msg: &'static str) {
    let Some(win) = web_sys::window() else { return };
    let clipboard = win.navigator().clipboard();
    spawn_local(async move {
        let promise = clipboard.write_text(&text);
        if JsFuture::from(promise).await.is_ok() {
            toast_with(success_msg, Tone::Success, None);
        } else {
            toast_with("复制到剪贴板失败", Tone::Warning, None);
        }
    });
}

fn format_playlist_m3u8(pl: &UserPlaylist) -> String {
    let mut out = String::from("#EXTM3U\n");
    out.push_str(&format!("#PLAYLIST:{}\n", pl.name));
    for t in &pl.tracks {
        let secs = (t.duration_ms / 1000) as i64;
        let title = if t.artist.trim().is_empty() {
            t.name.clone()
        } else {
            format!("{} - {}", t.artist, t.name)
        };
        out.push_str(&format!("#EXTINF:{secs},{title}\n"));
        if t.source == "local" {
            out.push_str(&format!("{}\n", t.id));
        } else {
            out.push_str(&format!("aria://{}/{}\n", t.source, t.id));
        }
    }
    out
}

fn format_playlist_share_text(pl: &UserPlaylist) -> String {
    let mut out = format!("🎵 歌单：{}\n", pl.name);
    if !pl.description.trim().is_empty() {
        out.push_str(&format!("📝 简介：{}\n", pl.description.trim()));
    }
    out.push_str(&format!(
        "📊 共 {} 首 · 总时长 {}\n\n",
        pl.tracks.len(),
        format_total_duration_cn(pl.total_duration_ms())
    ));
    for (idx, t) in pl.tracks.iter().enumerate() {
        let album_part = if t.album.trim().is_empty() {
            String::new()
        } else {
            format!(" · 《{}》", t.album.trim())
        };
        out.push_str(&format!(
            "{:02}. {} - {}{} [{} / {}]\n",
            idx + 1,
            t.name,
            if t.artist.trim().is_empty() {
                "未知歌手"
            } else {
                t.artist.trim()
            },
            album_part,
            format_duration(t.duration_ms),
            source_label(&t.source)
        ));
    }
    out
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportedPlaylistPayload {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    cover_url: Option<String>,
    #[serde(default)]
    tracks: Vec<Track>,
}

fn parse_imported_playlist_json(raw: &str) -> Result<(String, String, Option<String>, Vec<Track>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("导入内容为空".to_string());
    }
    if let Ok(pl) = serde_json::from_str::<ImportedPlaylistPayload>(trimmed) {
        if !pl.name.trim().is_empty() || !pl.tracks.is_empty() {
            let name = if pl.name.trim().is_empty() {
                "导入的歌单".to_string()
            } else {
                pl.name.trim().to_string()
            };
            return Ok((name, pl.description, pl.cover_url, pl.tracks));
        }
    }
    if let Ok(tracks) = serde_json::from_str::<Vec<Track>>(trimmed) {
        return Ok(("导入的歌单".to_string(), String::new(), None, tracks));
    }
    Err("无法识别的歌单 JSON 格式（支持 Aria 导出的歌单 JSON 或曲目数组）".to_string())
}

#[component]
fn PlaylistModalsHost() -> impl IntoView {
    let state = PlayerState::use_state();

    // Form state for Create / Edit modal
    let edit_name = RwSignal::new(String::new());
    let edit_desc = RwSignal::new(String::new());
    let edit_cover = RwSignal::new(String::new());
    let edit_pinned = RwSignal::new(false);
    let create_seed_source = RwSignal::new("empty".to_string());
    let busy = RwSignal::new(false);

    // State for Import modal
    let import_tab = RwSignal::new("json".to_string());
    let import_name = RwSignal::new(String::new());
    let import_json_text = RwSignal::new(String::new());
    let import_from_collection = RwSignal::new("favorites".to_string());

    // Initialize form fields whenever `state.playlist_modal` changes
    Effect::new(move |_| {
        match state.playlist_modal.get() {
            Some(PlaylistModalRequest::Create) => {
                edit_name.set(String::new());
                edit_desc.set(String::new());
                edit_cover.set(String::new());
                edit_pinned.set(false);
                create_seed_source.set("empty".to_string());
                busy.set(false);
            }
            Some(PlaylistModalRequest::Edit(pl)) => {
                edit_name.set(pl.name);
                edit_desc.set(pl.description);
                edit_cover.set(pl.cover_url.unwrap_or_default());
                edit_pinned.set(pl.pinned);
                busy.set(false);
            }
            Some(PlaylistModalRequest::Import) => {
                import_tab.set("json".to_string());
                import_name.set(String::new());
                import_json_text.set(String::new());
                import_from_collection.set("favorites".to_string());
                busy.set(false);
            }
            _ => {
                busy.set(false);
            }
        }
    });

    let close = move || {
        if !busy.get_untracked() {
            state.playlist_modal.set(None);
        }
    };

    view! {
        // 1. 新建 / 编辑歌单弹窗
        <Dialog
            open=Signal::derive(move || {
                matches!(
                    state.playlist_modal.get(),
                    Some(PlaylistModalRequest::Create | PlaylistModalRequest::Edit(_))
                )
            })
            title=if matches!(
                state.playlist_modal.get_untracked(),
                Some(PlaylistModalRequest::Edit(_))
            ) {
                "编辑歌单信息"
            } else {
                "创建自建歌单"
            }
            description="设置歌单名称、心情简介、封面与置顶状态"
            width=460
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let req = state.playlist_modal.get();
                let editing_pl = match req {
                    Some(PlaylistModalRequest::Edit(pl)) => Some(pl),
                    Some(PlaylistModalRequest::Create) => None,
                    _ => return view! { <div></div> }.into_any(),
                };
                let is_edit = editing_pl.is_some();
                let edit_id = editing_pl.as_ref().map(|p| p.id.clone());
                let candidate_covers = editing_pl
                    .as_ref()
                    .map(|p| p.distinct_track_covers(8))
                    .unwrap_or_default();

                let submit = {
                    let edit_id = edit_id.clone();
                    move || {
                        if busy.get_untracked() {
                            return;
                        }
                        let name = edit_name.get_untracked().trim().to_string();
                        if name.is_empty() {
                            toast_with("歌单名称不能为空", Tone::Warning, None);
                            return;
                        }
                        let desc = edit_desc.get_untracked().trim().to_string();
                        let cover = edit_cover.get_untracked().trim().to_string();
                        let pinned = edit_pinned.get_untracked();
                        busy.set(true);

                        if let Some(pid) = edit_id.clone() {
                            spawn_local(async move {
                                match tauri_bridge::library_update_playlist(
                                    &pid,
                                    &name,
                                    Some(&desc),
                                    Some(&cover),
                                    Some(pinned),
                                )
                                .await
                                {
                                    Ok(updated) => {
                                        let mut ordered_ids = Vec::new();
                                        state.playlists.update(|all| {
                                            if let Some(slot) =
                                                all.iter_mut().find(|p| p.id == updated.id)
                                            {
                                                *slot = updated;
                                            }
                                            all.sort_by_key(|p| !p.pinned);
                                            ordered_ids =
                                                all.iter().map(|p| p.id.clone()).collect();
                                        });
                                        let _ =
                                            tauri_bridge::library_reorder_playlists(&ordered_ids)
                                                .await;
                                        busy.set(false);
                                        state.playlist_modal.set(None);
                                        toast_with("歌单信息已更新", Tone::Success, None);
                                    }
                                    Err(e) => {
                                        busy.set(false);
                                        toast_with(format!("保存失败：{e}"), Tone::Danger, None);
                                    }
                                }
                            });
                        } else {
                            let seed = create_seed_source.get_untracked();
                            let initial_tracks: Vec<Track> = match seed.as_str() {
                                "favorites" => state.favorites.get_untracked(),
                                "history" => state.history.get_untracked(),
                                "queue" => state.queue.get_untracked(),
                                _ => Vec::new(),
                            };
                            spawn_local(async move {
                                let cover_opt =
                                    if cover.is_empty() { None } else { Some(cover.as_str()) };
                                match tauri_bridge::library_create_playlist_with_meta(
                                    &name,
                                    Some(&desc),
                                    cover_opt,
                                    pinned,
                                    Some(&initial_tracks),
                                )
                                .await
                                {
                                    Ok(pl) => {
                                        let pid = pl.id.clone();
                                        let track_count = pl.tracks.len();
                                        let added_tracks = pl.tracks.clone();
                                        let mut ordered_ids = Vec::new();
                                        state.playlists.update(|all| {
                                            all.push(pl);
                                            all.sort_by_key(|p| !p.pinned);
                                            ordered_ids =
                                                all.iter().map(|p| p.id.clone()).collect();
                                        });
                                        if !added_tracks.is_empty() {
                                            state.cache_library_tracks_in_background(added_tracks);
                                        }
                                        if pinned {
                                            let _ = tauri_bridge::library_reorder_playlists(
                                                &ordered_ids,
                                            )
                                            .await;
                                        }
                                        state.selected_playlist_id.set(Some(pid));
                                        busy.set(false);
                                        state.playlist_modal.set(None);
                                        if track_count > 0 {
                                            toast_with(
                                                format!(
                                                    "已创建歌单「{name}」并导入 {track_count} 首曲目"
                                                ),
                                                Tone::Success,
                                                None,
                                            );
                                        } else {
                                            toast_with(
                                                format!("已创建歌单「{name}」"),
                                                Tone::Success,
                                                None,
                                            );
                                        }
                                    }
                                    Err(e) => {
                                        busy.set(false);
                                        toast_with(format!("创建失败：{e}"), Tone::Danger, None);
                                    }
                                }
                            });
                        }
                    }
                };
                let submit_enter = submit.clone();

                view! {
                    <Stack>
                        <Row label="歌单名称" wide=true>
                            <Field
                                value=edit_name
                                placeholder="例如：深夜码字 BGM / 华语无损精选"
                                icon=media_icons::LIST_MUSIC
                                on_input=Callback::new(move |v| edit_name.set(v))
                                on_enter=Callback::new(move |_| submit_enter())
                            />
                        </Row>

                        <Row label="歌单简介" wide=true>
                            <TextArea
                                value=edit_desc
                                rows=3
                                placeholder="添加歌单风格、心情或备注（可选）..."
                                on_input=Callback::new(move |v| edit_desc.set(v))
                            />
                        </Row>

                        <Row label="封面图片" wide=true>
                            <Stack>
                                <Cluster>
                                    <Fill>
                                        <Field
                                            value=edit_cover
                                            placeholder="输入图片 URL，或留空自动拼贴曲目封面"
                                            icon=IconName::IMAGE
                                            on_input=Callback::new(move |v| edit_cover.set(v))
                                        />
                                    </Fill>
                                    <Show when=move || !edit_cover.get().trim().is_empty()>
                                        <Button
                                            label="恢复自动封面"
                                            size=Size::Sm
                                            variant=ButtonVariant::Secondary
                                            on_click=Callback::new(move |_| edit_cover.set(String::new()))
                                        />
                                    </Show>
                                </Cluster>

                                {(!candidate_covers.is_empty()).then(|| {
                                    view! {
                                        <div class="aria-pl-cover-picker">
                                            <span class="aria-muted">"从歌单内曲目封面选取："</span>
                                            <div class="aria-pl-cover-picker__strip">
                                                {candidate_covers.into_iter().map(|url| {
                                                    let url_click = url.clone();
                                                    let url_check = url.clone();
                                                    view! {
                                                        <button
                                                            type="button"
                                                            class="aria-pl-cover-picker__item"
                                                            data-selected=move || {
                                                                (edit_cover.get().trim() == url_check.as_str()).then_some("1")
                                                            }
                                                            title="设为歌单封面"
                                                            on:click=move |_| edit_cover.set(url_click.clone())
                                                        >
                                                            <img src=url alt="" loading="lazy" draggable="false" />
                                                        </button>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        </div>
                                    }
                                })}
                            </Stack>
                        </Row>

                        {(!is_edit).then(|| {
                            let fav_len = state.favorites.with_untracked(|f| f.len());
                            let hist_len = state.history.with_untracked(|h| h.len());
                            let queue_len = state.queue.with_untracked(|q| q.len());
                            view! {
                                <Row label="初始曲目" hint="可选从现有列表一键导入初始曲目">
                                    <Select
                                        options=vec![
                                            SelectOption::new("empty", "空白歌单（稍后添加）"),
                                            SelectOption::new("favorites", format!("从「我喜欢的音乐」导入 ({fav_len} 首)")),
                                            SelectOption::new("queue", format!("从「当前播放队列」导入 ({queue_len} 首)")),
                                            SelectOption::new("history", format!("从「最近播放」导入 ({hist_len} 首)")),
                                        ]
                                        value=Signal::derive(move || create_seed_source.get())
                                        width=240
                                        label="初始曲目来源"
                                        on_change=Callback::new(move |v| create_seed_source.set(v))
                                    />
                                </Row>
                            }
                        })}

                        <Row label="置顶歌单" hint="置顶后始终排在歌单列表最前面">
                            <Switch
                                checked=Signal::derive(move || edit_pinned.get())
                                on_change=Callback::new(move |v| edit_pinned.set(v))
                            />
                        </Row>

                        <div class="c-dialog__actions">
                            <Button
                                label="取消"
                                variant=ButtonVariant::Plain
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| close())
                            />
                            <Button
                                label=if is_edit { "保存修改" } else { "立即创建" }
                                icon=IconName::CHECK
                                variant=ButtonVariant::Primary
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| submit())
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>

        // 2. 删除歌单确认弹窗
        <Dialog
            open=Signal::derive(move || {
                matches!(state.playlist_modal.get(), Some(PlaylistModalRequest::Delete(_)))
            })
            title="删除自建歌单"
            description="此操作将永久删除该歌单及其曲目编排"
            width=400
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(PlaylistModalRequest::Delete(pl)) = state.playlist_modal.get() else {
                    return view! { <div></div> }.into_any();
                };
                let pid = pl.id.clone();
                let pname = pl.name.clone();
                let track_len = pl.tracks.len();
                view! {
                    <Stack>
                        <div class="aria-pl-picker-row">
                            <PlaylistCover playlist=pl.clone() size=CoverArtSize::Sm />
                            <div class="aria-pl-picker-row__info">
                                <div class="aria-pl-picker-row__name">{pl.name.clone()}</div>
                                <div class="aria-pl-picker-row__meta">
                                    {format!("包含 {track_len} 首曲目")}
                                </div>
                            </div>
                        </div>
                        <div class="aria-muted">
                            {format!("确定要删除歌单「{pname}」吗？歌单内的下载文件与「我喜欢的音乐」不会受到影响。")}
                        </div>
                        <div class="c-dialog__actions">
                            <Button
                                label="取消"
                                variant=ButtonVariant::Plain
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| close())
                            />
                            <Button
                                label="确认删除"
                                icon=IconName::TRASH
                                variant=ButtonVariant::Danger
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| {
                                    if busy.get_untracked() {
                                        return;
                                    }
                                    let pid = pid.clone();
                                    let pname = pname.clone();
                                    busy.set(true);
                                    spawn_local(async move {
                                        match tauri_bridge::library_delete_playlist(&pid).await {
                                            Ok(true) => {
                                                state.playlists.update(|all| all.retain(|p| p.id != pid));
                                                if state.selected_playlist_id.get_untracked().as_deref()
                                                    == Some(pid.as_str())
                                                {
                                                    let next_id = state
                                                        .playlists
                                                        .with_untracked(|all| all.first().map(|p| p.id.clone()));
                                                    state.selected_playlist_id.set(next_id);
                                                }
                                                busy.set(false);
                                                state.playlist_modal.set(None);
                                                state.refresh_cache_stats();
                                                toast_with(
                                                    format!("已删除歌单「{pname}」"),
                                                    Tone::Success,
                                                    None,
                                                );
                                            }
                                            Ok(false) => {
                                                busy.set(false);
                                                state.playlist_modal.set(None);
                                            }
                                            Err(e) => {
                                                busy.set(false);
                                                toast_with(format!("删除失败：{e}"), Tone::Danger, None);
                                            }
                                        }
                                    });
                                })
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>

        // 3. 清空歌单曲目确认弹窗
        <Dialog
            open=Signal::derive(move || {
                matches!(state.playlist_modal.get(), Some(PlaylistModalRequest::Clear(_)))
            })
            title="清空歌单曲目"
            description="移除该歌单中的所有曲目，但保留歌单本身"
            width=400
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(PlaylistModalRequest::Clear(pl)) = state.playlist_modal.get() else {
                    return view! { <div></div> }.into_any();
                };
                let pid = pl.id.clone();
                let pname = pl.name.clone();
                let count = pl.tracks.len();
                view! {
                    <Stack>
                        <div class="aria-muted">
                            {format!("确定要清空歌单「{pname}」中的全部 {count} 首曲目吗？")}
                        </div>
                        <div class="c-dialog__actions">
                            <Button
                                label="取消"
                                variant=ButtonVariant::Plain
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| close())
                            />
                            <Button
                                label="确认清空"
                                icon=IconName::MINUS_CIRCLE
                                variant=ButtonVariant::Danger
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| {
                                    if busy.get_untracked() {
                                        return;
                                    }
                                    let pid = pid.clone();
                                    let pname = pname.clone();
                                    busy.set(true);
                                    spawn_local(async move {
                                        match tauri_bridge::library_clear_playlist(&pid).await {
                                            Ok(updated) => {
                                                state.playlists.update(|all| {
                                                    if let Some(slot) =
                                                        all.iter_mut().find(|p| p.id == updated.id)
                                                    {
                                                        *slot = updated;
                                                    }
                                                });
                                                busy.set(false);
                                                state.playlist_modal.set(None);
                                                state.refresh_cache_stats();
                                                toast_with(
                                                    format!("已清空歌单「{pname}」"),
                                                    Tone::Success,
                                                    None,
                                                );
                                            }
                                            Err(e) => {
                                                busy.set(false);
                                                toast_with(format!("清空失败：{e}"), Tone::Danger, None);
                                            }
                                        }
                                    });
                                })
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>

        // 4. 导出与分享歌单弹窗
        <Dialog
            open=Signal::derive(move || {
                matches!(state.playlist_modal.get(), Some(PlaylistModalRequest::Export(_)))
            })
            title="导出与分享歌单"
            description="导出为可无损恢复的 JSON 文件、通用 M3U8 播放列表或纯文本清单"
            width=440
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            {move || {
                let Some(PlaylistModalRequest::Export(pl)) = state.playlist_modal.get() else {
                    return view! { <div></div> }.into_any();
                };
                let pl_json_dl = pl.clone();
                let pl_m3u_dl = pl.clone();
                let pl_text_cp = pl.clone();
                let pl_json_cp = pl.clone();
                view! {
                    <Stack>
                        <div class="aria-pl-picker-row">
                            <PlaylistCover playlist=pl.clone() size=CoverArtSize::Sm />
                            <div class="aria-pl-picker-row__info">
                                <div class="aria-pl-picker-row__name">{pl.name.clone()}</div>
                                <div class="aria-pl-picker-row__meta">
                                    {format!(
                                        "{} 首曲目 · 总时长 {}",
                                        pl.tracks.len(),
                                        format_total_duration_cn(pl.total_duration_ms())
                                    )}
                                </div>
                            </div>
                        </div>

                        <Stack>
                            <Button
                                label="导出 Aria 歌单文件 (.json)"
                                icon=IconName::DOWNLOAD
                                variant=ButtonVariant::Primary
                                on_click=Callback::new(move |_| {
                                    if let Ok(json_str) = serde_json::to_string_pretty(&pl_json_dl) {
                                        let safe_name: String = pl_json_dl
                                            .name
                                            .chars()
                                            .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
                                            .collect();
                                        trigger_file_download(
                                            &format!("aria-playlist-{safe_name}.json"),
                                            &json_str,
                                            "application/json;charset=utf-8",
                                        );
                                        toast_with("歌单 JSON 已导出", Tone::Success, None);
                                    }
                                })
                            />
                            <Button
                                label="导出通用 M3U8 播放列表 (.m3u8)"
                                icon=media_icons::LIST_MUSIC
                                variant=ButtonVariant::Tonal
                                on_click=Callback::new(move |_| {
                                    let m3u = format_playlist_m3u8(&pl_m3u_dl);
                                    let safe_name: String = pl_m3u_dl
                                        .name
                                        .chars()
                                        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
                                        .collect();
                                    trigger_file_download(
                                        &format!("{safe_name}.m3u8"),
                                        &m3u,
                                        "audio/x-mpegurl;charset=utf-8",
                                    );
                                    toast_with("M3U8 播放列表已导出", Tone::Success, None);
                                })
                            />
                            <Button
                                label="复制纯文本曲目清单（适合分享）"
                                icon=IconName::COPY
                                variant=ButtonVariant::Secondary
                                on_click=Callback::new(move |_| {
                                    let txt = format_playlist_share_text(&pl_text_cp);
                                    copy_text_to_clipboard(txt, "已复制歌单曲目清单到剪贴板");
                                })
                            />
                            <Button
                                label="复制歌单 JSON 到剪贴板"
                                icon=IconName::FILE_TEXT
                                variant=ButtonVariant::Secondary
                                on_click=Callback::new(move |_| {
                                    if let Ok(json_str) = serde_json::to_string_pretty(&pl_json_cp) {
                                        copy_text_to_clipboard(json_str, "已复制歌单 JSON 到剪贴板");
                                    }
                                })
                            />
                        </Stack>

                        <div class="c-dialog__actions">
                            <Button
                                label="完成"
                                variant=ButtonVariant::Plain
                                on_click=Callback::new(move |_| close())
                            />
                        </div>
                    </Stack>
                }.into_any()
            }}
        </Dialog>

        // 5. 导入歌单弹窗
        <Dialog
            open=Signal::derive(move || {
                matches!(state.playlist_modal.get(), Some(PlaylistModalRequest::Import))
            })
            title="导入歌单"
            description="从 Aria 歌单 JSON 文件、剪贴板或现有曲库快速创建歌单"
            width=460
            dismissible=true
            on_close=Callback::new(move |_| close())
        >
            <Stack>
                <Tabs
                    tabs=vec![
                        TabItem::new("json", "从 JSON 文件 / 文本导入"),
                        TabItem::new("library", "从现有收藏 / 队列生成"),
                    ]
                    value=Signal::derive(move || import_tab.get())
                    label="导入方式"
                    on_change=Callback::new(move |t| import_tab.set(t))
                />

                <Show
                    when=move || import_tab.get() == "json"
                    fallback=move || {
                        let fav_len = state.favorites.with(|f| f.len());
                        let hist_len = state.history.with(|h| h.len());
                        let queue_len = state.queue.with(|q| q.len());
                        view! {
                            <Stack>
                                <Row label="新歌单名称" wide=true>
                                    <Field
                                        value=import_name
                                        placeholder="输入生成的歌单名称"
                                        on_input=Callback::new(move |v| import_name.set(v))
                                    />
                                </Row>
                                <Row label="曲目来源">
                                    <Select
                                        options=vec![
                                            SelectOption::new("favorites", format!("我喜欢的音乐 ({fav_len} 首)")),
                                            SelectOption::new("queue", format!("当前播放队列 ({queue_len} 首)")),
                                            SelectOption::new("history", format!("最近播放历史 ({hist_len} 首)")),
                                        ]
                                        value=Signal::derive(move || import_from_collection.get())
                                        width=240
                                        label="选择曲目来源"
                                        on_change=Callback::new(move |v| import_from_collection.set(v))
                                    />
                                </Row>
                                <div class="c-dialog__actions">
                                    <Button
                                        label="取消"
                                        variant=ButtonVariant::Plain
                                        on_click=Callback::new(move |_| close())
                                    />
                                    <Button
                                        label="生成歌单"
                                        icon=IconName::CHECK
                                        variant=ButtonVariant::Primary
                                        disabled=Signal::derive(move || busy.get())
                                        on_click=Callback::new(move |_| {
                                            if busy.get_untracked() {
                                                return;
                                            }
                                            let src = import_from_collection.get_untracked();
                                            let (default_name, list) = match src.as_str() {
                                                "queue" => ("队列快照歌单", state.queue.get_untracked()),
                                                "history" => ("最近常听精选", state.history.get_untracked()),
                                                _ => ("我喜欢的音乐备份", state.favorites.get_untracked()),
                                            };
                                            let custom = import_name.get_untracked().trim().to_string();
                                            let target_name = if custom.is_empty() {
                                                default_name.to_string()
                                            } else {
                                                custom
                                            };
                                            busy.set(true);
                                            spawn_local(async move {
                                                match tauri_bridge::library_create_playlist_with_meta(
                                                    &target_name,
                                                    None,
                                                    None,
                                                    false,
                                                    Some(&list),
                                                )
                                                .await
                                                {
                                                    Ok(pl) => {
                                                        let count = pl.tracks.len();
                                                        let added_tracks = pl.tracks.clone();
                                                        state.selected_playlist_id.set(Some(pl.id.clone()));
                                                        state.playlists.update(|all| all.push(pl));
                                                        state.cache_library_tracks_in_background(added_tracks);
                                                        busy.set(false);
                                                        state.playlist_modal.set(None);
                                                        toast_with(
                                                            format!("已创建歌单「{target_name}」（共 {count} 首）"),
                                                            Tone::Success,
                                                            None,
                                                        );
                                                    }
                                                    Err(e) => {
                                                        busy.set(false);
                                                        toast_with(format!("创建失败：{e}"), Tone::Danger, None);
                                                    }
                                                }
                                            });
                                        })
                                    />
                                </div>
                            </Stack>
                        }
                    }
                >
                    <Stack>
                        <Row label="选择 JSON 文件" hint="支持 Aria 导出的 .json 歌单文件">
                            <label class="c-btn c-btn--secondary c-btn--sm" style="cursor:pointer">
                                <Icon name=IconName::FOLDER_OPEN size=14 />
                                <span>"选择本地 .json 文件"</span>
                                <input
                                    type="file"
                                    accept=".json,application/json"
                                    style="display:none"
                                    on:change=move |ev: web_sys::Event| {
                                        let Some(input) = ev
                                            .target()
                                            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                                        else {
                                            return;
                                        };
                                        let Some(files) = input.files() else { return };
                                        let Some(file) = files.get(0) else { return };
                                        spawn_local(async move {
                                            if let Ok(js_val) = JsFuture::from(file.text()).await {
                                                if let Some(txt) = js_val.as_string() {
                                                    if let Ok((parsed_name, _, _, _)) =
                                                        parse_imported_playlist_json(&txt)
                                                    {
                                                        if import_name.get_untracked().trim().is_empty() {
                                                            import_name.set(parsed_name);
                                                        }
                                                    }
                                                    import_json_text.set(txt);
                                                }
                                            }
                                        });
                                    }
                                />
                            </label>
                        </Row>

                        <Row label="歌单名称（可选覆盖）" wide=true>
                            <Field
                                value=import_name
                                placeholder="留空则使用 JSON 中的原歌单名称"
                                on_input=Callback::new(move |v| import_name.set(v))
                            />
                        </Row>

                        <Row label="JSON 内容" wide=true>
                            <TextArea
                                value=import_json_text
                                rows=5
                                placeholder="粘贴 Aria 导出的歌单 JSON 内容..."
                                on_input=Callback::new(move |v| import_json_text.set(v))
                            />
                        </Row>

                        <div class="c-dialog__actions">
                            <Button
                                label="取消"
                                variant=ButtonVariant::Plain
                                on_click=Callback::new(move |_| close())
                            />
                            <Button
                                label="立即导入"
                                icon=IconName::UPLOAD
                                variant=ButtonVariant::Primary
                                disabled=Signal::derive(move || busy.get())
                                on_click=Callback::new(move |_| {
                                    if busy.get_untracked() {
                                        return;
                                    }
                                    let raw = import_json_text.get_untracked();
                                    match parse_imported_playlist_json(&raw) {
                                        Ok((parsed_name, desc, cover, tracks)) => {
                                            let custom = import_name.get_untracked().trim().to_string();
                                            let final_name = if custom.is_empty() {
                                                parsed_name
                                            } else {
                                                custom
                                            };
                                            busy.set(true);
                                            spawn_local(async move {
                                                match tauri_bridge::library_create_playlist_with_meta(
                                                    &final_name,
                                                    Some(&desc),
                                                    cover.as_deref(),
                                                    false,
                                                    Some(&tracks),
                                                )
                                                .await
                                                {
                                                    Ok(pl) => {
                                                        let count = pl.tracks.len();
                                                        let added_tracks = pl.tracks.clone();
                                                        state.selected_playlist_id.set(Some(pl.id.clone()));
                                                        state.playlists.update(|all| all.push(pl));
                                                        state.cache_library_tracks_in_background(added_tracks);
                                                        busy.set(false);
                                                        state.playlist_modal.set(None);
                                                        toast_with(
                                                            format!("已导入歌单「{final_name}」（共 {count} 首曲目）"),
                                                            Tone::Success,
                                                            None,
                                                        );
                                                    }
                                                    Err(e) => {
                                                        busy.set(false);
                                                        toast_with(format!("导入失败：{e}"), Tone::Danger, None);
                                                    }
                                                }
                                            });
                                        }
                                        Err(e) => {
                                            toast_with(e, Tone::Danger, None);
                                        }
                                    }
                                })
                            />
                        </div>
                    </Stack>
                </Show>
            </Stack>
        </Dialog>
    }
}

#[component]
pub fn PlaylistsPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let ctx_menu = ContextMenuController::use_controller();
    let selection = BatchSelection::new();
    let picker_tracks = RwSignal::new(Option::<Vec<Track>>::None);

    // 视图模式："split"（左侧歌单导航栏 + 右侧详情）与 "grid"（顶部歌单封面卡片墙 + 下方详情）
    let view_mode = RwSignal::new("split".to_string());
    // 歌单列表搜索过滤词
    let playlist_filter = RwSignal::new(String::new());
    // 当前歌单内曲目搜索词与音源筛选
    let track_query = RwSignal::new(String::new());
    let track_source_filter = RwSignal::new("all".to_string());
    let page = RwSignal::new(1u32);
    let page_size = Signal::derive(move || state.settings.get().effective_page_size());
    // 歌单标题行内快速重命名状态
    let inline_rename_id = RwSignal::new(Option::<String>::None);
    let inline_rename_val = RwSignal::new(String::new());

    let selected_playlist = Signal::derive(move || {
        let pls = state.playlists.get();
        let target = state.selected_playlist_id.get();
        match target {
            Some(id) => pls
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .or_else(|| pls.into_iter().next()),
            None => pls.into_iter().next(),
        }
    });

    let current_playlist_id = Signal::derive(move || selected_playlist.get().map(|p| p.id));

    let raw_tracks = Signal::derive(move || {
        selected_playlist
            .get()
            .map(|p| p.tracks)
            .unwrap_or_default()
    });

    // 当前歌单包含的音源平台统计
    let source_counts = Signal::derive(move || {
        let tracks = raw_tracks.get();
        let mut counts: Vec<(String, usize)> = Vec::new();
        for t in &tracks {
            if let Some(entry) = counts.iter_mut().find(|(s, _)| s == &t.source) {
                entry.1 += 1;
            } else {
                counts.push((t.source.clone(), 1));
            }
        }
        counts
    });

    // 经过歌单内搜索（含右上角当前页搜索） + 音源筛选后的曲目列表
    let filtered_tracks = Signal::derive(move || {
        let tracks = raw_tracks.get();
        let q = track_query.get().trim().to_lowercase();
        let top_q = state.page_search_query.get().trim().to_lowercase();
        let src_f = track_source_filter.get();
        tracks
            .into_iter()
            .filter(|t| {
                if src_f != "all" && t.source != src_f {
                    return false;
                }
                let match_term = |term: &str| {
                    term.is_empty()
                        || t.name.to_lowercase().contains(term)
                        || t.artist.to_lowercase().contains(term)
                        || t.album.to_lowercase().contains(term)
                        || source_label(&t.source).to_lowercase().contains(term)
                };
                match_term(&q) && match_term(&top_q)
            })
            .collect::<Vec<_>>()
    });

    Effect::new(move |_| {
        let _ = current_playlist_id.get();
        let _ = track_query.get();
        let _ = state.page_search_query.get();
        let _ = track_source_filter.get();
        page.set(1);
    });

    Effect::new(move |_| {
        let valid: HashSet<String> = filtered_tracks
            .with(|list| list.iter().map(|t| t.key()).collect());
        selection.prune(&valid);
    });

    let total_items = Signal::derive(move || filtered_tracks.with(|l| l.len()));

    let items = Signal::derive(move || {
        let ps = page_size.get();
        let cur_p = page.get();
        filtered_tracks.with(|list| {
            let (start, end, _, _) = page_bounds(list.len(), cur_p, ps);
            if start >= end {
                Vec::new()
            } else {
                state.to_track_items_offset(&list[start..end], start)
            }
        })
    });

    let select_playlist = move |pid: String| {
        if state.selected_playlist_id.get_untracked().as_deref() != Some(pid.as_str()) {
            state.select_playlist_in_history(pid);
            selection.clear();
            track_query.set(String::new());
            track_source_filter.set("all".to_string());
            page.set(1);
            inline_rename_id.set(None);
        }
    };

    // 判断某个歌单是否包含当前正在播放的曲目
    let is_playlist_playing = move |pl: &UserPlaylist| -> bool {
        if !state.playing.get() {
            return false;
        }
        let Some(cur) = state.current_track.get() else {
            return false;
        };
        pl.tracks
            .iter()
            .any(|t| t.id == cur.id && t.source == cur.source)
    };

    // 渲染歌单详情面板（Hero + 曲目管理工具栏 + TrackList）
    let render_playlist_detail = move || {
        let Some(pl) = selected_playlist.get() else {
            return view! {
                <Card>
                    <Pad>
                        <Empty
                            icon=IconName::ALBUM
                            title="未选择歌单"
                            desc="请从左侧选择或新建一个自建歌单"
                        />
                    </Pad>
                </Card>
            }
            .into_any();
        };

        let pid = pl.id.clone();
        let pid_ctx = pl.id.clone();
        let pid_inline = pl.id.clone();
        let pid_inline_save = pl.id.clone();
        let pid_inline_enter = pl.id.clone();
        let pid_pin = pl.id.clone();
        let pid_dedup = pl.id.clone();
        let pid_menu = pl.id.clone();
        let pid_sort = pl.id.clone();
        let pid_import_fav = pl.id.clone();

        let pl_for_edit = pl.clone();
        let pl_for_edit_desc = pl.clone();
        let pl_for_cover = pl.clone();
        let pl_for_playing = pl.clone();

        let tracks_play_hero = pl.tracks.clone();
        let tracks_play_cover = pl.tracks.clone();
        let tracks_shuffle = pl.tracks.clone();
        let is_empty = pl.tracks.is_empty();
        let total_tracks_len = pl.tracks.len();
        let total_dur = format_total_duration_cn(pl.total_duration_ms());
        let created_date = format_epoch_date(pl.created_at);
        let dup_count = pl.duplicate_count();
        let menu_items = build_playlist_items(state, &pl.id);

        view! {
            <div class="aria-pl-detail">
                <div class="aria-hero aria-pl-hero">
                    <PlaylistCover
                        playlist=pl_for_cover
                        size=CoverArtSize::Lg
                        playing=Signal::derive(move || is_playlist_playing(&pl_for_playing))
                        on_play=Callback::new(move |_| {
                            if !tracks_play_cover.is_empty() {
                                state.play_tracks(tracks_play_cover.clone(), 0);
                            }
                        })
                    />

                    <div class="aria-hero__body">
                        <div class="aria-chips">
                            <span class="aria-hero__eyebrow">"CUSTOM PLAYLIST · 自建歌单"</span>
                            {pl.pinned.then(|| view! {
                                <Badge label="已置顶" variant=BadgeVariant::Accent />
                            })}
                            {(!created_date.is_empty()).then(|| view! {
                                <span class="aria-muted">{format!("创建于 {created_date}")}</span>
                            })}
                        </div>

                        {move || {
                            if inline_rename_id.get().as_deref() == Some(pid_inline.as_str()) {
                                let pid_save = pid_inline_save.clone();
                                let pid_enter = pid_inline_enter.clone();
                                let commit_rename = move |target_id: String| {
                                    let new_n = inline_rename_val.get_untracked().trim().to_string();
                                    if new_n.is_empty() {
                                        toast_with("歌单名称不能为空", Tone::Warning, None);
                                        return;
                                    }
                                    inline_rename_id.set(None);
                                    spawn_local(async move {
                                        match tauri_bridge::library_rename_playlist(&target_id, &new_n).await {
                                            Ok(updated) => {
                                                state.playlists.update(|all| {
                                                    if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                        *slot = updated;
                                                    }
                                                });
                                                toast_with(format!("已重命名为「{new_n}」"), Tone::Success, None);
                                            }
                                            Err(e) => {
                                                toast_with(format!("重命名失败：{e}"), Tone::Danger, None);
                                            }
                                        }
                                    });
                                };
                                let commit_enter = commit_rename.clone();
                                view! {
                                    <div class="aria-pl-hero__rename-row">
                                        <Field
                                            value=inline_rename_val
                                            placeholder="输入新歌单名称..."
                                            on_input=Callback::new(move |v| inline_rename_val.set(v))
                                            on_enter=Callback::new(move |_| commit_enter(pid_enter.clone()))
                                        />
                                        <Button
                                            label="保存"
                                            icon=IconName::CHECK
                                            size=Size::Sm
                                            variant=ButtonVariant::Primary
                                            on_click=Callback::new(move |_| commit_rename(pid_save.clone()))
                                        />
                                        <Button
                                            label="取消"
                                            icon=IconName::X
                                            size=Size::Sm
                                            variant=ButtonVariant::Plain
                                            on_click=Callback::new(move |_| inline_rename_id.set(None))
                                        />
                                    </div>
                                }
                                .into_any()
                            } else {
                                let name_display = pl.name.clone();
                                let name_for_start = pl.name.clone();
                                let id_for_start = pid_inline.clone();
                                let id_for_pin = pid_pin.clone();
                                let is_pinned = pl.pinned;
                                view! {
                                    <div class="aria-pl-hero__title-row">
                                        <h1
                                            class="aria-hero__title"
                                            title="双击或点击右侧铅笔图标重命名"
                                            on:dblclick={
                                                let name_for_start = name_for_start.clone();
                                                let id_for_start = id_for_start.clone();
                                                move |_| {
                                                    inline_rename_val.set(name_for_start.clone());
                                                    inline_rename_id.set(Some(id_for_start.clone()));
                                                }
                                            }
                                        >
                                            {name_display}
                                        </h1>
                                        <IconButton
                                            icon=IconName::SQUARE_PEN
                                            label="重命名歌单"
                                            size=Size::Sm
                                            on_click=Callback::new(move |_| {
                                                inline_rename_val.set(name_for_start.clone());
                                                inline_rename_id.set(Some(id_for_start.clone()));
                                            })
                                        />
                                        <IconButton
                                            icon=IconName::PIN
                                            label=if is_pinned { "取消置顶" } else { "置顶歌单" }
                                            size=Size::Sm
                                            active=is_pinned
                                            toggle=true
                                            on_click=Callback::new(move |_| {
                                                state.toggle_pin_playlist(id_for_pin.clone());
                                            })
                                        />
                                    </div>
                                }
                                .into_any()
                            }
                        }}

                        <div
                            class="aria-pl-hero__desc"
                            role="button"
                            tabindex="0"
                            title="点击编辑歌单简介与封面"
                            on:click=move |_| {
                                state.playlist_modal.set(Some(PlaylistModalRequest::Edit(pl_for_edit_desc.clone())));
                            }
                        >
                            {if pl.description.trim().is_empty() {
                                view! {
                                    <span class="aria-pl-hero__desc-placeholder">
                                        <Icon name=IconName::SQUARE_PEN size=12 />
                                        <span>"点击添加歌单简介、风格标签或自定义封面…"</span>
                                    </span>
                                }.into_any()
                            } else {
                                view! {
                                    <span>{pl.description.clone()}</span>
                                }.into_any()
                            }}
                        </div>

                        <div class="aria-chips">
                            <Badge
                                label=format!("{total_tracks_len} 首曲目")
                                variant=BadgeVariant::Accent
                            />
                            <Badge
                                label=format!("总时长 {total_dur}")
                                variant=BadgeVariant::Neutral
                            />
                            {move || {
                                source_counts
                                    .get()
                                    .into_iter()
                                    .map(|(src, cnt)| {
                                        view! {
                                            <Badge
                                                label=format!("{} {}", source_label(&src), cnt)
                                                variant=BadgeVariant::Neutral
                                            />
                                        }
                                    })
                                    .collect_view()
                            }}
                            {(dup_count > 0).then(|| {
                                let pid_dedup = pid_dedup.clone();
                                view! {
                                    <Chip
                                        label=format!("发现 {dup_count} 首重复 · 点击清理")
                                        icon=IconName::SPARKLES
                                        size=Size::Sm
                                        selected=true
                                        on_click=Callback::new(move |_| {
                                            state.dedup_playlist(pid_dedup.clone());
                                        })
                                    />
                                }
                            })}
                        </div>
                    </div>

                    <div class="aria-pl-hero__actions">
                        <Button
                            label="播放全部"
                            icon=IconName::PLAY
                            variant=ButtonVariant::Primary
                            disabled=is_empty
                            on_click=Callback::new(move |_| {
                                state.play_tracks(tracks_play_hero.clone(), 0);
                            })
                        />
                        <Button
                            label="随机播放"
                            icon=IconName::SHUFFLE
                            variant=ButtonVariant::Tonal
                            disabled=is_empty
                            on_click=Callback::new(move |_| {
                                state.play_tracks_shuffled(tracks_shuffle.clone());
                            })
                        />
                        <Button
                            label="编辑信息"
                            icon=IconName::SQUARE_PEN
                            variant=ButtonVariant::Secondary
                            on_click=Callback::new(move |_| {
                                state.playlist_modal.set(Some(PlaylistModalRequest::Edit(pl_for_edit.clone())));
                            })
                        />
                        <MenuButton
                            label="更多"
                            icon=IconName::MORE
                            items=menu_items
                            class="c-btn--secondary"
                            on_select=Callback::new(move |action: String| {
                                run_playlist_menu_action(state, &pid_menu, &action);
                            })
                        />
                    </div>
                </div>

                <Card>
                    <Pad>
                        <Stack>
                            {(!is_empty).then(|| {
                                let pid_sort = pid_sort.clone();
                                view! {
                                    <Cluster between=true>
                                        <div class="aria-chips">
                                            <SearchField
                                                value=Signal::derive(move || track_query.get())
                                                placeholder="搜索歌单内歌曲 / 歌手 / 专辑..."
                                                width=220
                                                on_input=Callback::new(move |v| track_query.set(v))
                                            />
                                            {move || {
                                                let counts = source_counts.get();
                                                (counts.len() > 1).then(|| {
                                                    let cur_f = track_source_filter.get();
                                                    view! {
                                                        <div class="aria-chips">
                                                            <Chip
                                                                label="全部音源"
                                                                size=Size::Sm
                                                                selected=cur_f == "all"
                                                                on_click=Callback::new(move |_| track_source_filter.set("all".into()))
                                                            />
                                                            {counts.into_iter().map(|(src, cnt)| {
                                                                let src_val = src.clone();
                                                                let is_sel = cur_f == src;
                                                                view! {
                                                                    <Chip
                                                                        label=format!("{} ({})", source_label(&src), cnt)
                                                                        size=Size::Sm
                                                                        selected=is_sel
                                                                        on_click=Callback::new(move |_| {
                                                                            track_source_filter.set(src_val.clone());
                                                                        })
                                                                    />
                                                                }
                                                            }).collect_view()}
                                                        </div>
                                                    }
                                                })
                                            }}
                                        </div>

                                        <Cluster>
                                            <Select
                                                options=vec![
                                                    SelectOption::new("", "曲目排序…"),
                                                    SelectOption::new("name:asc", "按歌名 (A → Z)"),
                                                    SelectOption::new("name:desc", "按歌名 (Z → A)"),
                                                    SelectOption::new("artist:asc", "按歌手名"),
                                                    SelectOption::new("album:asc", "按专辑名"),
                                                    SelectOption::new("duration:asc", "按时长 (短 → 长)"),
                                                    SelectOption::new("duration:desc", "按时长 (长 → 短)"),
                                                    SelectOption::new("source:asc", "按音源平台"),
                                                    SelectOption::new("reverse", "倒序排列"),
                                                ]
                                                value=Signal::derive(|| String::new())
                                                width=148
                                                label="曲目排序"
                                                on_change=Callback::new(move |val: String| {
                                                    if val.is_empty() {
                                                        return;
                                                    }
                                                    let pid = pid_sort.clone();
                                                    match val.as_str() {
                                                        "name:asc" => state.sort_playlist(pid, "name".into(), false, "按歌名 (A → Z) 排序".into()),
                                                        "name:desc" => state.sort_playlist(pid, "name".into(), true, "按歌名 (Z → A) 排序".into()),
                                                        "artist:asc" => state.sort_playlist(pid, "artist".into(), false, "按歌手名排序".into()),
                                                        "album:asc" => state.sort_playlist(pid, "album".into(), false, "按专辑名排序".into()),
                                                        "duration:asc" => state.sort_playlist(pid, "duration".into(), false, "按时长从短到长排序".into()),
                                                        "duration:desc" => state.sort_playlist(pid, "duration".into(), true, "按时长从长到短排序".into()),
                                                        "source:asc" => state.sort_playlist(pid, "source".into(), false, "按音源平台归类".into()),
                                                        "reverse" => state.sort_playlist(pid, "reverse".into(), false, "倒序排列".into()),
                                                        _ => {}
                                                    }
                                                })
                                            />
                                            {move || {
                                                let is_multi = selection.active.get();
                                                view! {
                                                    <Button
                                                        label=if is_multi { "完成多选" } else { "批量管理" }
                                                        icon=if is_multi { IconName::CHECK } else { IconName::SQUARE_CHECK }
                                                        variant=if is_multi { ButtonVariant::Tonal } else { ButtonVariant::Secondary }
                                                        size=Size::Sm
                                                        on_click=Callback::new(move |_| selection.toggle_mode())
                                                    />
                                                }
                                            }}
                                        </Cluster>
                                    </Cluster>
                                }
                            })}

                            <Show when=move || selection.active.get()>
                                <BatchToolbar
                                    selection=selection
                                    tracks=filtered_tracks
                                    picker_tracks=picker_tracks
                                    show_like=true
                                    remove_playlist_id=MaybeProp::derive(move || current_playlist_id.get())
                                />
                            </Show>

                            {if is_empty {
                                let fav_tracks = state.favorites.get_untracked();
                                let has_favs = !fav_tracks.is_empty();
                                let pid_import = pid_import_fav.clone();
                                view! {
                                    <div class="aria-pl-empty-tracks">
                                        <Empty
                                            icon=media_icons::LIST_MUSIC
                                            title="这张歌单还是空的"
                                            desc="去搜索喜欢的音乐，或者从现有收藏一键导入曲目"
                                        />
                                        <Cluster>
                                            <Button
                                                label="去聚合搜索添加"
                                                icon=IconName::SEARCH
                                                variant=ButtonVariant::Primary
                                                size=Size::Sm
                                                on_click=Callback::new(move |_| {
                                                    state.navigate_to(AppPage::Search);
                                                })
                                            />
                                            <Button
                                                label="浏览发现热门音乐"
                                                icon=IconName::COMPASS
                                                variant=ButtonVariant::Secondary
                                                size=Size::Sm
                                                on_click=Callback::new(move |_| {
                                                    state.navigate_to(AppPage::Discover);
                                                })
                                            />
                                            {has_favs.then(|| {
                                                let favs = fav_tracks.clone();
                                                let pid_import = pid_import.clone();
                                                view! {
                                                    <Button
                                                        label=format!("从「我喜欢的音乐」导入 ({} 首)", favs.len())
                                                        icon=IconName::HEART
                                                        variant=ButtonVariant::Tonal
                                                        size=Size::Sm
                                                        on_click=Callback::new(move |_| {
                                                            let pid = pid_import.clone();
                                                            let list = favs.clone();
                                                            let cnt = list.len();
                                                            spawn_local(async move {
                                                                if let Ok(updated) = tauri_bridge::library_add_tracks_to_playlist(&pid, &list).await {
                                                                    state.playlists.update(|all| {
                                                                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                                                                            *slot = updated;
                                                                        }
                                                                    });
                                                                    state.cache_library_tracks_in_background(list);
                                                                    toast_with(format!("已导入 {cnt} 首喜欢的音乐"), Tone::Success, None);
                                                                }
                                                            });
                                                        })
                                                    />
                                                }
                                            })}
                                        </Cluster>
                                    </div>
                                }
                                .into_any()
                            } else {
                                view! {
                                    <TrackList
                                        items=items
                                        active_id=MaybeProp::derive(move || state.current_track.get().map(|t| t.key()))
                                        is_playing=Signal::derive(move || state.playing.get())
                                        selectable=Signal::derive(move || selection.active.get())
                                        selected_ids=Signal::derive(move || selection.selected.get())
                                        on_toggle_select=Callback::new(move |(key, shift): (String, bool)| {
                                            let ordered: Vec<String> = filtered_tracks.with_untracked(|list| {
                                                list.iter().map(|t| t.key()).collect()
                                            });
                                            selection.toggle_key(&key, shift, &ordered);
                                        })
                                        on_play=Callback::new(move |key: String| {
                                            let list = filtered_tracks.get_untracked();
                                            if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                state.play_tracks(list, idx);
                                            }
                                        })
                                        on_like=Callback::new(move |key: String| {
                                            if let Some(t) = filtered_tracks.with_untracked(|list| list.iter().find(|x| x.key() == key).cloned()) {
                                                state.toggle_favorite(t);
                                            }
                                        })
                                        on_add_queue=Callback::new(move |key: String| {
                                            if let Some(t) = filtered_tracks.with_untracked(|list| list.iter().find(|x| x.key() == key).cloned()) {
                                                state.add_to_queue(t);
                                            }
                                        })
                                        on_more=Callback::new(move |key: String| {
                                            let _ = &pid;
                                            if let Some(t) = filtered_tracks.with_untracked(|list| list.iter().find(|x| x.key() == key).cloned()) {
                                                state.playlist_picker_track.set(Some(t));
                                            }
                                        })
                                        on_context_menu=Callback::new(move |(key, x, y): (String, f64, f64)| {
                                            let list = filtered_tracks.get_untracked();
                                            if let Some(idx) = list.iter().position(|t| t.key() == key) {
                                                let track = list[idx].clone();
                                                ctx_menu.open_track(track, x, y, Some((list, idx)), None, Some(pid_ctx.clone()));
                                            }
                                        })
                                        empty_text="没有匹配当前筛选条件的曲目"
                                    />
                                    <ListPaginationBar
                                        page=page
                                        total_items=total_items
                                        page_size=page_size
                                        scroll_top=true
                                    />
                                }
                                .into_any()
                            }}
                        </Stack>
                    </Pad>
                </Card>
            </div>
        }
        .into_any()
    };

    view! {
        <Pad>
            <Stack>
                // 顶部总览与操作栏
                <Cluster between=true>
                    <div class="aria-chips">
                        <SectionTitle>"自建歌单"</SectionTitle>
                        {move || {
                            let pls = state.playlists.get();
                            let total_songs: usize = pls.iter().map(|p| p.tracks.len()).sum();
                            view! {
                                <Badge
                                    label=format!("{} 个歌单 · 共 {} 首", pls.len(), total_songs)
                                    variant=BadgeVariant::Neutral
                                />
                            }
                        }}
                    </div>

                    <Cluster>
                        <Segmented
                            options=vec![
                                SegmentedOption::new("split", "分栏视图").icon(IconName::COLUMNS_2),
                                SegmentedOption::new("grid", "卡片画廊").icon(IconName::LAYOUT_GRID),
                            ]
                            value=Signal::derive(move || view_mode.get())
                            label="歌单视图模式"
                            on_change=Callback::new(move |m| view_mode.set(m))
                        />
                        <Button
                            label="导入歌单"
                            icon=IconName::UPLOAD
                            variant=ButtonVariant::Secondary
                            on_click=Callback::new(move |_| {
                                state.playlist_modal.set(Some(PlaylistModalRequest::Import));
                            })
                        />
                        <Button
                            label="新建歌单"
                            icon=IconName::PLUS
                            variant=ButtonVariant::Primary
                            on_click=Callback::new(move |_| {
                                state.playlist_modal.set(Some(PlaylistModalRequest::Create));
                            })
                        />
                    </Cluster>
                </Cluster>

                {move || {
                    let all_pls = state.playlists.get();
                    if all_pls.is_empty() {
                        return view! {
                            <Card>
                                <Pad>
                                    <div class="aria-pl-empty-tracks">
                                        <Empty
                                            icon=IconName::ALBUM
                                            title="还没有自建歌单"
                                            desc="创建你的第一张歌单，自由编排跨平台曲目、设置封面与心情简介"
                                        />
                                        <Cluster>
                                            <Button
                                                label="创建第一个歌单"
                                                icon=IconName::PLUS
                                                variant=ButtonVariant::Primary
                                                on_click=Callback::new(move |_| {
                                                    state.playlist_modal.set(Some(PlaylistModalRequest::Create));
                                                })
                                            />
                                            <Button
                                                label="导入已有歌单"
                                                icon=IconName::UPLOAD
                                                variant=ButtonVariant::Secondary
                                                on_click=Callback::new(move |_| {
                                                    state.playlist_modal.set(Some(PlaylistModalRequest::Import));
                                                })
                                            />
                                        </Cluster>
                                    </div>
                                </Pad>
                            </Card>
                        }
                        .into_any();
                    }

                    let filter_q = playlist_filter.get().trim().to_lowercase();
                    let visible_pls: Vec<UserPlaylist> = all_pls
                        .into_iter()
                        .filter(|p| {
                            if filter_q.is_empty() {
                                true
                            } else {
                                p.name.to_lowercase().contains(&filter_q)
                                    || p.description.to_lowercase().contains(&filter_q)
                            }
                        })
                        .collect();

                    let current_id = selected_playlist
                        .get()
                        .map(|p| p.id)
                        .unwrap_or_default();

                    if view_mode.get() == "grid" {
                        // 卡片画廊模式：上方展示大封面歌单卡片墙，下方展示当前选中歌单详情
                        view! {
                            <Stack>
                                <div class="aria-media-grid">
                                    {visible_pls.into_iter().map(|pl| {
                                        let pid_click = pl.id.clone();
                                        let pid_key = pl.id.clone();
                                        let pid_ctx = pl.id.clone();
                                        let pid_more = pl.id.clone();
                                        let pid_play = pl.id.clone();
                                        let tracks_play = pl.tracks.clone();
                                        let is_sel = pl.id == current_id;
                                        let pl_for_cover = pl.clone();
                                        let pl_for_playing = pl.clone();
                                        let dur_str = format_total_duration_cn(pl.total_duration_ms());
                                        view! {
                                            <div
                                                role="button"
                                                tabindex="0"
                                                class="aria-playlist-card aria-pl-grid-card"
                                                data-selected=is_sel.then_some("1")
                                                on:click=move |_| select_playlist(pid_click.clone())
                                                on:keydown=move |ev: web_sys::KeyboardEvent| {
                                                    if ev.key() == "Enter" || ev.key() == " " {
                                                        ev.prevent_default();
                                                        select_playlist(pid_key.clone());
                                                    }
                                                }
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
                                                <div class="aria-pl-grid-card__cover-wrap">
                                                    <PlaylistCover
                                                        playlist=pl_for_cover
                                                        size=CoverArtSize::Lg
                                                        playing=Signal::derive(move || is_playlist_playing(&pl_for_playing))
                                                        on_play=Callback::new(move |_| {
                                                            select_playlist(pid_play.clone());
                                                            if !tracks_play.is_empty() {
                                                                state.play_tracks(tracks_play.clone(), 0);
                                                            }
                                                        })
                                                    />
                                                    {pl.pinned.then(|| view! {
                                                        <span class="aria-pl-grid-card__pin" title="已置顶">
                                                            <Icon name=IconName::PIN size=12 />
                                                        </span>
                                                    })}
                                                </div>
                                                <div class="aria-pl-grid-card__head">
                                                    <div class="aria-playlist-card__name">{pl.name.clone()}</div>
                                                    <button
                                                        type="button"
                                                        class="c-iconbtn aria-pl-nav-item__more"
                                                        aria-label="歌单操作菜单"
                                                        title="更多操作"
                                                        on:click=move |ev: web_sys::MouseEvent| {
                                                            ev.stop_propagation();
                                                            ctx_menu.open_playlist(
                                                                pid_more.clone(),
                                                                ev.client_x() as f64,
                                                                ev.client_y() as f64,
                                                            );
                                                        }
                                                    >
                                                        <Icon name=IconName::MORE size=14 />
                                                    </button>
                                                </div>
                                                <div class="aria-playlist-card__meta">
                                                    {format!("{} 首 · {}", pl.tracks.len(), dur_str)}
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}

                                    // 卡片墙末尾的「新建歌单」占格卡片
                                    <button
                                        type="button"
                                        class="aria-playlist-card aria-pl-grid-card aria-pl-grid-card--add"
                                        on:click=move |_| {
                                            state.playlist_modal.set(Some(PlaylistModalRequest::Create));
                                        }
                                    >
                                        <div class="aria-pl-grid-card__add-box">
                                            <Icon name=IconName::PLUS size=28 />
                                        </div>
                                        <div class="aria-playlist-card__name">"新建自建歌单"</div>
                                        <div class="aria-playlist-card__meta">"自定义封面与简介"</div>
                                    </button>
                                </div>

                                {render_playlist_detail()}
                            </Stack>
                        }
                        .into_any()
                    } else {
                        // 分栏视图（Master-Detail）：左侧歌单列表导航卡 + 右侧选中歌单完整详情
                        view! {
                            <div class="aria-pl-workspace">
                                <aside class="aria-pl-sidebar">
                                    <Card>
                                        <Pad>
                                            <Stack>
                                                <SearchField
                                                    value=Signal::derive(move || playlist_filter.get())
                                                    placeholder="筛选歌单..."
                                                    on_input=Callback::new(move |v| playlist_filter.set(v))
                                                />

                                                <div class="aria-pl-nav-list" role="listbox" aria-label="自建歌单列表">
                                                    {if visible_pls.is_empty() {
                                                        view! {
                                                            <div class="aria-muted" style="padding: var(--s-4) 0; text-align: center;">
                                                                "没有匹配的歌单"
                                                            </div>
                                                        }.into_any()
                                                    } else {
                                                        visible_pls.into_iter().map(|pl| {
                                                            let pid_click = pl.id.clone();
                                                            let pid_key = pl.id.clone();
                                                            let pid_ctx = pl.id.clone();
                                                            let pid_edit = pl.clone();
                                                            let pid_more = pl.id.clone();
                                                            let pid_play = pl.id.clone();
                                                            let tracks_play = pl.tracks.clone();
                                                            let is_sel = pl.id == current_id;
                                                            let pl_for_cover = pl.clone();
                                                            let pl_for_playing = pl.clone();
                                                            let meta_line = if pl.tracks.is_empty() && !pl.description.trim().is_empty() {
                                                                format!("0 首 · {}", pl.description.trim())
                                                            } else {
                                                                format!(
                                                                    "{} 首 · {}",
                                                                    pl.tracks.len(),
                                                                    format_total_duration_cn(pl.total_duration_ms())
                                                                )
                                                            };

                                                            view! {
                                                                <div
                                                                    role="option"
                                                                    tabindex="0"
                                                                    aria-selected=is_sel.to_string()
                                                                    class="aria-pl-nav-item"
                                                                    data-selected=is_sel.then_some("1")
                                                                    on:click=move |_| select_playlist(pid_click.clone())
                                                                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                                                                        if ev.key() == "Enter" || ev.key() == " " {
                                                                            ev.prevent_default();
                                                                            select_playlist(pid_key.clone());
                                                                        }
                                                                    }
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
                                                                    <PlaylistCover
                                                                        playlist=pl_for_cover
                                                                        size=CoverArtSize::Sm
                                                                        playing=Signal::derive(move || is_playlist_playing(&pl_for_playing))
                                                                        on_play=Callback::new(move |_| {
                                                                            select_playlist(pid_play.clone());
                                                                            if !tracks_play.is_empty() {
                                                                                state.play_tracks(tracks_play.clone(), 0);
                                                                            }
                                                                        })
                                                                    />
                                                                    <div class="aria-pl-nav-item__body">
                                                                        <div class="aria-pl-nav-item__title-row">
                                                                            <span class="aria-pl-nav-item__name">{pl.name.clone()}</span>
                                                                            {pl.pinned.then(|| view! {
                                                                                <span class="aria-pl-nav-item__pin" title="已置顶">
                                                                                    <Icon name=IconName::PIN size=12 />
                                                                                </span>
                                                                            })}
                                                                        </div>
                                                                        <div class="aria-pl-nav-item__meta">{meta_line}</div>
                                                                    </div>
                                                                    <div class="aria-pl-nav-item__actions">
                                                                        <button
                                                                            type="button"
                                                                            class="c-iconbtn aria-pl-nav-item__btn"
                                                                            aria-label="编辑歌单"
                                                                            title="重命名 / 编辑信息"
                                                                            on:click=move |ev: web_sys::MouseEvent| {
                                                                                ev.stop_propagation();
                                                                                state.playlist_modal.set(Some(PlaylistModalRequest::Edit(pid_edit.clone())));
                                                                            }
                                                                        >
                                                                            <Icon name=IconName::SQUARE_PEN size=13 />
                                                                        </button>
                                                                        <button
                                                                            type="button"
                                                                            class="c-iconbtn aria-pl-nav-item__btn"
                                                                            aria-label="更多操作"
                                                                            title="更多操作（右键亦可打开）"
                                                                            on:click=move |ev: web_sys::MouseEvent| {
                                                                                ev.stop_propagation();
                                                                                ctx_menu.open_playlist(
                                                                                    pid_more.clone(),
                                                                                    ev.client_x() as f64,
                                                                                    ev.client_y() as f64,
                                                                                );
                                                                            }
                                                                        >
                                                                            <Icon name=IconName::MORE size=14 />
                                                                        </button>
                                                                    </div>
                                                                </div>
                                                            }
                                                        }).collect_view().into_any()
                                                    }}
                                                </div>
                                            </Stack>
                                        </Pad>
                                    </Card>
                                </aside>

                                {render_playlist_detail()}
                            </div>
                        }
                        .into_any()
                    }
                }}

                <BatchPlaylistPickerDialog
                    tracks=picker_tracks
                    exclude_playlist_id=MaybeProp::derive(move || current_playlist_id.get())
                />
                <PlaylistModalsHost />
            </Stack>
        </Pad>
    }
}
