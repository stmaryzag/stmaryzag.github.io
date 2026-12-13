//! Points tab — AssistantDashboard `points` tab parity: the deacon picker
//! chips, the ±5/10/25 keypad (manual addDoc `manual_adjustment` entries)
//! and the recent-20 log with the undo (= delete doc) action.

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::{month_key_now, AssistantState};
use crate::pages::dashboard::notify::send_points_notification;
use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::number_display::format_grouped;

#[component]
pub fn PointsTab(
    state: AssistantState,
    staff_id: String,
    groups: GroupStore,
    toasts: Toasts,
    confetti: RwSignal<bool>,
) -> impl IntoView {
    let selected: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let undo_busy: RwSignal<Option<String>> = RwSignal::new(None);
    let _router: RouterCtx = expect_context();
    let _ = groups;

    let award: std::sync::Arc<dyn Fn(String, i64) + Send + Sync> =
        std::sync::Arc::new(move |deacon_id: String, delta: i64| {
            if busy.get() {
                return;
            }
            let Some(deacon) = state
                .deacons
                .get()
                .into_iter()
                .find(|d| d.id.as_deref() == Some(deacon_id.as_str()))
            else {
                return;
            };
            busy.set(true);
            let name = deacon.full_name.clone().unwrap_or_default();
            let gid = groups.active_group_id.get_untracked();
            let mkey = month_key_now();
            let (sid, toasts2, confetti2) = (staff_id.clone(), toasts, confetti);
            leptos::task::spawn_local(async move {
                let doc = serde_json::json!({
                    "deaconId": deacon_id,
                    "reason": if delta > 0 {
                        format!("مكافأة نقاط من الخادم (+{delta})")
                    } else {
                        format!("خصم نقاط من الخادم ({delta})")
                    },
                    "points": delta,
                    "date": crate::interop::now_iso(),
                    "addedBy": sid,
                    "monthKey": mkey,
                    "groupId": gid,
                    "type": "manual_adjustment",
                });
                match crate::interop::add_doc("points_log", doc).await {
                    Ok(_) => {
                        if delta > 0 {
                            confetti2.set(true);
                        }
                        toasts2.success(format!(
                            "تم {} {} نقطة لـ {name} {}",
                            if delta > 0 { "إضافة" } else { "خصم" },
                            delta.unsigned_abs(),
                            if delta > 0 { "✨" } else { "" }
                        ));
                        selected.set(String::new());
                        send_points_notification(
                            &deacon_id,
                            delta,
                            "مكافأة نقاط سريعة من الخادم",
                            delta < 0,
                        )
                        .await;
                    }
                    Err(e) => toasts2.error(format!("فشل تسجيل النقاط: {}", e.arabic())),
                }
                busy.set(false);
            });
        });

    let undo = move |log_id: String| {
        if undo_busy.get().is_some() {
            return;
        }
        undo_busy.set(Some(log_id.clone()));
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match crate::interop::del_doc(&format!("points_log/{log_id}")).await {
                Ok(()) => toasts2.success("تم تراجع عن إدخال النقاط بنجاح"),
                Err(e) => toasts2.error(format!("تعذر التراجع: {}", e.arabic())),
            }
            undo_busy.set(None);
        });
    };

    let deacons = state.deacons;
    view! {
        <div class="dd-card reveal ast-pts">
            <h3 class="adm-section-title">
                <Icon name=IconName::Star size=16/>
                "منح نقاط سريع"
            </h3>
            <p class="adm-muted">"اختر الشماس"</p>
            <div class="ast-chips">
                {move || {
                    let list = deacons.get();
                    if list.is_empty() {
                        return view! { <span class="adm-muted">"لا يوجد شمامسة."</span> }.into_any();
                    }
                    list.into_iter().map(move |d: User| {
                        let id = d.id.clone().unwrap_or_default();
                        let name = d.full_name.clone().unwrap_or_default();
                        let id2 = id.clone();
                        view! {
                            <button type="button"
                                class=move || if selected.get() == id2.clone() { "chip chip-selected" } else { "chip" }
                                on:click=move |_| selected.set(id.clone())>
                                {name.clone()}
                            </button>
                        }
                    }).collect_view().into_any()
                }}
            </div>
            <p class="adm-muted">
                {move || if selected.get().is_empty() { "اختر شماساً أولاً".to_string() } else { "اختر المقدار".to_string() }}
            </p>
            <div class="ast-keypad">
                {[5_i64, 10, 25].map(|amt| {
                    let award = award.clone();
                    view! {
                        <button type="button" class="btn btn-primary"
                            disabled=move || busy.get() || selected.get().is_empty()
                            on:click=move |_| {
                                let id = selected.get();
                                if !id.is_empty() {
                                    award(id, amt);
                                }
                            }>
                            <Icon name=IconName::Plus size=14/>
                            {format!("{amt}")}
                        </button>
                    }
                })}
                {[5_i64, 10, 25].map(|amt| {
                    let award = award.clone();
                    view! {
                        <button type="button" class="btn btn-danger"
                            disabled=move || busy.get() || selected.get().is_empty()
                            on:click=move |_| {
                                let id = selected.get();
                                if !id.is_empty() {
                                    award(id, -amt);
                                }
                            }>
                            <Icon name=IconName::X size=14/>
                            {format!("{amt}")}
                        </button>
                    }
                })}
            </div>
            {move || busy.get().then(|| view! { <p class="adm-muted">"جاري تسجيل النقاط…"</p> })}
        </div>
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::Clock size=16/>
                "آخر النقاط بالخورس (20)"
            </h3>
            {move || {
                let log = state.points_log.get();
                if log.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Clock hint="لا توجد سجلات نقاط بعد لهذا الخورس."/>
                    }.into_any();
                }
                log.into_iter().map(move |entry| {
                    let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let points = entry.get("points").and_then(|v| v.as_i64()).unwrap_or_default();
                    let reason = entry.get("reason").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let deacon_name = state.deacons.get().into_iter()
                        .find(|d| d.id.as_deref() == entry.get("deaconId").and_then(|v| v.as_str()))
                        .and_then(|d| d.full_name)
                        .unwrap_or_else(|| {
                            entry.get("deaconId").and_then(|v| v.as_str()).unwrap_or_default().to_string()
                        });
                    let when = entry.get("date").and_then(|v| v.as_str()).unwrap_or_default();
                    let when = when.get(0..10).unwrap_or_default().to_string();
                    let id2 = id.clone();
                    let positive = points > 0;
                    view! {
                        <div class="ast-log-row">
                            <span class="ast-log-icon" class:neg=!positive>
                                <Icon name=if positive { IconName::Plus } else { IconName::X } size=14/>
                            </span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{format!("{deacon_name} — {reason}")}</p>
                                <p class="adm-muted">{when.clone()}</p>
                            </div>
                            <span class="chip" class:neg=!positive>
                                {move || format!("{}{}", if points > 0 { "+" } else { "" }, format_grouped(points))}
                            </span>
                            {(!id.is_empty()).then(move || {
                                let id3 = id2.clone();
                                view! {
                                    <button type="button" class="adm-icon-btn" title="تراجع"
                                        disabled=move || undo_busy.get().is_some()
                                        on:click=move |_| undo(id3.clone())>
                                        <Icon name=IconName::RotateCcw size=14/>
                                    </button>
                                }
                            })}
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
    }
}
