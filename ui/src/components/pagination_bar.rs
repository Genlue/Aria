use glass_design::prelude::*;
use leptos::prelude::*;

/// 计算分页切片区间，返回 `(start, end, safe_page, total_pages)`。
pub fn page_bounds(total: usize, page: u32, page_size: usize) -> (usize, usize, u32, u32) {
    let ps = page_size.max(1);
    let total_pages = if total == 0 {
        1u32
    } else {
        ((total - 1) / ps + 1) as u32
    };
    let safe_page = page.clamp(1, total_pages);
    let start = ((safe_page - 1) as usize) * ps;
    let end = (start + ps).min(total);
    (start, end, safe_page, total_pages)
}

/// 翻页后将主滚动舞台或当前分栏容器平滑回到顶部。
pub fn scroll_stage_to_top() {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Ok(nodes) = doc.query_selector_all(".l-stage, .l-column__scroll") {
            for i in 0..nodes.length() {
                if let Some(node) = nodes.get(i) {
                    if let Ok(el) = wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(node) {
                        el.set_scroll_top(0);
                    }
                }
            }
        }
    }
}

/// 统一的列表分页底栏（基于 GlassDesign `Pagination`），仅在总条目数超过单页上限时显示。
#[component]
pub fn ListPaginationBar(
    page: RwSignal<u32>,
    total_items: Signal<usize>,
    page_size: Signal<usize>,
    #[prop(optional)] scroll_top: bool,
    #[prop(into, optional)] unit: String,
) -> impl IntoView {
    let unit_text = if unit.is_empty() {
        "首".to_string()
    } else {
        unit
    };

    let total_pages = Signal::derive(move || {
        let total = total_items.get();
        let ps = page_size.get().max(1);
        if total == 0 {
            1u32
        } else {
            ((total - 1) / ps + 1) as u32
        }
    });

    // 总页数缩小时自动回夹当前页码，防止停留在空白页
    Effect::new(move |_| {
        let max_p = total_pages.get();
        if page.get_untracked() > max_p {
            page.set(max_p);
        }
    });

    let safe_page = Signal::derive(move || page.get().clamp(1, total_pages.get()));

    view! {
        <Show when=move || { total_items.get() > page_size.get().max(1) }>
            <div class="aria-pagination-bar">
                <span class="aria-pagination-bar__info">
                    {
                        let unit_text = unit_text.clone();
                        move || {
                            let total = total_items.get();
                            let ps = page_size.get().max(1);
                            let (start, end, _, _) = page_bounds(total, safe_page.get(), ps);
                            format!(
                                "第 {}–{} {unit_text} · 共 {total} {unit_text}（每页 {ps} {unit_text}）",
                                start + 1,
                                end
                            )
                        }
                    }
                </span>
                <div class="aria-pagination-bar__nav">
                    <Pagination
                        page=safe_page
                        total_pages=total_pages
                        on_change=Callback::new(move |p: u32| {
                            page.set(p);
                            if scroll_top {
                                scroll_stage_to_top();
                            }
                        })
                    />
                </div>
            </div>
        </Show>
    }
}
