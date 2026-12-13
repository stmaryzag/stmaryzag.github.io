//! "الحضور" tab — attendance history (last-8-Sundays calendar + 4-week
//! sparkline + recent records with same-day points), the subscription
//! status card, my afetqad tasks with the mark-done flow (§5.1 conventions:
//! `updateDoc(status/completedAt/pointsAwarded:false)` — no points written
//! here; the reward lands with the target's Friday attendance), and the
//! activity-request modal (`registration_requests` addDoc — the live
//! `handleRequestRegistration` shape verbatim).

use leptos::prelude::*;

use stmary_core::timeutil::MONTH_NAMES_AR;

use super::state::DeaconState;
use crate::store::toasts::Toasts;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;
use crate::ui::sparkline::Sparkline;

#[component]
pub fn AttendanceTab(state: DeaconState, request_open: RwSignal<bool>) -> impl IntoView {
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_task: RwSignal<Option<String>> = RwSignal::new(None);
    view! {
        <div class="dd-tab">
            // streak + sparkline + request trigger
            <div class="dd-card reveal">
                <div class="att-head">
                    <div>
                        <span class="att-label">"سلسلة الحضور الحالية"</span>
                        <span class="att-streak ltr-token">
                            {move || format!("{} أسبوع متتالي", state.streak.get().current)}
                        </span>
                        <span class="att-sub">{move || format!("أطول سلسلة: {} أسبوع", state.streak.get().longest)}</span>
                    </div>
                    {move || view! { <Sparkline values=state.week_counts() caption="آخر ٤ أسابيع"/> }}
                    <Button variant=ButtonVariant::Primary on_click=Box::new(move |_| request_open.set(true))>
                        "تسجيل حضور"
                    </Button>
                </div>
            </div>
            // subscription status
            {move || {
                let sub = state.subscription.get();
                let paid = sub.as_ref().map(|s| s.paid == Some(true)).unwrap_or(false);
                let month_label = state
                    .month_key
                    .get()
                    .get(5..7)
                    .and_then(|m| m.parse::<usize>().ok())
                    .and_then(|m| MONTH_NAMES_AR.get(m.saturating_sub(1)).copied())
                    .unwrap_or("");
                view! {
                    <div class=format!("dd-card reveal sub-status {}", if paid { "paid" } else { "due" })>
                        <span class="sub-icon">{if paid { "✅" } else { "💳" }}</span>
                        <div>
                            <span class="sub-label">{format!("الاشتراك الشهري ({month_label})")}</span>
                            {if paid {
                                view! {
                                    <p class="sub-line ok">
                                        {format!("تم سداد الاشتراك ✅ — {} جنيه", sub.as_ref().and_then(|s| s.amount).unwrap_or(30))}
                                    </p>
                                    <p class="sub-sub">
                                        {format!(
                                            "المستلم: {}",
                                            sub.as_ref().and_then(|s| s.recorded_by_name.clone()).unwrap_or_else(|| "المسؤول".into())
                                        )}
                                    </p>
                                }.into_any()
                            } else {
                                view! { <p class="sub-line due">"في انتظار السداد — يرجى تسليم ٣٠ جنيه للخادم المسؤول"</p> }.into_any()
                            }}
                        </div>
                    </div>
                }
            }}
            // calendar of the last 8 Sundays
            <div class="dd-card reveal">
                <h3>"تقويم الحضور (آخر ٨ أسابيع)"</h3>
                <div class="att-calendar">
                    {move || state.sundays().into_iter().map(|(sunday, hit)| {
                        let label = sunday.get(5..).unwrap_or_default().replace('-', "/");
                        view! {
                            <div class="att-cell">
                                <span class=format!("att-mark {}", if hit { "hit" } else { "miss" })>
                                    {if hit { "✓" } else { "—" }}
                                </span>
                                <span class="att-date ltr-token">{label}</span>
                            </div>
                        }
                    }).collect_view()}
                </div>
                <p class="att-note">"كل خلية تمثل أحد أيام الآحاد ✓ = حضرت القداس."</p>
            </div>
            // recent records
            <div class="dd-card reveal">
                <h3>"سجلات الحضور الأخيرة (١٠)"</h3>
                {move || {
                    let att: Vec<_> = state.attendance.get().into_iter().take(10).collect();
                    if att.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::CalendarCheck hint="لا توجد سجلات حضور بعد."/>
                        }.into_any();
                    }
                    let log = state.points_log.get();
                    view! {
                        <div class="feed">
                            {att.iter().enumerate().map(|(i, r)| {
                                let day = r.date.as_deref().unwrap_or("").get(..10).unwrap_or_default();
                                let pts: i64 = log.iter()
                                    .filter(|l| l.date.as_deref().unwrap_or("").get(..10).unwrap_or_default() == day)
                                    .map(|l| l.points.unwrap_or(0).max(0))
                                    .sum();
                                view! {
                                    <div class="feed-row reveal" style=format!("animation-delay: {}ms", (i.min(9)) * 30)>
                                        <span class="feed-icon pos"><Icon name=IconName::Check size=16/></span>
                                        <div class="feed-body">
                                            <span class="feed-reason">{r.activity_name.clone().unwrap_or_else(|| "قداس".into())}</span>
                                            <span class="feed-date ltr-token">{day}</span>
                                        </div>
                                        <span class="feed-points pos ltr-token">{format!("+{pts} XP")}</span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
            // afetqad tasks
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"افتقاد واطمئنان أسبوعي"</h3>
                    {move || view! { <Badge tone=BadgeTone::Warning>{format!("+{} XP عند حضور القداس", state.call_points.get())}</Badge> }}
                </div>
                {move || {
                    let tasks = state.visible_afetqad();
                    let deacons = state.deacons.get();
                    if tasks.is_empty() {
                        return view! {
                            <p class="afq-empty">"لا توجد مهام افتقاد مخصصة لك هذا الأسبوع."</p>
                        }.into_any();
                    }
                    view! {
                        <div class="afq-list">
                            {tasks.iter().map(|task| {
                                let tid = task.target_id.clone().unwrap_or_default();
                                let target = deacons.iter().find(|d| d.id.as_deref() == Some(tid.as_str()));
                                let tname = target
                                    .and_then(|t| t.full_name.clone())
                                    .unwrap_or_else(|| "زميلك الشماس".into());
                                let phone = target
                                    .and_then(|t| t.own_phone.clone().or_else(|| t.parent_phone.clone()))
                                    .unwrap_or_default();
                                let done = task.status.as_deref() == Some("completed");
                                let awarded = task.points_awarded == Some(true);
                                let task_id = task.id.clone().unwrap_or_default();
                                let task_id2 = task_id.clone();
                                view! {
                                    <div class="afq-row">
                                        <div class="afq-who">
                                            <span class="afq-name">{tname}</span>
                                            {(!phone.is_empty()).then(|| view! {
                                                <a class="afq-phone ltr-token" href=format!("tel:{phone}")>{phone.clone()}</a>
                                            })}
                                        </div>
                                        {if done {
                                            if awarded {
                                                view! {
                                                    <span class="badge badge-success">
                                                        {format!("+{} XP", task.awarded_points.unwrap_or_else(|| state.call_points.get_untracked()))}
                                                    </span>
                                                }.into_any()
                                            } else {
                                                view! { <span class="badge badge-warning">"⏳ بانتظار الحضور"</span> }.into_any()
                                            }
                                        } else {
                                            view! {
                                                <Button variant=ButtonVariant::Soft
                                                    on_click=Box::new(move |_| {
                                                        pending_task.set(Some(task_id2.clone()));
                                                        confirm_open.set(true);
                                                    })>
                                                    "تأكيد الاتصال"
                                                </Button>
                                            }.into_any()
                                        }}
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
            // afetqad confirm modal (replaces the live window.confirm)
            <Modal open=confirm_open title="تأكيد إتمام الافتقاد">
                <p class="confirm-msg">"هل قمت بالاتصال والاطمئنان على زميلك الشماس؟"</p>
                <p class="afq-modal-note">"(ملاحظة: ستُضاف نقاط المكافأة تلقائياً عند حضوره في قداس الجمعة القادم)"</p>
                <div class="confirm-actions">
                    <Button variant=ButtonVariant::Primary
                        on_click=Box::new(move |_| {
                            confirm_open.set(false);
                            mark_done(&state, pending_task.get(), &toasts());
                        })>
                        "تأكيد"
                    </Button>
                    <Button variant=ButtonVariant::Ghost on_click=Box::new(move |_| confirm_open.set(false))>
                        "إلغاء"
                    </Button>
                </div>
            </Modal>
        </div>
    }
}

/// The afetqad mark-done write (§5.1: field update only — no points here).
fn mark_done(state: &DeaconState, task_id: Option<String>, toasts: &Toasts) {
    let Some(id) = task_id else { return };
    let toasts = *toasts;
    let call_points = state.call_points.get_untracked();
    leptos::task::spawn_local(async move {
        let path = format!("afetqad_assignments/{id}");
        let fields = serde_json::json!({
            "status": "completed",
            "completedAt": crate::interop::now_iso(),
            "pointsAwarded": false,
        });
        match crate::interop::update_fields(&path, fields).await {
            Ok(()) => toasts.success(format!(
                "بارك الله فيك! تم تسجيل إتمام الافتقاد ⏳ ستُضاف نقاط المكافأة (+{call_points} نقطة) تلقائياً عند حضور زميلك في قداس الجمعة القادم ✨"
            )),
            Err(e) => toasts.error(format!("حدث خطأ أثناء حفظ الافتقاد: {}", e)),
        }
    });
}

fn toasts() -> Toasts {
    expect_context()
}

/// The activity-request modal (`registration_requests` addDoc — live shape).
#[component]
pub fn RequestModal(state: DeaconState, open: RwSignal<bool>, name: String) -> impl IntoView {
    let selected: RwSignal<Option<String>> = RwSignal::new(None);
    let notes: RwSignal<String> = RwSignal::new(String::new());
    // Copy handles only (children closures must stay `Fn`) — the name rides a
    // signal and uid/gid are read from the state inside the handler.
    let name_sig: RwSignal<String> = RwSignal::new(name);
    view! {
        <Modal open=open title="طلب تسجيل نشاط جديد">
            <p class="req-label">"اختر نوع النشاط أو القداس:"</p>
            <div class="req-activities">
                {move || {
                    state.activities.get().into_iter().map(|act| {
                        let act_id = act.id.clone().unwrap_or_default();
                        let act_id2 = act_id.clone();
                        view! {
                            <button type="button"
                                class=format!("req-act {}", if selected.get() == Some(act_id2.clone()) { "sel" } else { "" })
                                on:click=move |_| selected.set(Some(act_id2.clone()))>
                                <span>{act.name.clone().unwrap_or_default()}</span>
                                <span class="req-pts ltr-token">{format!("+{} XP", act.default_points.unwrap_or(0))}</span>
                            </button>
                        }
                    }).collect_view()
                }}
            </div>
            <label class="login-field">
                <span class="login-label">"ملاحظات إضافية (اختياري):"</span>
                <input class="input" type="text"
                    placeholder="مثال: قداس الأربعاء بكنيسة مارمرقس..."
                    prop:value=move || notes.get()
                    on:input=move |ev| notes.set(event_target_value(&ev))/>
            </label>
            <button type="button" class="btn btn-primary"
                disabled=move || selected.get().is_none()
                on:click=move |_| {
                    let act_id = selected.get();
                    let notes = notes.get().trim().to_string();
                    let name = name_sig.get_untracked();
                    let uid = state.uid.get_untracked();
                    let gid = state.group_id.get_untracked();
                    let act_name = state.activities.get_untracked().into_iter()
                        .find(|a| a.id == act_id)
                        .and_then(|a| a.name);
                    // Capture the toasts handle NOW (inside the owner scope) —
                    // `expect_context` panics from within `spawn_local`
                    // (no reactive owner on the spawned task).
                    let toasts = toasts();
                    let open = open;
                    leptos::task::spawn_local(async move {
                        let doc = serde_json::json!({
                            "deaconId": uid,
                            "deaconName": name,
                            "activityTypeId": act_id,
                            "activityName": act_name.unwrap_or_default(),
                            "notes": notes,
                            "date": crate::interop::now_iso(),
                            "status": "pending",
                            "groupId": gid,
                        });
                        match crate::interop::add_doc("registration_requests", doc).await {
                            Ok(_) => {
                                toasts.success("تم إرسال طلبك للخادم للموافقة عليه بنجاح ✨");
                                open.set(false);
                            }
                            Err(e) => toasts.error(format!("تعذر إرسال الطلب: {e}")),
                        }
                    });
                }>
                "إرسال الطلب للخادم"
            </button>
        </Modal>
    }
}
