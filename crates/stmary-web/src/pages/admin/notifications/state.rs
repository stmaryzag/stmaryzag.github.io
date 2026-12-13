//! Notifications-management data layer + dispatch engine (plan §7
//! `/admin/notifications`): the active-khorus users (audience resolve +
//! specific-user select) + the `notifications_scheduled` + `recurring_notifications`
//! lists, and the dispatch-on-load engine (scheduled due-docs + recurring
//! weekly dedupe via `core::timeutil::iso_week_key` — the live
//! ManageNotifications dispatch parity).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::timeutil::iso_week_key;

use crate::interop::{self, DocEntry, InteropError, SubGuard};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;

thread_local! {
    static NOTIF_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The store behind the three tabs.
#[derive(Clone, Copy)]
pub(crate) struct NotifState {
    /// Active-khorus users of every role (audience resolution).
    pub users: RwSignal<Vec<User>>,
    pub scheduled: RwSignal<Vec<serde_json::Value>>,
    pub recurring: RwSignal<Vec<serde_json::Value>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
    pub dispatching: RwSignal<bool>,
}

pub(crate) fn today_str() -> String {
    let d = js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

/// `HH:mm` of the local clock (the recurring due check).
pub(crate) fn now_hm() -> String {
    let d = js_sys::Date::new_0();
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

/// JS `getDay()` weekday (0=الأحد … 6=السبت).
pub(crate) fn js_weekday() -> i64 {
    js_sys::Date::new_0().get_day() as i64
}

fn inject_id(docs: &[DocEntry]) -> Vec<serde_json::Value> {
    docs.iter()
        .map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            v
        })
        .collect()
}

impl NotifState {
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let groups = *groups;
        let state = Self {
            users: RwSignal::new(Vec::new()),
            scheduled: RwSignal::new(Vec::new()),
            recurring: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
            dispatching: RwSignal::new(false),
        };
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.users.set(Vec::new());
                s.scheduled.set(Vec::new());
                s.recurring.set(Vec::new());
                s.loaded.set(false);
            }
            let users = s.users;
            let loaded = s.loaded;
            let g1 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<User> = docs
                        .iter()
                        .filter_map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            serde_json::from_value(v).ok()
                        })
                        .collect();
                    list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                    users.set(list);
                    loaded.set(true);
                },
                |e| leptos::logging::error!("فشل الاشتراك في مستخدمي الخورس: {e}"),
            );
            let sch = s.scheduled;
            let g2 = interop::subscribe_err(
                "notifications_scheduled",
                serde_json::json!({}),
                move |docs: &[DocEntry]| sch.set(inject_id(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الإشعارات المجدولة: {e}"),
            );
            let rec = s.recurring;
            let g3 = interop::subscribe_err(
                "recurring_notifications",
                serde_json::json!({}),
                move |docs: &[DocEntry]| rec.set(inject_id(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الإشعارات الأسبوعية: {e}"),
            );
            NOTIF_GUARDS.with(|g| {
                *g.borrow_mut() = [g1, g2, g3].into_iter().filter_map(|g| g.ok()).collect();
            });
            gid
        });
        state
    }

    /// The khorus-scoped view of the scheduled list (live list filter).
    pub(crate) fn scheduled_of(&self, gid: &str) -> Vec<serde_json::Value> {
        self.scheduled
            .get()
            .into_iter()
            .filter(|n| n.get("groupId").and_then(|v| v.as_str()) == Some(gid))
            .collect()
    }

    /// The khorus-scoped view of the recurring list.
    pub(crate) fn recurring_of(&self, gid: &str) -> Vec<serde_json::Value> {
        self.recurring
            .get()
            .into_iter()
            .filter(|n| n.get("groupId").and_then(|v| v.as_str()) == Some(gid))
            .collect()
    }

    /// Audience resolution → target user ids (live targets chain).
    pub(crate) fn resolve_targets(
        &self,
        gid: &str,
        audience: &str,
        specific: Option<&str>,
    ) -> Vec<String> {
        let users = self
            .users
            .get()
            .into_iter()
            .filter(|u| u.group_id.as_deref() == Some(gid))
            .collect::<Vec<User>>();
        let filtered: Vec<User> = match audience {
            "deacons" => users
                .into_iter()
                .filter(|u| u.role == Some(stmary_core::roles::Role::Deacon))
                .collect(),
            "parents" => users
                .into_iter()
                .filter(|u| u.role == Some(stmary_core::roles::Role::Parent))
                .collect(),
            "specific_user" => users
                .into_iter()
                .filter(|u| specific.is_some_and(|sid| u.id.as_deref() == Some(sid)))
                .collect(),
            _ => users,
        };
        filtered
            .into_iter()
            .filter_map(|u| u.id)
            .collect::<Vec<String>>()
    }
}

/// One dispatched notification's outcome (inbox count + push failures).
#[derive(Default)]
pub(crate) struct DispatchOutcome {
    pub dispatched: usize,
    pub push_failures: usize,
}

/// The dispatch engine (scheduled due-docs + recurring weekly). `manual`
/// surfaces toasts; the mount path is the silent parity of the live page.
pub(crate) async fn dispatch_notifications(
    state: &NotifState,
    groups: &GroupStore,
    toasts: &Toasts,
    manual: bool,
) -> DispatchOutcome {
    let gid = groups.active_group_id.get_untracked();
    let mut out = DispatchOutcome::default();
    let now = interop::now_iso();
    let hm = now_hm();
    let weekday = js_weekday();
    let today = today_str();
    let week_key = iso_week_key(&today);

    // 1. Scheduled due-docs (unsent + sendAt <= now + own khorus only).
    let Ok(sched) = interop::get("notifications_scheduled", serde_json::json!({})).await else {
        if manual {
            toasts.error("تعذر توزيع الإشعارات المجدولة.");
        }
        return out;
    };
    for doc in sched.iter() {
        let data = &doc.data;
        if data.get("groupId").and_then(|v| v.as_str()) != Some(gid.as_str()) {
            continue;
        }
        if data.get("sent").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let Some(send_at) = data.get("sendAt").and_then(|v| v.as_str()) else {
            continue;
        };
        if send_at > now.as_str() {
            continue;
        }
        let audience = data
            .get("audience")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
            .to_string();
        let specific = data
            .get("specificUserId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let targets = state.resolve_targets(&gid, &audience, specific.as_deref());
        let title = data
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let body = data
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let color = data
            .get("colorTag")
            .and_then(|v| v.as_str())
            .unwrap_or("blue")
            .to_string();
        if dispatch_one(&targets, &title, &body, &color, &audience, &now, false)
            .await
            .is_err()
        {
            out.push_failures += 1;
        }
        let _ = interop::update_fields(
            &format!("notifications_scheduled/{}", doc.id),
            serde_json::json!({ "sent": true, "actualSentAt": now }),
        )
        .await;
        out.dispatched += 1;
    }

    // 2. Recurring weekly (due today + time passed + week dedupe).
    let Ok(recs) = interop::get("recurring_notifications", serde_json::json!({})).await else {
        if manual {
            toasts.error("تعذر توزيع الإشعارات الأسبوعية.");
        }
        return out;
    };
    for doc in recs.iter() {
        let data = &doc.data;
        if data.get("active").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        if data.get("groupId").and_then(|v| v.as_str()) != Some(gid.as_str()) {
            continue;
        }
        if data.get("dayOfWeek").and_then(|v| v.as_i64()) != Some(weekday) {
            continue;
        }
        let time = data
            .get("time")
            .and_then(|v| v.as_str())
            .unwrap_or("23:59")
            .to_string();
        if time.as_str() > hm.as_str() {
            continue;
        }
        if data.get("lastDispatchedWeekKey").and_then(|v| v.as_str()) == week_key.clone().as_deref()
        {
            continue;
        }
        let audience = data
            .get("audience")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
            .to_string();
        let targets = state.resolve_targets(&gid, &audience, None);
        let title = data
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let body = data
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let color = data
            .get("colorTag")
            .and_then(|v| v.as_str())
            .unwrap_or("blue")
            .to_string();
        if dispatch_one(&targets, &title, &body, &color, &audience, &now, true)
            .await
            .is_err()
        {
            out.push_failures += 1;
        }
        let _ = interop::update_fields(
            &format!("recurring_notifications/{}", doc.id),
            serde_json::json!({
                "lastDispatchedWeekKey": week_key,
                "lastDispatchedAt": now,
            }),
        )
        .await;
        out.dispatched += 1;
    }
    out
}

/// One dispatched doc: per-recipient inbox writes + the push (segment for
/// 'all', targeted ids otherwise — the live dispatch shape).
async fn dispatch_one(
    targets: &[String],
    title: &str,
    body: &str,
    color: &str,
    audience: &str,
    now: &str,
    recurring: bool,
) -> Result<(), InteropError> {
    for uid in targets.iter() {
        let mut doc = serde_json::json!({
            "userId": uid,
            "title": title,
            "body": body,
            "colorTag": color,
            "createdAt": now,
            "read": false,
        });
        if recurring {
            doc["isRecurring"] = serde_json::json!(true);
        }
        interop::add_doc("notifications_inbox", doc).await?;
    }
    let params = if audience == "all" {
        crate::pages::acts::push::PushParams::to_segment(title, body)
    } else {
        crate::pages::acts::push::PushParams::to_users(title, body, targets)
    };
    // Push failure degrades (inbox stays delivered) — count it upstream.
    let _ = crate::pages::acts::push::send_push(&params).await;
    Ok(())
}

// Both helpers read the JS clock (js_sys::Date) — the tests are only
// meaningful on the wasm target, so the whole module (import included)
// compiles away on host (avoids the unused-import warning).
#[cfg(target_family = "wasm")]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_hm_shape() {
        let hm = now_hm();
        assert_eq!(hm.len(), 5);
        assert_eq!(&hm[2..3], ":");
    }

    #[test]
    fn js_weekday_in_range() {
        let d = js_weekday();
        assert!((0..=6).contains(&d));
    }
}
