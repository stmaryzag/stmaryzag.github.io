//! The recent points list (last 20 of the active khorus, live subscription)
//! with the one-click undo — `deleteDoc` on the points_log doc (undo = pure
//! deletion; totals recompute as the sum of the log, §5.2). ConfirmDialog
//! replaces the live `window.confirm`.

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::timeutil::relative_time_ar;

use crate::interop;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::icon::{Icon, IconName};

use super::PointsState;

/// Relative time with the month fallback (live `formatRelativeArabic`).
fn relative(iso: &str, now_ms: i64) -> String {
    let then = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(iso)).get_time() as i64;
    if then <= 0 {
        return String::new();
    }
    relative_time_ar(now_ms - then, "")
}
#[component]
pub(crate) fn RecentPoints(state: PointsState, toasts: Toasts) -> impl IntoView {
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending: RwSignal<Option<(String, String)>> = RwSignal::new(None); // (id, reason)
    let undoing: RwSignal<Option<String>> = RwSignal::new(None);
    let now_ms = js_sys::Date::now() as i64;

    let confirm_undo: ConfirmFn = Arc::new(move |_| {
        let Some((id, _)) = pending.get() else {
            return;
        };
        confirm_open.set(false);
        undoing.set(Some(id.clone()));
        leptos::task::spawn_local(async move {
            match interop::del_doc(&format!("points_log/{id}")).await {
                Ok(()) => toasts.success("تم التراجع بنجاح. ستُعاد حساب النقاط تلقائياً."),
                Err(e) => toasts.error(format!("تعذر التراجع: {}", e.arabic())),
            }
            undoing.set(None);
            pending.set(None);
        });
    });

    view! {
        <div class="dd-card pts-recent">
            <h3 class="adm-section-title">
                <Icon name=IconName::Clipboard size=16/>
                "آخر النقاط المُضافة"
                <span class="adm-count">"(آخر 20 سجل)"</span>
            </h3>
            {move || {
                let entries = state.log.get();
                if entries.is_empty() {
                    return view! {
                        <p class="pts-empty">"لا توجد نقاط مُسجّلة لهذا الخورس بعد."</p>
                    }.into_any();
                }
                let deacons = state.deacons.get();
                let rows: Vec<_> = entries
                    .iter()
                    .map(|e| {
                        let id = e.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        let deacon_name = e
                            .get("deaconName")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .or_else(|| {
                                deacons
                                    .iter()
                                    .find(|d| d.id.as_deref() == e.get("deaconId").and_then(|v| v.as_str()))
                                    .and_then(|d| d.full_name.clone())
                            })
                            .unwrap_or_else(|| "غير معروف".into());
                        let reason = e.get("reason").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        let points = e.get("points").and_then(|v| v.as_i64()).unwrap_or(0);
                        let added_by_name = e
                            .get("addedByName")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .or_else(|| {
                                deacons
                                    .iter()
                                    .find(|d| d.id.as_deref() == e.get("addedBy").and_then(|v| v.as_str()))
                                    .and_then(|d| d.full_name.clone())
                            })
                            .unwrap_or_else(|| "مدير".into());
                        let date = e.get("date").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        let is_pos = points >= 0;
                        let undo_id = id.clone();
                        let pending_set = pending;
                        let confirm_set = confirm_open;
                        let undoing_id = id.clone();
                        view! {
                            <div class="pts-row">
                                <span class=if is_pos { "pts-badge pos" } else { "pts-badge neg" }
                                    dir="ltr">
                                    {format!("{}{points}", if is_pos { "+" } else { "" })}
                                </span>
                                <span class="pts-row-body">
                                    <span class="pts-row-name">{deacon_name}</span>
                                    <span class="pts-row-reason">{reason.clone()}</span>
                                    <span class="pts-row-meta">
                                        "👤 "
                                        {added_by_name}
                                        {(!relative(&date, now_ms).is_empty()).then(|| view! {
                                            <span>" • "{relative(&date, now_ms)}</span>
                                        })}
                                    </span>
                                </span>
                                <button type="button" class="pts-undo" title="تراجع"
                                    disabled=move || undoing.get().as_deref() == Some(undoing_id.as_str())
                                    on:click=move |_: leptos::ev::MouseEvent| {
                                        pending_set.set(Some((undo_id.clone(), reason.clone())));
                                        confirm_set.set(true);
                                    }>
                                    <Icon name=IconName::X size=14/>
                                </button>
                            </div>
                        }.into_any()
                    })
                    .collect();
                view! { <div class="pts-list">{rows}</div> }.into_any()
            }}
            {move || {
                let msg = pending
                    .get()
                    .map(|(_, reason)| {
                        format!("سيتم حذف سجل النقاط «{reason}» وتراجع أثره على إجمالي نقاط الشماس. متابعة؟")
                    })
                    .unwrap_or_default();
                view! {
                    <ConfirmDialog open=confirm_open message=msg danger=true on_confirm=confirm_undo.clone()/>
                }
            }}
        </div>
    }
}
