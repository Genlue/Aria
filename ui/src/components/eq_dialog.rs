use glass_design::prelude::*;
use leptos::prelude::*;

use crate::state::PlayerState;

const EQ_LABELS: [&str; 10] = [
    "32Hz", "64Hz", "125Hz", "250Hz", "500Hz", "1kHz", "2kHz", "4kHz", "8kHz", "16kHz",
];

#[component]
pub fn EqDialog() -> impl IntoView {
    let state = PlayerState::use_state();

    let presets = vec![
        SelectOption::new("flat", "原声 (Flat)"),
        SelectOption::new("pop", "流行 (Pop)"),
        SelectOption::new("rock", "摇滚 (Rock)"),
        SelectOption::new("jazz", "爵士 (Jazz)"),
        SelectOption::new("classical", "古典 (Classical)"),
        SelectOption::new("bass", "重低音 (Bass Boost)"),
        SelectOption::new("vocal", "人声增强 (Vocal)"),
        SelectOption::new("electronic", "电子 (Electronic)"),
    ];

    view! {
        <Dialog
            open=Signal::derive(move || state.eq_open.get())
            title="10 段均衡器"
            description="Web Audio BiquadFilter 实时音频均衡器 (-12dB 至 +12dB)"
            width=560
            dismissible=true
            on_close=Callback::new(move |_| state.eq_open.set(false))
        >
            <Stack>
                <Cluster between=true>
                    <Select
                        options=presets
                        value=Signal::derive(move || state.eq_preset.get())
                        label="预设"
                        width=200
                        on_change=Callback::new(move |p: String| state.apply_eq_preset(&p))
                    />
                    <Button
                        label="重置归零"
                        variant=ButtonVariant::Plain
                        size=Size::Sm
                        on_click=Callback::new(move |_| state.apply_eq_preset("flat"))
                    />
                </Cluster>

                <div class="aira-eq-bands">
                    {(0..10).map(|idx| {
                        let freq = EQ_LABELS[idx];
                        view! {
                            <div class="aira-eq-band">
                                <span class="aira-eq-band__db">
                                    {move || {
                                        let v = state.eq_bands.get()[idx];
                                        if v >= 0.0 { format!("+{v:.0}") } else { format!("{v:.0}") }
                                    }}
                                </span>
                                <input
                                    type="range"
                                    min="-12"
                                    max="12"
                                    step="1"
                                    aria-label=freq
                                    prop:value=move || state.eq_bands.get()[idx].to_string()
                                    on:input=move |ev| {
                                        if let Ok(val) = event_target_value(&ev).parse::<f64>() {
                                            state.set_eq_band(idx, val);
                                        }
                                    }
                                />
                                <span class="aira-eq-band__freq">{freq}</span>
                            </div>
                        }
                    }).collect_view()}
                </div>

                <div class="c-dialog__actions">
                    <Button
                        label="完成"
                        variant=ButtonVariant::Primary
                        on_click=Callback::new(move |_| state.eq_open.set(false))
                    />
                </div>
            </Stack>
        </Dialog>
    }
}
