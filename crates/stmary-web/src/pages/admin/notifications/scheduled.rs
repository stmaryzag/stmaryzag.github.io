//! Scheduled tab — one-time scheduled notifications (plan §7 + §2 #5): the
//! form creates `notifications_scheduled` docs (sent:false) AND schedules the
//! PUSH through the server route `send_after` (OneSignal delivery at the
//! chosen time — the fix for the live "scheduled notifications only fire if
//! a staff opens the page" bug); on a 2xx the doc is marked
//! `{sent:true, actualSentAt}`; on failure it stays pending and the
//! dispatch-on-load fallback (state.rs) still delivers it when due. The list
//! offers cancel (delete) for not-yet-sent docs.

use std::sync::Arc;

use leptos::prelude::*;

use super::instant::{audience_opts, color_opts};
use super::state::{today_str, NotifState};
use crate::pages::acts::push::{send_push, PushParams};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::date_input::DateInput;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

/// `"YYYY-MM-DDTHH:mm"` (local) → ISO-Z (the live `new Date(…).toISOString()`).
fn local_dt_to_iso(date: &str, time: &str) -> Option<String> {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(&format!("{date}T{time}")));
    if d.get_time().is_nan() {
        return None;
    }
    Some(String::from(d.to_iso_string()))
}

#[component]
pub fn ScheduledTab(
    state: NotifState,
    groups: GroupStore,
    toasts: Toasts,
    staff_id: String,
) -> impl IntoView {
    let title: RwSignal<String> = RwSignal::new(String::new());
    let body: RwSignal<String> = RwSignal::new(String::new());
    let color: RwSignal<String> = RwSignal::new("blue".into());
    let audience: RwSignal<String> = RwSignal::new("all".into());
    let specific: RwSignal<String> = RwSignal::new(String::new());
    let send_date: RwSignal<String> = RwSignal::new(today_str());
    let send_time: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<serde_json::Value>> = RwSignal::new(None);

    let user_opts = move || {
        state
            .users
            .get()
            .into_iter()
            .map(|u| {
                let label = format!(
                    "{} — {}",
                    u.full_name.clone().unwrap_or_default(),
                    u.role.map(|r| r.label_ar().to_string()).unwrap_or_default()
                );
                (u.id.clone().unwrap_or_default(), label)
            })
            .collect::<Vec<(String, String)>>()
    };

    let schedule: Arc<dyn Fn() + Send + Sync> = {
        let (state, groups, toasts) = (state, groups, toasts);
        let (title, body, audience, specific, send_date, send_time, color, busy, staff_id) = (
            title, body, audience, specific, send_date, send_time, color, busy, staff_id,
        );
        Arc::new(move || {
            if busy.get() {
                return;
            }
            let t = title.get().trim().to_string();
            let b = body.get().trim().to_string();
            let date = send_date.get();
            let time = send_time.get();
            if t.is_empty() || b.is_empty() || date.is_empty() || time.is_empty() {
                toasts.error("يرجى إكمال جميع الحقول.");
                return;
            }
            let aud = audience.get();
            let spec = specific.get();
            if aud == "specific_user" && spec.is_empty() {
                toasts.error("يرجى اختيار المستخدم المستهدف.");
                return;
            }
            let Some(send_at) = local_dt_to_iso(&date, &time) else {
                toasts.error("صيغة التاريخ أو الوقت غير صحيحة.");
                return;
            };
            busy.set(true);
            let gid = groups.active_group_id.get_untracked();
            let now = crate::interop::now_iso();
            let doc = serde_json::json!({
                "title": t.clone(),
                "body": b.clone(),
                "colorTag": color.get(),
                "audience": aud.clone(),
                "specificUserId": if aud == "specific_user" { json_str(&spec) } else { serde_json::Value::Null },
                "sendAt": send_at.clone(),
                "createdBy": staff_id.clone(),
                "createdAt": now,
                "sent": false,
                "groupId": gid,
            });
            let (state2, toasts2) = (state, toasts);
            let targets = state.resolve_targets(&gid, &aud, Some(spec.as_str()));
            leptos::task::spawn_local(async move {
                let created = crate::interop::add_doc("notifications_scheduled", doc).await;
                if created.is_err() {
                    toasts2.error("حدث خطأ أثناء الجدولة — لم يتم الحفظ.");
                    busy.set(false);
                    return;
                }
                // §2#5: the PUSH is scheduled server-side (OneSignal send_after).
                let params = if aud == "all" {
                    PushParams::to_segment(&t, &b)
                } else {
                    PushParams::to_users(&t, &b, &targets)
                };
                let mut params = params;
                params.send_after = Some(send_at);
                match send_push(&params).await {
                    Ok(Some(_)) => {
                        // 2xx → the push is scheduled: mark the doc sent.
                        if let Ok(id) = created {
                            let _ = crate::interop::update_fields(
                                &format!("notifications_scheduled/{id}"),
                                serde_json::json!({
                                    "sent": true,
                                    "actualSentAt": crate::interop::now_iso(),
                                }),
                            )
                            .await;
                        }
                        toasts2.success("تمت جدولة الإشعار بنجاح ✅");
                    }
                    Ok(_) => toasts2
                        .info("تم حفظ الجدولة (بلا مستلمين) — ستُوزَّع لاحقاً عند توفرهم.".to_string()),
                    Err(e) => toasts2.error(format!(
                        "تم الحفظ مجدولةً، لكن تعذّر حجز الإرسال الفوري: {}",
                        e.arabic()
                    )),
                }
                title.set(String::new());
                body.set(String::new());
                send_time.set(String::new());
                specific.set(String::new());
                audience.set("all".into());
                busy.set(false);
                let _ = state2;
            });
        })
    };

    let confirm_del: Arc<dyn Fn(serde_json::Value) + Send + Sync> =
        Arc::new(move |notif: serde_json::Value| {
            pending_del.set(Some(notif));
            confirm_open.set(true);
        });

    let on_confirm: ConfirmFn = {
        Arc::new(move |_ev: leptos::ev::MouseEvent| {
            if let Some(n) = pending_del.get() {
                let id = n
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let title = n
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    match crate::interop::del_doc(&format!("notifications_scheduled/{id}")).await {
                        Ok(()) => {
                            toasts2.success(format!("تم إلغاء جدولة «{title}» ✅"));
                        }
                        Err(e) => {
                            toasts2.error(format!("تعذّر إلغاء الجدولة: {}", e.arabic()));
                        }
                    }
                });
            }
            pending_del.set(None);
        })
    };

    let list = move || {
        let gid = groups.active_group_id.get();
        state.scheduled_of(&gid)
    };

    view! {
        <div class="dd-card reveal nmc-form">
            <h3 class="adm-section-title">
                <Icon name=IconName::Clock size=16/>
                "جدولة إشعار لمرة واحدة"
            </h3>
            <input class="input" placeholder="عنوان الإشعار *"
                prop:value=move || title.get()
                on:input=move |ev| title.set(event_target_value(&ev))/>
            <textarea class="input" rows="3" placeholder="محتوى وتفاصيل الإشعار *"
                prop:value=move || body.get()
                on:input=move |ev| body.set(event_target_value(&ev))/>
            <div class="ast-ctl-row">
                <Select value=color options=color_opts() aria_label="اللون المميز"/>
                <Select value=audience options=audience_opts() aria_label="المستهدفون"/>
            </div>
            {move || {
                (audience.get() == "specific_user").then(|| view! {
                    <Select value=specific options=user_opts() aria_label="المستخدم المستهدف"/>
                })
            }}
            <div class="ast-ctl-row">
                <DateInput value=send_date label="تاريخ الإرسال"/>
                <input class="input ltr-token" type="time" aria-label="وقت الإرسال"
                    prop:value=move || send_time.get()
                    on:input=move |ev| send_time.set(event_target_value(&ev))/>
            </div>
            <button type="button" class="btn btn-primary"
                disabled=move || busy.get()
                on:click=move |_| schedule()>
                <Icon name=IconName::Clock size=14/>
                {move || if busy.get() { "جاري الجدولة…" } else { "جدولة الإشعار" }}
            </button>
        </div>
        // the scheduled list
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::Calendar size=16/>
                "الإشعارات المجدولة"
            </h3>
            {move || {
                let items = list();
                if items.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Clock hint="لا توجد إشعارات مجدولة لهذا الخورس."/>
                    }.into_any();
                }
                let confirm_del = confirm_del.clone();
                items.into_iter().map(move |n| {
                    let title = n.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let body = n.get("body").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let send_at = n.get("sendAt").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let sent = n.get("sent").and_then(|v| v.as_bool()).unwrap_or_default();
                    let audience = n.get("audience").and_then(|v| v.as_str()).unwrap_or("all").to_string();
                    let n2 = n.clone();
                    let confirm_del = confirm_del.clone();
                    view! {
                        <div class="nmc-row" class:sent=sent>
                            <span class="nmc-dot" data-tag=n.get("colorTag").and_then(|v| v.as_str()).unwrap_or("blue").to_string()></span>
                            <div class="nmc-row-main">
                                <p class="nmc-row-title">{title.clone()}</p>
                                <p class="adm-muted">{body.clone()}</p>
                                <span class="adm-muted ltr-token" dir="ltr">{send_at.clone()}</span>
                                <span class="adm-muted">" · "{audience_label(&audience)}</span>
                            </div>
                            {sent.then(|| view! { <span class="chip gold">"مُرسل ✓"</span> })}
                            {(!sent).then(move || {
                                let confirm_del = confirm_del.clone();
                                view! {
                                    <button type="button" class="adm-icon-btn" title="إلغاء الجدولة"
                                        on:click=move |_| confirm_del(n2.clone())>
                                        <Icon name=IconName::X size=14/>
                                    </button>
                                }
                            })}
                        </div>
                    }
                }).collect_view().into_any()
            }}
        </div>
        {move || {
            let msg = pending_del
                .get()
                .map(|n| {
                    let t = n.get("title").and_then(|v| v.as_str()).unwrap_or_default();
                    format!("إلغاء جدولة «{t}» ومنع إرساله؟")
                })
                .unwrap_or_default();
            view! {
                <ConfirmDialog open=confirm_open message=msg on_confirm=on_confirm.clone()/>
            }
        }}
    }
}

fn json_str(s: &str) -> serde_json::Value {
    serde_json::json!(s)
}

fn audience_label(aud: &str) -> String {
    super::instant::AUDIENCE_OPTS
        .iter()
        .find(|(v, _)| *v == aud)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| "الجميع".into())
}
