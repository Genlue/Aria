use glass_design::prelude::*;
use leptos::prelude::*;

use crate::state::{normalize_accent_static, PlayerState, ACCENT_PRESETS};

#[component]
pub fn SettingsPage() -> impl IntoView {
    let state = PlayerState::use_state();
    let dl_dir = RwSignal::new(state.settings.get_untracked().download_dir);

    let quality_opts = vec![
        SelectOption::new("128k", "标准音质 (128 kbps)"),
        SelectOption::new("320k", "高品质 (320 kbps)"),
        SelectOption::new("flac", "无损音质 (FLAC)"),
    ];

    let source_opts = vec![
        SelectOption::new("all", "聚合搜索 (全部平台)"),
        SelectOption::new("wy", "网易云音乐"),
        SelectOption::new("kw", "酷我音乐"),
        SelectOption::new("kg", "酷狗音乐"),
        SelectOption::new("tx", "QQ音乐"),
    ];

    let theme_opts = vec![
        SegmentedOption::new("light", "浅色").icon(IconName::SUN),
        SegmentedOption::new("dark", "深色").icon(IconName::MOON),
        SegmentedOption::new("system", "跟随系统").icon(IconName::MONITOR),
    ];

    let swatches: Vec<SwatchItem> = ACCENT_PRESETS
        .iter()
        .map(|&(label, hex)| SwatchItem::new(hex, label))
        .collect();

    view! {
        <Pad>
            <Stack>
                <SectionTitle>"音频与下载"</SectionTitle>
                <Card>
                    <Row label="首选音质" hint="在线播放与下载默认音质">
                        <Select
                            options=quality_opts
                            value=Signal::derive(move || state.settings.get().quality)
                            label="首选音质"
                            width=210
                            on_change=Callback::new(move |q| {
                                let mut next = state.settings.get_untracked();
                                next.quality = q;
                                state.apply_settings(next);
                                toast("已更新默认音质");
                            })
                        />
                    </Row>
                    <Row label="默认搜索音源" hint="聚合搜索或指定单一平台">
                        <Select
                            options=source_opts
                            value=Signal::derive(move || state.settings.get().default_source)
                            label="默认搜索音源"
                            width=210
                            on_change=Callback::new(move |s| {
                                let mut next = state.settings.get_untracked();
                                next.default_source = s;
                                state.apply_settings(next);
                            })
                        />
                    </Row>
                    <Row label="下载目录" hint="留空使用系统音乐/下载默认目录" wide=true>
                        <Cluster>
                            <Fill>
                                <Field
                                    value=dl_dir
                                    placeholder="默认应用下载目录"
                                    icon=IconName::FOLDER
                                    label="下载目录"
                                    on_input=Callback::new(move |v| dl_dir.set(v))
                                    on_enter=Callback::new(move |v| {
                                        let mut next = state.settings.get_untracked();
                                        next.download_dir = v;
                                        state.apply_settings(next);
                                        toast_with("下载目录已保存", Tone::Success, None);
                                    })
                                />
                            </Fill>
                            <Button
                                label="保存"
                                variant=ButtonVariant::Tonal
                                size=Size::Sm
                                on_click=Callback::new(move |_| {
                                    let mut next = state.settings.get_untracked();
                                    next.download_dir = dl_dir.get_untracked();
                                    state.apply_settings(next);
                                    toast_with("下载目录已保存", Tone::Success, None);
                                })
                            />
                        </Cluster>
                    </Row>
                </Card>

                <SectionTitle>"外观与歌词"</SectionTitle>
                <Card>
                    <Row label="主题外观" hint="自适应 Liquid Glass 折射与调色板">
                        <Segmented
                            options=theme_opts
                            value=Signal::derive(move || state.settings.get().theme_mode)
                            label="主题外观"
                            on_change=Callback::new(move |m| {
                                let mut next = state.settings.get_untracked();
                                next.theme_mode = m;
                                state.apply_settings(next);
                            })
                        />
                    </Row>
                    <Row label="强调色" hint="全局高亮与选中状态主色">
                        <Swatches
                            items=swatches
                            selected=Signal::derive(move || {
                                normalize_accent_static(&state.settings.get().accent_color).to_string()
                            })
                            label="强调色"
                            on_select=Callback::new(move |hex| {
                                let mut next = state.settings.get_untracked();
                                next.accent_color = hex;
                                state.apply_settings(next);
                            })
                        />
                    </Row>
                    <Row label="显示双语歌词翻译" hint="自动匹配并展示外文歌词翻译">
                        <Switch
                            checked=Signal::derive(move || state.settings.get().show_translation)
                            label="显示歌词翻译"
                            on_change=Callback::new(move |v| {
                                let mut next = state.settings.get_untracked();
                                next.show_translation = v;
                                state.apply_settings(next);
                            })
                        />
                    </Row>
                </Card>

                <SectionTitle>"全局快捷键"</SectionTitle>
                <Card>
                    <Row label="播放 / 暂停">
                        <span class="aira-kbd">"Space"</span>
                    </Row>
                    <Row label="快退 / 快进 5 秒">
                        <Cluster>
                            <span class="aira-kbd">"←"</span>
                            <span class="aira-kbd">"→"</span>
                        </Cluster>
                    </Row>
                    <Row label="音量增 / 减 5%">
                        <Cluster>
                            <span class="aira-kbd">"↑"</span>
                            <span class="aira-kbd">"↓"</span>
                        </Cluster>
                    </Row>
                </Card>
            </Stack>
        </Pad>
    }
}
