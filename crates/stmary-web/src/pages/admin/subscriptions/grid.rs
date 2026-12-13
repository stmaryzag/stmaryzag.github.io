//! The subscriptions month-grid table (split from `subscriptions.rs`): the
//! filtered deacons table with the per-row toggle-paid button, status chip,
//! paidAt/recorder columns and notes.

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::store::group::GroupStore;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::derive::{amount_points, filtered_deacons, sub_of};
use super::SubsState;

/// The toggle-paid action (one deacon's month payment write).
pub(crate) type ToggleFn = Arc<dyn Fn(User) + Send + Sync>;

/// The deacons month-grid table (toggle-paid per row).
#[component]
pub(crate) fn SubsTable(
    state: SubsState,
    groups: GroupStore,
    search: RwSignal<String>,
    status: RwSignal<String>,
    busy: RwSignal<Option<String>>,
    toggle: ToggleFn,
) -> impl IntoView {
    view! {
        {move || {
            if !state.loaded.get() {
                return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
            }
            let list = filtered_deacons(state, search, status);
            if list.is_empty() {
                return view! {
                    <div class="dd-card">
                        <EmptyState icon=IconName::CreditCard hint="لا يوجد شمامسة مطابقون لمعايير البحث في هذا الخورس."/>
                    </div>
                }.into_any();
            }
            let amount = amount_points(state, groups).0;
            let subs = state.subs.get();
            let rows: Vec<_> = list
                .into_iter()
                .enumerate()
                .map(|(i, d)| {
                    let uid = d.id.clone().unwrap_or_default();
                    let sub = sub_of(&subs, &uid);
                    let paid = sub.as_ref().map(|s| s.paid.unwrap_or(false)).unwrap_or(false);
                    let paid_at = sub.as_ref().and_then(|s| s.paid_at.clone()).unwrap_or_default();
                    let by = sub.as_ref().and_then(|s| s.recorded_by_name.clone()).unwrap_or_default();
                    let notes = sub.as_ref().and_then(|s| s.notes.clone()).unwrap_or_default();
                    let busy_now = move || busy.get().as_deref() == Some(uid.as_str());
                    // Clone for the reactive button text (the attribute
                    // reads the original — both borrow, order-independent).
                    let busy_txt = busy_now.clone();
                    let deacon = d.clone();
                    // Per-row handler clone (the outer closure stays `Fn`).
                    let toggle_row = toggle.clone();
                    view! {
                        <tr class=if paid { "table-row subs-row paid" } else { "table-row subs-row" }>
                            <td class="adm-muted">{i + 1}</td>
                            <td>
                                <span class="adm-member-id">
                                    <span class="adm-member-name">{d.full_name.clone().unwrap_or_default()}</span>
                                    <span class="adm-member-username ltr-token" dir="ltr">
                                        {format!("@{}", d.username.clone().unwrap_or_default())}
                                    </span>
                                </span>
                            </td>
                            <td class="ltr-token" dir="ltr">
                                {d.own_phone.clone().or(d.parent_phone.clone()).or(d.dad_phone.clone()).unwrap_or_else(|| "-".into())}
                            </td>
                            <td class="td-center">
                                {if paid {
                                    view! { <span class="req-chip approved">{format!("تم السداد ({amount} ج)")}</span> }.into_any()
                                } else {
                                    view! { <span class="req-chip rejected">{format!("غير مسدد ({amount} ج)")}</span> }.into_any()
                                }}
                                {(!notes.is_empty()).then(|| view! { <span class="subs-note">{notes}</span> })}
                            </td>
                            <td class="td-center subs-paid-at">
                                {paid.then(|| view! {
                                    <span>
                                        <p class="subs-paid-date ltr-token" dir="ltr">{paid_at}</p>
                                        <p class="subs-paid-by">{format!("بواسطة: {}", if by.is_empty() { "المسؤول".to_string() } else { by.clone() })}</p>
                                    </span>
                                })}
                            </td>
                            <td class="td-center">
                                <button type="button"
                                    class=if paid { "btn btn-danger subs-toggle" } else { "btn btn-primary subs-toggle" }
                                    disabled=busy_now()
                                    on:click=move |_| toggle_row(deacon.clone())>
                                    {move || if busy_txt() {
                                        "…".to_string()
                                    } else if paid {
                                        "إلغاء السداد".to_string()
                                    } else {
                                        format!("تسجيل دفع {amount} ج")
                                    }}
                                </button>
                            </td>
                        </tr>
                    }.into_any()
                })
                .collect();
            view! {
                <div class="dd-card table-wrap adm-table-scroll subs-table-card">
                    <table class="table">
                        <thead>
                            <tr>
                                <th>"#"</th><th>"الشماس"</th><th>"الهاتف"</th>
                                <th class="th-center">{format!("حالة الاشتراك ({amount} ج)")}</th>
                                <th class="th-center">"تاريخ السداد والمُسجل"</th>
                                <th class="th-center">"إجراء السداد"</th>
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            }.into_any()
        }}
    }
}
