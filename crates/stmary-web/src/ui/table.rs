//! Table — sticky header, row hover, simple pagination (plan §8.2: windowed
//! for 100+ rows — page controls, not virtual scrolling). Rows are serde
//! objects keyed by column ids — the same shape the interop layer emits
//! (`DocEntry.data`), so stage D feeds Firestore docs straight in.

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};

/// Rows per page (tuned for 100+ row lists on 2×-throttled phones).
pub const PAGE_SIZE: usize = 12;

#[derive(Clone)]
pub struct TableColumn {
    pub key: String,
    pub label: String,
}

impl From<(&str, &str)> for TableColumn {
    fn from((key, label): (&str, &str)) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }
}

/// Cell display text for a serde value (numbers grouped, null em-dash).
fn cell_text(v: Option<&serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                crate::ui::number_display::format_grouped(i)
            } else {
                n.to_string()
            }
        }
        Some(serde_json::Value::Bool(b)) => if *b { "نعم" } else { "لا" }.into(),
        _ => "—".into(),
    }
}

#[component]
pub fn Table(
    columns: Vec<TableColumn>,
    rows: Vec<serde_json::Value>,
    loading: RwSignal<bool>,
    #[prop(optional)] empty_hint: Option<String>,
) -> impl IntoView {
    let page: RwSignal<usize> = RwSignal::new(0);
    let pages = (rows.len() + PAGE_SIZE - 1) / PAGE_SIZE.max(1);
    let hint = empty_hint.unwrap_or_else(|| "لا توجد نتائج".into());
    view! {
        <div class="table-wrap">
            {move || {
                if loading.get() {
                    view! {
                        <crate::ui::skeleton::Skeleton kind=crate::ui::skeleton::SkeletonKind::Lines/>
                    }
                    .into_any()
                } else if rows.is_empty() {
                    view! { <div class="table-empty">{hint.clone()}</div> }.into_any()
                } else {
                    let cols = columns.clone();
                    let all = rows.clone();
                    let all_pager = all.clone();
                    let pages2 = pages.max(1);
                    view! {
                        <table class="table">
                            <thead>
                                <tr>
                                    {cols
                                        .iter()
                                        .map(|c| view! { <th>{c.label.clone()}</th> }.into_any())
                                        .collect::<Vec<_>>()}
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    let p = page.get().min(pages2.saturating_sub(1));
                                    all.clone()
                                        .into_iter()
                                        .skip(p * PAGE_SIZE)
                                        .take(PAGE_SIZE)
                                        .map(|row| {
                                            let cells = cols
                                                .iter()
                                                .map(|c| {
                                                    let text = cell_text(row.get(&c.key));
                                                    view! { <td>{text}</td> }.into_any()
                                                })
                                                .collect::<Vec<_>>();
                                            view! { <tr class="table-row">{cells}</tr> }.into_any()
                                        })
                                        .collect::<Vec<_>>()
                                }}
                            </tbody>
                        </table>
                        <div class="table-pager">
                            <span class="pager-info">
                                {move || {
                                    format!(
                                        "{} صف · صفحة {} من {}",
                                        all_pager.len(),
                                        page.get() + 1,
                                        pages2,
                                    )
                                }}
                            </span>
                            <span class="pager-btns">
                                <button
                                    type="button"
                                    class="pager-btn"
                                    aria-label="الصفحة السابقة"
                                    disabled=move || page.get() == 0
                                    on:click=move |_| page.update(|p| *p = p.saturating_sub(1))
                                >
                                    // RTL: "previous" points right.
                                    <Icon name=IconName::ChevronRight size=16/>
                                </button>
                                <button
                                    type="button"
                                    class="pager-btn"
                                    aria-label="الصفحة التالية"
                                    disabled=move || page.get() + 1 >= pages2
                                    on:click=move |_| {
                                        page.update(|p| {
                                            *p = (*p + 1).min(pages2.saturating_sub(1));
                                        });
                                    }
                                >
                                    <Icon name=IconName::ChevronLeft size=16/>
                                </button>
                            </span>
                        </div>
                    }
                    .into_any()
                }
            }}
        </div>
    }
}
