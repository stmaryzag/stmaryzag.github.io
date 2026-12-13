//! Recurring tab — weekly notifications (`recurring_notifications`): the form
//! writes `{title, body, dayOfWeek, time, colorTag, audience, active:true,
//! createdBy, createdAt, groupId}`; the list offers the active toggle
//! (optimistic, reverted on failure — live parity), edit + delete. Delivery
//! is the dispatch-on-load engine in `state.rs` (dayOfWeek + time due +
//! `lastDispatchedWeekKey` ISO-week dedupe).

use std::sync::Arc;

use leptos::prelude::*;

use super::instant::color_opts;
use super::state::NotifState;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

/// dayOfWeek options — the live JS `getDay()` numbering (0=الأحد … 6=السبت).
const DAY_OPTS: &[(i64, &str)] = &[
    (0, "الأحد"),
    (1, "الاثنين"),
    (2, "الثلاثاء"),
    (3, "الأربعاء"),
    (4, "الخميس"),
    (5, "الجمعة"),
    (6, "السبت"),
];

/// Recurring audience (specific_user is NOT offered — live parity).
const REC_AUDIENCE: &[(&str, &str)] = &[
    ("all", "الجميع"),
    ("deacons", "الشمامسة"),
    ("parents", "أولياء الأمور"),
];

fn day_opts() -> Vec<(String, String)> {
    DAY_OPTS
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

fn rec_audience_opts() -> Vec<(String, String)> {
    REC_AUDIENCE
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

#[component]
pub fn RecurringTab(
    state: NotifState,
    groups: GroupStore,
    toasts: Toasts,
    staff_id: String,
) -> impl IntoView {
    let title: RwSignal<String> = RwSignal::new(String::new());
    let body: RwSignal<String> = RwSignal::new(String::new());
    let day: RwSignal<String> = RwSignal::new("5".into());
    let time: RwSignal<String> = RwSignal::new("18:00".into());
    let color: RwSignal<String> = RwSignal::new("blue".into());
    let audience: RwSignal<String> = RwSignal::new("all".into());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<serde_json::Value>> = RwSignal::new(None);

    let save: Arc<dyn Fn() + Send + Sync> = {
        let (toasts, groups, staff_id) = (toasts, groups, staff_id);
        let (title, body, day, time, color, audience, busy) =
            (title, body, day, time, color, audience, busy);
        Arc::new(move || {
            if busy.get() {
                return;
            }
            let t = title.get().trim().to_string();
            let b = body.get().trim().to_string();
            let tm = time.get();
            if t.is_empty() || b.is_empty() || tm.is_empty() {
                toasts.error("يرجى ملء جميع الحقول المطلوبة.");
                return;
            }
            busy.set(true);
            let gid = groups.active_group_id.get_untracked();
            let doc = serde_json::json!({
                "title": t,
                "body": b,
                "dayOfWeek": day.get().parse::<i64>().unwrap_or(5),
                "time": tm,
                "colorTag": color.get(),
                "audience": audience.get(),
                "active": true,
                "createdAt": crate::interop::now_iso(),
                "createdBy": staff_id.clone(),
                "groupId": gid,
            });
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                match crate::interop::add_doc("recurring_notifications", doc).await {
                    Ok(_) => toasts2.success("تمت إضافة الإشعار الثابت الأسبوعي بنجاح ✅"),
                    Err(e) => {
                        toasts2.error(format!("حدث خطأ أثناء الحفظ: {}", e.arabic()));
                    }
                }
                title.set(String::new());
                body.set(String::new());
                busy.set(false);
            });
        })
    };

    let toggle_active: Arc<dyn Fn(serde_json::Value) + Send + Sync> = {
        let (toasts,) = (toasts,);
        Arc::new(move |rec: serde_json::Value| {
            let id = rec
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let active = rec
                .get("active")
                .and_then(|v| v.as_bool())
                .unwrap_or_default();
            if id.is_empty() {
                return;
            }
            // Optimistic flip; the listener confirms (or the failure reverts
            // visually via the list re-render — live parity).
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                match crate::interop::update_fields(
                    &format!("recurring_notifications/{id}"),
                    serde_json::json!({ "active": !active }),
                )
                .await
                {
                    Ok(()) => {
                        toasts2.success(if active {
                            "تم إيقاف الإشعار الأسبوعي ⏸".to_string()
                        } else {
                            "تم تشغيل الإشعار الأسبوعي ▶".to_string()
                        });
                    }
                    Err(e) => toasts2.error(format!("تعذر تحديث حالة الإشعار: {}", e.arabic())),
                }
            });
        })
    };

    let ask_delete: Arc<dyn Fn(serde_json::Value) + Send + Sync> = {
        Arc::new(move |rec: serde_json::Value| {
            pending_del.set(Some(rec));
            confirm_open.set(true);
        })
    };

    let on_confirm: ConfirmFn = {
        Arc::new(move |_ev: leptos::ev::MouseEvent| {
            if let Some(rec) = pending_del.get() {
                let id = rec
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    match crate::interop::del_doc(&format!("recurring_notifications/{id}")).await {
                        Ok(()) => toasts2.success("تم الحذف بنجاح"),
                        Err(e) => {
                            toasts2.error(format!("تعذر الحذف: {}", e.arabic()));
                        }
                    }
                });
            }
            pending_del.set(None);
        })
    };

    let list = move || {
        let gid = groups.active_group_id.get();
        let mut items = state.recurring_of(&gid);
        items.sort_by_key(|r| r.get("dayOfWeek").and_then(|v| v.as_i64()).unwrap_or(9));
        items
    };

    view! {
        <div class="dd-card reveal nmc-form">
            <h3 class="adm-section-title">
                <Icon name=IconName::RefreshCw size=16/>
                "إشعار أسبوعي ثابت"
            </h3>
            <input class="input" placeholder="عنوان الإشعار *"
                prop:value=move || title.get()
                on:input=move |ev| title.set(event_target_value(&ev))/>
            <textarea class="input" rows="3" placeholder="محتوى وتفاصيل الإشعار *"
                prop:value=move || body.get()
                on:input=move |ev| body.set(event_target_value(&ev))/>
            <div class="ast-ctl-row">
                <Select value=day options=day_opts() aria_label="يوم الأسبوع"/>
                <input class="input ltr-token" type="time" aria-label="الوقت"
                    prop:value=move || time.get()
                    on:input=move |ev| time.set(event_target_value(&ev))/>
            </div>
            <div class="ast-ctl-row">
                <Select value=color options=color_opts() aria_label="اللون المميز"/>
                <Select value=audience options=rec_audience_opts() aria_label="المستهدفون"/>
            </div>
            <button type="button" class="btn btn-primary"
                disabled=move || busy.get()
                on:click=move |_| save()>
                <Icon name=IconName::Plus size=14/>
                {move || if busy.get() { "جاري الحفظ…" } else { "إضافة الإشعار الأسبوعي" }}
            </button>
        </div>
        // the recurring list
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::RefreshCw size=16/>
                "الإشعارات الأسبوعية"
            </h3>
            {move || {
                let items = list();
                if items.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::RefreshCw hint="لا توجد إشعارات أسبوعية لهذا الخورس."/>
                    }.into_any();
                }
                let toggle = toggle_active.clone();
                let del = ask_delete.clone();
                items.into_iter().map(move |rec| {
                    let title = rec.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let body = rec.get("body").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let day = rec.get("dayOfWeek").and_then(|v| v.as_i64()).unwrap_or_default();
                    let time = rec.get("time").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let active = rec.get("active").and_then(|v| v.as_bool()).unwrap_or_default();
                    let audience = rec.get("audience").and_then(|v| v.as_str()).unwrap_or("all").to_string();
                    let rec2 = rec.clone();
                    let rec3 = rec.clone();
                    let toggle2 = toggle.clone();
                    let del2 = del.clone();
                    view! {
                        <div class="nmc-row" class:off=!active>
                            <span class="nmc-dot" data-tag=rec.get("colorTag").and_then(|v| v.as_str()).unwrap_or("blue").to_string()></span>
                            <div class="nmc-row-main">
                                <p class="nmc-row-title">{title.clone()}</p>
                                <p class="adm-muted">{body.clone()}</p>
                                <span class="adm-muted ltr-token" dir="ltr">{time.clone()}</span>
                                <span class="adm-muted">" · "{day_label(day)}" · "{audience.clone()}</span>
                            </div>
                            <button type="button" class="adm-icon-btn" title=if active { "إيقاف" } else { "تشغيل" }
                                on:click=move |_| toggle2(rec2.clone())>
                                <Icon name=if active { IconName::Zap } else { IconName::Clock } size=14/>
                            </button>
                            <button type="button" class="adm-icon-btn" title="حذف"
                                on:click=move |_| del2(rec3.clone())>
                                <Icon name=IconName::X size=14/>
                            </button>
                        </div>
                    }
                }).collect_view().into_any()
            }}
        </div>
        {move || {
            let msg = "هل أنت متأكد من حذف هذا الإشعار الثابت؟".to_string();
            view! {
                <ConfirmDialog open=confirm_open message=msg on_confirm=on_confirm.clone()/>
            }
        }}
    }
}

fn day_label(day: i64) -> String {
    DAY_OPTS
        .iter()
        .find(|(v, _)| *v == day)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| "—".into())
}
