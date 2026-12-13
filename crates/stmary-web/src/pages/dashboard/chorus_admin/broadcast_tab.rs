//! Broadcast tab — ChorusAdminDashboard `broadcast` tab parity: audience
//! resolve (deacons / parents via `parentOfDeaconId` + legacy `p_<username>`
//! fallback / all = union), per-recipient notifications_inbox addDoc
//! (WITH groupId — the broadcast write shape), push
//! `{type:'chorus_broadcast',groupId,audience}` via the server route with
//! graceful Arabic degradation, the partial-failure count message, and the
//! log doc in the `notifications` collection.

use leptos::prelude::*;

use super::state::ChorusState;
use crate::interop;
use crate::pages::acts::push::{send_push, PushParams};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

#[component]
pub fn BroadcastTab(
    state: ChorusState,
    staff_id: String,
    staff_name: String,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let title: RwSignal<String> = RwSignal::new(String::new());
    let body: RwSignal<String> = RwSignal::new(String::new());
    let audience: RwSignal<String> = RwSignal::new("deacons".into());
    let sending: RwSignal<bool> = RwSignal::new(false);

    let audience_opts = vec![
        ("deacons".to_string(), "الشمامسة".to_string()),
        ("parents".to_string(), "أولياء الأمور".to_string()),
        (
            "all".to_string(),
            "الجميع (شمامسة + أولياء أمور)".to_string(),
        ),
    ];

    let send = move |_: leptos::ev::MouseEvent| {
        if sending.get() {
            return;
        }
        let t = title.get().trim().to_string();
        let b = body.get().trim().to_string();
        if t.is_empty() || b.is_empty() {
            toasts.error("يرجى إدخال عنوان ونص الإشعار.");
            return;
        }
        sending.set(true);
        let aud = audience.get();
        let gid = groups.active_group_id.get_untracked();
        let deacon_ids: Vec<String> = state
            .deacons
            .get()
            .iter()
            .filter_map(|d| d.id.clone())
            .collect();
        let parent_ids: Vec<String> = state
            .linked_parents()
            .iter()
            .filter_map(|p| p.id.clone())
            .collect();
        let mut recipient_ids: Vec<String> = match aud.as_str() {
            "parents" => parent_ids.clone(),
            "all" => {
                let mut all = deacon_ids.clone();
                all.extend(parent_ids.clone());
                all.sort();
                all.dedup();
                all
            }
            _ => deacon_ids.clone(),
        };
        recipient_ids.retain(|id| !id.is_empty());
        let audience_label = match aud.as_str() {
            "parents" => "ولي أمر",
            "all" => "مستلم",
            _ => "شماس",
        };
        let group_name = groups
            .find_untracked(&gid)
            .and_then(|g| g.name)
            .unwrap_or_else(|| "الخورس".into());
        let (sid, sname, state2, toasts2) = (staff_id.clone(), staff_name.clone(), state, toasts);
        let now = interop::now_iso();
        leptos::task::spawn_local(async move {
            if recipient_ids.is_empty() {
                toasts2.info(if aud == "parents" {
                    "لا يوجد أولياء أمور مرتبطون بشمامسة هذا الخورس لإرسال الإشعار لهم.".to_string()
                } else {
                    "لا يوجد شمامسة في هذا الخورس لإرسال الإشعار لهم.".to_string()
                });
                sending.set(false);
                return;
            }
            // Push via the server route (data payload per plan §7).
            let params = PushParams {
                title: t.clone(),
                body: b.clone(),
                external_user_ids: recipient_ids.clone(),
                data: Some(serde_json::json!({
                    "type": "chorus_broadcast",
                    "groupId": gid,
                    "audience": aud,
                })),
                ..PushParams::default()
            };
            let push_res = send_push(&params).await;
            // Per-recipient inbox writes (WITH groupId — broadcast shape),
            // counting failures for the partial-failure message.
            let mut inbox_failed = 0usize;
            for uid in recipient_ids.iter() {
                let doc = serde_json::json!({
                    "userId": uid,
                    "title": t,
                    "body": b,
                    "colorTag": "blue",
                    "read": false,
                    "createdAt": now,
                    "groupId": gid,
                });
                if interop::add_doc("notifications_inbox", doc).await.is_err() {
                    inbox_failed += 1;
                }
            }
            let total = recipient_ids.len();
            let delivered = total - inbox_failed;
            // Log to the `notifications` broadcast collection.
            let log = serde_json::json!({
                "type": "chorus_broadcast",
                "title": t,
                "body": b,
                "audience": aud,
                "groupId": gid,
                "recipientCount": total,
                "sentBy": sid,
                "sentByName": sname,
                "createdAt": now,
            });
            let _ = interop::add_doc("notifications", log).await;
            let count_phrase = if inbox_failed > 0 {
                format!("{delivered} من {total}")
            } else {
                format!("{total}")
            };
            match push_res {
                Ok(Some(_)) => toasts2.success(format!(
                    "تم إرسال الإشعار إلى {count_phrase} {audience_label} في {group_name} 🔔"
                )),
                Ok(_) => toasts2.success(format!(
                    "تم حفظ الإشعار لـ {count_phrase} {audience_label} (قد يتأخر وصول الإشعار الفوري)."
                )),
                Err(_) => toasts2.error(
                    "تعذّر إرسال الإشعار الفوري — تم حفظه في صندوق المستلمين فقط.".to_string(),
                ),
            }
            title.set(String::new());
            body.set(String::new());
            audience.set("deacons".into());
            let _ = state2;
            sending.set(false);
        });
    };

    view! {
        <div class="dd-card reveal">
            <h3 class="adm-section-title">
                <Icon name=IconName::Send size=16/>
                "بث إشعار للخورس"
            </h3>
            <input class="input" placeholder="عنوان الإشعار *"
                prop:value=move || title.get()
                on:input=move |ev| title.set(event_target_value(&ev))/>
            <textarea class="input" rows="4" placeholder="نص الإشعار *"
                prop:value=move || body.get()
                on:input=move |ev| body.set(event_target_value(&ev))/>
            <Select value=audience options=audience_opts aria_label="الجمهور"/>
            <button type="button" class="btn btn-primary"
                disabled=move || sending.get()
                on:click=send.clone()>
                <Icon name=IconName::Send size=14/>
                {move || if sending.get() { "جاري الإرسال…" } else { "إرسال الإشعار" }}
            </button>
        </div>
    }
}
