//! QuizResults staff-all view (split from `results.rs`): summary cards
//! (participants / pass / fail / average / top), the group + name filters,
//! the sortable submissions table (live SortableTh semantics) with
//! expandable per-question review rows, and the CSV export (UTF-8 BOM +
//! Arabic filename — the subscriptions/reports convention). The stats/CSV
//! plumbing lives in `results/all_stats.rs`.

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission};

use crate::store::group::GroupStore;
use crate::ui::icon::{Icon, IconName};

use super::super::{q_options, q_prompt};
use super::all_stats::{answer_text, csv_rows, download_text, pipeline, row_of, SortKey};

/// The staff all-submissions view.
#[component]
pub(super) fn AllSubmissionsView(
    quiz: Quiz,
    subs: RwSignal<Vec<QuizSubmission>>,
    groups: GroupStore,
) -> impl IntoView {
    let selected_group: RwSignal<String> = RwSignal::new("all".into());
    let search: RwSignal<String> = RwSignal::new(String::new());
    let sort_key: RwSignal<SortKey> = RwSignal::new(SortKey::Percentage);
    let sort_asc: RwSignal<bool> = RwSignal::new(false);
    let expanded: RwSignal<Option<String>> = RwSignal::new(None);

    let toggle_sort = move |key: SortKey| {
        if sort_key.get_untracked() == key {
            let asc = sort_asc.get_untracked();
            sort_asc.set(!asc);
        } else {
            sort_key.set(key);
            sort_asc.set(key == SortKey::Name);
        }
    };

    view! {
        // summary cards
        {move || {
            let list = subs.get();
            let total = list.len();
            let passes = list.iter().filter(|s| s.passed == Some(true)).count();
            let avg = if total == 0 {
                0
            } else {
                list.iter().map(|s| s.percentage.unwrap_or(0)).sum::<i64>() / total as i64
            };
            let top = list
                .iter()
                .max_by_key(|s| s.percentage.unwrap_or(0))
                .map(|s| {
                    (
                        s.deacon_name.clone().unwrap_or_default(),
                        s.percentage.unwrap_or(0),
                    )
                });
            view! {
                <div class="qr-summary">
                    <div class="qr-sum-card"><span class="text-dim fs-12">"إجمالي المشاركين"</span>
                        <span class="qr-sum-value ltr-token">{total}</span></div>
                    <div class="qr-sum-card pass"><span class="text-dim fs-12">"ناجح"</span>
                        <span class="qr-sum-value ltr-token">{passes}</span></div>
                    <div class="qr-sum-card fail"><span class="text-dim fs-12">"راسب"</span>
                        <span class="qr-sum-value ltr-token">{total - passes}</span></div>
                    <div class="qr-sum-card gold"><span class="text-dim fs-12">"متوسط الدرجات"</span>
                        <span class="qr-sum-value ltr-token">{format!("{avg}%")}</span></div>
                    <div class="qr-sum-card"><span class="text-dim fs-12">"الأعلى تقييماً"</span>
                        <span class="qr-sum-top">
                            {top.as_ref().map(|(n, _)| n.clone()).unwrap_or_else(|| "—".into())}
                        </span>
                        {top.map(|(_, p)| view! { <span class="text-dim fs-12 ltr-token">{format!("{p}%")}</span> })}
                    </div>
                </div>
            }
        }}
        // filters
        <div class="dd-card reveal qr-filters">
            <select class="select" aria-label="الخورس"
                on:change=move |ev| selected_group.set(event_target_value(&ev))>
                <option value="all" selected=move || selected_group.get() == "all">"كل الخوارس"</option>
                {groups.groups.get().into_iter().map(|g| {
                    let id = g.id.clone().unwrap_or_default();
                    let sel2 = selected_group;
                    view! {
                        <option value=id.clone() selected=move || sel2.get() == id>
                            {g.name.clone().unwrap_or_default()}
                        </option>
                    }
                }).collect_view()}
            </select>
            <input class="input" placeholder="بحث باسم الشماس..."
                prop:value=move || search.get()
                on:input=move |ev| search.set(event_target_value(&ev))/>
        </div>
        // the sortable table
        <div class="dd-card reveal qr-table-wrap">
            <table class="table qr-table">
                <thead>
                    <tr>
                        <th>"#"</th>
                        <QrTh key=SortKey::Name label="اسم الشماس" sort_key=sort_key sort_asc=sort_asc on_sort=toggle_sort/>
                        <QrTh key=SortKey::Group label="الخورس" sort_key=sort_key sort_asc=sort_asc on_sort=toggle_sort/>
                        <QrTh key=SortKey::Score label="الدرجة" sort_key=sort_key sort_asc=sort_asc on_sort=toggle_sort/>
                        <QrTh key=SortKey::Percentage label="النسبة" sort_key=sort_key sort_asc=sort_asc on_sort=toggle_sort/>
                        <th>"النقاط المضافة"</th>
                        <th>"الحالة"</th>
                        <QrTh key=SortKey::Submitted label="توقيت التسليم" sort_key=sort_key sort_asc=sort_asc on_sort=toggle_sort/>
                    </tr>
                </thead>
                <tbody>
                    {move || {
                        let list = pipeline(
                            &subs.get(),
                            &groups,
                            &selected_group.get(),
                            &search.get(),
                            sort_key.get(),
                            sort_asc.get(),
                        );
                        if list.is_empty() {
                            return view! {
                                <tr><td colspan=8 class="qr-empty">"لا توجد إجابات مسجلة بعد لهذا الاختبار"</td></tr>
                            }.into_any();
                        }
                        list.into_iter().enumerate().map(|(i, sub)| {
                            let sub_id = sub.id.clone().unwrap_or_default();
                            let r = row_of(&sub, &groups);
                            let is_open = expanded.get().as_deref() == Some(sub_id.as_str());
                            let questions = quiz.questions.clone().unwrap_or_default();
                            let answers = sub.answers.clone().unwrap_or_default();
                            let toggle = {
                                let id2 = sub_id.clone();
                                move |_: leptos::ev::MouseEvent| {
                                    let next = if expanded.get_untracked().as_deref() == Some(id2.as_str()) {
                                        None
                                    } else {
                                        Some(id2.clone())
                                    };
                                    expanded.set(next);
                                }
                            };
                            view! {
                                <tr class="qr-row" on:click=toggle>
                                    <td class="ltr-token">{i + 1}</td>
                                    <td>{r.name}</td>
                                    <td class="text-dim fs-12">{r.group}</td>
                                    <td class="ltr-token">{format!("{} / {}", r.score, r.total)}</td>
                                    <td class="qr-gold ltr-token">{format!("{}%", r.pct)}</td>
                                    <td class="ltr-token">{if r.awarded > 0 { format!("+{}", r.awarded) } else { "0".into() }}</td>
                                    <td>
                                        <span class=if r.passed { "badge badge-success" } else { "badge badge-danger" }>
                                            {if r.passed { "ناجح" } else { "راسب" }}
                                        </span>
                                    </td>
                                    <td class="text-dim fs-12">{r.submitted}</td>
                                </tr>
                                {is_open.then(move || {
                                    let answers = answers;
                                    view! {
                                        <tr class="qr-detail-row">
                                            <td colspan=8>
                                                <div class="qr-detail">
                                                    {questions.iter().enumerate().map(|(qi, q)| {
                                                        let ans = q
                                                            .question_id()
                                                            .and_then(|id| answers.get(id).cloned());
                                                        let awarded = ans
                                                            .as_ref()
                                                            .and_then(|a| a.get("awardedPoints").and_then(|v| v.as_i64()))
                                                            .unwrap_or(0);
                                                        let correct = ans
                                                            .as_ref()
                                                            .and_then(|a| a.get("isCorrect").and_then(|v| v.as_bool()))
                                                            == Some(true);
                                                        let chosen: String = ans
                                                            .as_ref()
                                                            .map(|a| answer_text(a, &q_options(q)))
                                                            .unwrap_or_else(|| "—".into());
                                                        let prompt = q_prompt(q);
                                                        let points = q.points();
                                                        view! {
                                                            <div class=if correct { "qr-detail-q ok" } else { "qr-detail-q bad" }>
                                                                <div class="qr-detail-head">
                                                                    <span class="fs-12">
                                                                        <span class="text-dim ltr-token">{format!("سؤال {}:", qi + 1)}</span>
                                                                        {prompt}
                                                                    </span>
                                                                    <span class="badge badge-warning ltr-token">
                                                                        {format!("{awarded} / {points}")}
                                                                    </span>
                                                                </div>
                                                                <p class="fs-12">
                                                                    "إجابة الشماس: "
                                                                    {chosen}
                                                                </p>
                                                            </div>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            </td>
                                        </tr>
                                    }
                                })}
                            }
                        }).collect_view().into_any()
                    }}
                </tbody>
            </table>
        </div>
        // CSV export (BOM + Arabic filename)
        <div class="qt-center">
            <button type="button" class="btn btn-soft" on:click=move |_| {
                let list = pipeline(
                    &subs.get(),
                    &groups,
                    &selected_group.get(),
                    &search.get(),
                    sort_key.get(),
                    sort_asc.get(),
                );
                if !list.is_empty() {
                    let title = quiz.title.clone().unwrap_or_else(|| "الاختبار".into());
                    let csv = csv_rows(&list, &groups);
                    download_text(&format!("كشف_درجات_{title}.csv"), "text/csv", &csv);
                }
            }>
                <Icon name=IconName::Download size=14/>
                "تصدير CSV"
            </button>
        </div>
    }
}

/// Sortable header cell (live SortableTh: active ▲▼, idle ↕).
#[component]
fn QrTh(
    key: SortKey,
    label: &'static str,
    sort_key: RwSignal<SortKey>,
    sort_asc: RwSignal<bool>,
    on_sort: impl Fn(SortKey) + 'static,
) -> impl IntoView {
    view! {
        <th class="qr-sort-th">
            <button type="button" on:click=move |_| on_sort(key)>
                <span>{label}</span>
                <span class="qr-sort-arrow ltr-token">
                    {move || {
                        if sort_key.get() == key {
                            if sort_asc.get() { "▲" } else { "▼" }
                        } else {
                            "↕"
                        }
                    }}
                </span>
            </button>
        </th>
    }
}
