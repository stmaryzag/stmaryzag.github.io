//! Instant tab — the live instant-send form parity: title/body/colorTag +
//! audience (all / deacons / parents / specific user) → per-recipient
//! notifications_inbox addDoc + push via the server route with the live
//! Arabic outcome messages (recipients count / not-subscribed hint).

use std::sync::Arc;

use leptos::prelude::*;

use super::state::NotifState;
use crate::pages::acts::push::{send_push, PushParams};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

/// Audience options (shared with the scheduled tab).
pub(super) const AUDIENCE_OPTS: &[(&str, &str)] = &[
    ("all", "الجميع"),
    ("deacons", "الشمامسة"),
    ("parents", "أولياء الأمور"),
    ("specific_user", "مستخدم محدد"),
];

/// colorTag options (live select verbatim).
pub(super) const COLOR_OPTS: &[(&str, &str)] = &[
    ("blue", "أزرق (عادي)"),
    ("green", "أخضر (مكافأة)"),
    ("red", "أحمر (هام)"),
    ("yellow", "أصفر (تذكير)"),
];

pub(super) fn color_opts() -> Vec<(String, String)> {
    COLOR_OPTS
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

pub(super) fn audience_opts() -> Vec<(String, String)> {
    AUDIENCE_OPTS
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

#[component]
pub fn InstantTab(state: NotifState, groups: GroupStore, toasts: Toasts) -> impl IntoView {
    let title: RwSignal<String> = RwSignal::new(String::new());
    let body: RwSignal<String> = RwSignal::new(String::new());
    let color: RwSignal<String> = RwSignal::new("blue".into());
    let audience: RwSignal<String> = RwSignal::new("all".into());
    let specific: RwSignal<String> = RwSignal::new(String::new());
    let sending: RwSignal<bool> = RwSignal::new(false);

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

    let send = {
        let (state, groups, toasts) = (state, groups, toasts);
        Arc::new(move || {
            if sending.get() {
                return;
            }
            let t = title.get().trim().to_string();
            let b = body.get().trim().to_string();
            if t.is_empty() || b.is_empty() {
                toasts.error("يرجى كتابة عنوان ونص الإشعار أولاً.");
                return;
            }
            let aud = audience.get();
            let spec = specific.get();
            if aud == "specific_user" && spec.is_empty() {
                toasts.error("يرجى اختيار المستخدم المستهدف.");
                return;
            }
            sending.set(true);
            let gid = groups.active_group_id.get_untracked();
            let targets = state.resolve_targets(&gid, &aud, Some(spec.as_str()));
            let (state2, toasts2) = (state, toasts);
            let color2 = color.get();
            leptos::task::spawn_local(async move {
                let now = crate::interop::now_iso();
                let mut inbox_failed = 0usize;
                for uid in targets.iter() {
                    let doc = serde_json::json!({
                        "userId": uid,
                        "title": t.clone(),
                        "body": b.clone(),
                        "colorTag": color2,
                        "createdAt": now,
                        "read": false,
                    });
                    if crate::interop::add_doc("notifications_inbox", doc)
                        .await
                        .is_err()
                    {
                        inbox_failed += 1;
                    }
                }
                if targets.is_empty() {
                    toasts2.info("لا يوجد مستلمون مطابقون للجمهور المحدد في هذا الخورس.");
                    sending.set(false);
                    return;
                }
                let params = if aud == "all" {
                    PushParams::to_segment(&t, &b)
                } else {
                    PushParams::to_users(&t, &b, &targets)
                };
                let total = targets.len();
                let delivered = total - inbox_failed;
                match send_push(&params).await {
                    Ok(Some(receipt)) => {
                        if receipt.recipients == 0
                            || receipt
                                .errors
                                .iter()
                                .any(|e| e == "All included players are not subscribed")
                        {
                            toasts2.info(
                                "تم حفظ الإشعار بالصندوق، ولكن لم يوجد أجهزة مشتركة حالياً في OneSignal. يرجى تفعيل الإشعارات في الموبايل أولاً."
                                    .to_string(),
                            );
                        } else {
                            let count = if receipt.recipients > 0 {
                                format!("{} جهاز", receipt.recipients)
                            } else {
                                format!("{delivered} مستخدم")
                            };
                            toasts2.success(format!("تم إرسال الإشعار بنجاح لـ {count}! 🚀"));
                        }
                    }
                    Ok(_) => toasts2.success(format!(
                        "تم حفظ الإشعار في صندوق {delivered} مستخدم، لكن Push لم يصل لأي جهاز."
                    )),
                    Err(_) => toasts2.error(
                        "فشل إرسال الإشعار عبر الخادم — تم حفظه في الصناديق فقط.".to_string(),
                    ),
                }
                title.set(String::new());
                body.set(String::new());
                specific.set(String::new());
                audience.set("all".into());
                let _ = state2;
                sending.set(false);
            });
        })
    };

    view! {
        <div class="dd-card reveal nmc-form">
            <h3 class="adm-section-title">
                <Icon name=IconName::Send size=16/>
                "إرسال فوري"
            </h3>
            <input class="input" placeholder="عنوان الإشعار *"
                prop:value=move || title.get()
                on:input=move |ev| title.set(event_target_value(&ev))/>
            <textarea class="input" rows="4" placeholder="محتوى وتفاصيل الإشعار *"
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
            <button type="button" class="btn btn-primary"
                disabled=move || sending.get()
                on:click=move |_| send()>
                <Icon name=IconName::Send size=14/>
                {move || if sending.get() { "جاري الإرسال…" } else { "إرسال الإشعار الآن" }}
            </button>
        </div>
    }
}
