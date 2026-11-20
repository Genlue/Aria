use glass_design::prelude::*;
use leptos::prelude::*;

use crate::state::PlayerState;
use crate::types::source_label;

#[component]
pub fn NowPlayingView() -> impl IntoView {
    let state = PlayerState::use_state();
    let spinning = RwSignal::new(true);

    let active_idx_prop = MaybeProp::derive(move || state.active_lyric_idx.get());
    let show_trans = Signal::derive(move || state.settings.get().show_translation);

    view! {
        <Show when=move || state.now_playing_open.get()>
            <div class="aira-now-playing" role="region" aria-label="正在播放">
                <Pad>
                    <Cluster between=true>
                        <Cluster>
                            <IconButton
                                icon=IconName::CHEVRON_DOWN
                                label="收起正在播放"
                                variant=IconButtonVariant::Tonal
                                on_click=Callback::new(move |_| state.now_playing_open.set(false))
                            />
                            <span class="aira-muted">"沉浸播放视图"</span>
                        </Cluster>
                        <Cluster>
                            {move || {
                                let is_spin = spinning.get();
                                view! {
                                    <Button
                                        label=if is_spin { "唱片模式" } else { "封面模式" }
                                        icon=media_icons::DISC
                                        variant=if is_spin { ButtonVariant::Tonal } else { ButtonVariant::Plain }
                                        size=Size::Sm
                                        on_click=Callback::new(move |_| spinning.update(|v| *v = !*v))
                                    />
                                }
                            }}
                            {move || {
                                let show_tr = state.settings.get().show_translation;
                                view! {
                                    <Button
                                        label="翻译"
                                        variant=if show_tr { ButtonVariant::Tonal } else { ButtonVariant::Plain }
                                        size=Size::Sm
                                        on_click=Callback::new(move |_| {
                                            let mut next = state.settings.get_untracked();
                                            next.show_translation = !next.show_translation;
                                            state.apply_settings(next);
                                        })
                                    />
                                }
                            }}
                            <Button
                                label="均衡器"
                                icon=IconName::SLIDERS
                                variant=ButtonVariant::Plain
                                size=Size::Sm
                                on_click=Callback::new(move |_| state.eq_open.set(true))
                            />
                        </Cluster>
                    </Cluster>
                </Pad>

                <div class="aira-now-playing__grid">
                    <div class="aira-now-playing__left">
                        {move || {
                            let track = state.current_track.get();
                            let src = track.as_ref().and_then(|t| t.cover_url.clone()).unwrap_or_default();
                            let alt = track.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| "封面".to_string());
                            view! {
                                <CoverArt
                                    src=src
                                    size=CoverArtSize::Hero
                                    alt=alt
                                    spinning=Signal::derive(move || spinning.get() && state.playing.get())
                                    playing=Signal::derive(move || state.playing.get())
                                    on_play=Callback::new(move |_| state.toggle_play())
                                />
                            }
                        }}

                        <div class="aira-now-playing__meta">
                            {move || match state.current_track.get() {
                                Some(t) => view! {
                                    <h2 class="aira-now-playing__title">{t.name.clone()}</h2>
                                    <p class="aira-now-playing__sub">
                                        {format!("{} · {}", t.artist, if t.album.is_empty() { "单曲".to_string() } else { t.album.clone() })}
                                    </p>
                                    <div class="l-row l-row--2" style="justify-content:center;margin-top:var(--s-3)">
                                        <Badge label=source_label(&t.source) variant=BadgeVariant::Accent />
                                        {state.active_quality_label.get().map(|q| view! {
                                            <Badge label=q variant=BadgeVariant::Neutral />
                                        })}
                                    </div>
                                }.into_any(),
                                None => view! {
                                    <h2 class="aira-now-playing__title">"未在播放"</h2>
                                    <p class="aira-now-playing__sub">"从曲库或搜索中选择一首歌曲"</p>
                                }.into_any(),
                            }}
                        </div>

                        <AudioSpectrum
                            bars=Signal::derive(move || state.spectrum.get())
                            active=Signal::derive(move || state.playing.get())
                            size=SpectrumSize::Large
                        />
                    </div>

                    <div class="aira-now-playing__right">
                        <LyricView
                            lines=Signal::derive(move || state.lyrics.get())
                            active_index=active_idx_prop
                            show_translation=show_trans
                            on_seek=Callback::new(move |ms| state.seek_ms(ms))
                            empty_text="暂无歌词或纯音乐"
                        />
                    </div>
                </div>
            </div>
        </Show>
    }
}
