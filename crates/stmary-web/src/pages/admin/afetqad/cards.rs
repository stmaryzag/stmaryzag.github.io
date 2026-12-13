//! Weekly-tab view cards (split from `weekly.rs`, plan §7 `/admin/afetqad`):
//! the week progress + bulk-action card, the absentees selection card
//! (auto-import + distribution) and the search/filter bar.

use std::sync::Arc;

use leptos::prelude::*;

use super::state::AfqState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::search_input::SearchInput;

/// A mouse-event callback prop (the confirm-dialog pattern).
pub(crate) type EvtFn = Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync>;

/// The week progress bar + the clone/reset bulk buttons.
#[component]
pub(crate) fn ProgressCard(state: AfqState, on_clone: EvtFn, on_reset: EvtFn) -> impl IntoView {
    let progress = move || {
        let all = state.week_assignments();
        let done = all
            .iter()
            .filter(|a| a.status.as_deref() == Some("completed"))
            .count();
        let pct = if all.is_empty() {
            0
        } else {
            (done * 100 / all.len()) as i64
        };
        (done, all.len(), pct)
    };
    view! {
        <div class="dd-card afq-progress-card">
            <div class="afq-progress">
                <div class="bar-label">
                    <span>"تقدّم مكالمات الأسبوع"</span>
                    <span class="afq-progress-num ltr-token" dir="ltr">
                        {move || { let (d, t, p) = progress(); format!("{d} / {t} ({p}%)") }}
                    </span>
                </div>
                <span class="bar-track">
                    <span class="bar-fill" style=move || { let (_, _, p) = progress(); format!("inline-size: {p}%") }/>
                </span>
            </div>
            <div class="afq-bulk">
                <button type="button" class="btn btn-soft"
                    disabled=move || state.busy.get()
                    on:click=move |ev| on_clone(ev)>
                    <Icon name=IconName::Copy size=14/>
                    "نسخ جدول الأسبوع الماضي"
                </button>
                <button type="button" class="btn btn-gold"
                    disabled=move || state.busy.get() || state.week_assignments().is_empty()
                    on:click=move |ev| on_reset(ev)>
                    <Icon name=IconName::RotateCcw size=14/>
                    "إعادة تعيين المكالمات"
                </button>
            </div>
        </div>
    }
}

/// The absentees selection card: tap-to-mark grid + auto-import + the
/// distribution trigger.
#[component]
pub(crate) fn AbsentCard(state: AfqState, on_auto: EvtFn, on_distribute: EvtFn) -> impl IntoView {
    let toggle_absent = move |id: String| {
        state.absent_ids.update(|list| {
            if list.contains(&id) {
                list.retain(|x| *x != id);
            } else {
                list.push(id);
            }
        });
    };
    view! {
        <div class="dd-card afq-absent-card">
            <div class="afq-absent-head">
                <div>
                    <h3 class="adm-section-title">
                        <Icon name=IconName::Users size=16/>
                        {move || format!("تحديد الغائبين عن قداس هذا الأسبوع ({} غائب)", state.absent_ids.get().len())}
                    </h3>
                    <p class="adm-sub">"اضغط على اسم الشماس لتحديده كغائب (يحصل الغائب على أولوية 6 متصلين للاطمئنان عليه)"</p>
                </div>
                <div class="afq-absent-actions">
                    <button type="button" class="btn btn-soft"
                        disabled=move || state.busy.get()
                        on:click=move |ev| on_auto(ev)>
                        <Icon name=IconName::Download size=14/>
                        "استيراد الغائبين من آخر قداس"
                    </button>
                    <button type="button" class="btn btn-primary"
                        disabled=move || state.busy.get()
                        on:click=move |ev| on_distribute(ev)>
                        <Icon name=IconName::Zap size=14/>
                        "توليد وتوزيع الافتقاد لهذا الأسبوع"
                    </button>
                </div>
            </div>
            <div class="afq-absent-grid">
                {move || {
                    state.deacons.get().into_iter().map(|d| {
                        let id = d.id.clone().unwrap_or_default();
                        let is_absent = state.absent_ids.get().contains(&id);
                        let name = d.full_name.clone().unwrap_or_default();
                        let id2 = id.clone();
                        view! {
                            <button type="button"
                                class=format!("afq-absent-chip {}", if is_absent { "on" } else { "" })
                                on:click=move |_| toggle_absent(id2.clone())>
                                <span>{name}</span>
                                {if is_absent { view! { <span class="afq-absent-mark">"غائب (6)"</span> }.into_any() }
                                 else { view! { <span class="afq-present-mark">"حاضر"</span> }.into_any() }}
                            </button>
                        }
                    }).collect_view()
                }}
            </div>
            <div class="afq-stats">
                <span class="afq-stat blue">{format!("إجمالي الشمامسة: {}", state.deacons.get().len())}</span>
                <span class="afq-stat rose">{format!("الغائبين (أولوية 6): {}", state.absent_ids.get().len())}</span>
                <span class="afq-stat green">{format!("الحاضرين (3 اتصالات): {}", state.deacons.get().len() - state.absent_ids.get().len())}</span>
                <span class="afq-stat amber">{format!("مهام الاتصال: {}", state.week_assignments().len())}</span>
            </div>
        </div>
    }
}

/// The search + view-filter bar of the caller cards.
#[component]
pub(crate) fn FiltersCard(
    state: AfqState,
    search: RwSignal<String>,
    filter: RwSignal<String>,
) -> impl IntoView {
    view! {
        <div class="dd-card mu-filters afq-filters">
            <SearchInput query=search placeholder="بحث باسم الشماس أو الزميل المسند…"/>
            <div class="afq-filter-row">
                {vec![
                    ("all", "الكل".to_string()),
                    ("absent", format!("الغائبين فقط ({})", state.absent_ids.get().len())),
                    ("completed", "تم الاتصال بالكامل".to_string()),
                    ("pending", "قيد المتابعة".to_string()),
                ].into_iter().map(|(key, label)| {
                    let key2 = key.to_string();
                    let key_click = key2.clone();
                    view! {
                        <button type="button"
                            class=move || if filter.get() == key2 { "req-status-btn active" } else { "req-status-btn" }
                            on:click=move |_| filter.set(key_click.clone())>
                            {label}
                        </button>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}
