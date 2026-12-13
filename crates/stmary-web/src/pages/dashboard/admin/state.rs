//! AdminDashboard data layer — the reactive store + the live Firestore
//! listener set (live AdminDashboard.tsx scopes): `users` / `points_log` /
//! `attendance_records` / `subscriptions` (month-scoped + strict khorus
//! client filter) / `registration_requests` (pending) — all scoped to the
//! ACTIVE khorus (the header chips re-scope on switch, live parity). Pure
//! derivations (present-today set, paid set, top-3 XP, inactive-14d, birthday
//! split, filtered members) are plain fns over the snapshots, called from
//! view closures (§5.2: XP computed from points_log; the users cache is
//! fallback-only for other deacons). The no-signal pure helpers
//! (`RoleFilter`, role order, birthday split) live in `derive.rs` (the
//! ≤400-non-test-line budget split).

use std::cell::RefCell;
use std::collections::HashSet;

use leptos::prelude::*;

use stmary_core::gamification::compute_total_xp;
use stmary_core::model::activity::{AttendanceRecord, PointLog, Subscription};
use stmary_core::model::request::RegistrationRequest;
use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::interop::{self, DocEntry, SubGuard};
use crate::pages::dashboard::deacon::{now_epoch_ms, now_local_date};

use super::derive::{date_ms, full_name, role_order, split_birthdays, RoleFilter};

/// 14 days in ms (the "inactive" alert window — live parity).
const FORTNIGHT_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// Members table hard cap (live parity — full list in ManageUsers, D1b).
pub const MEMBERS_CAP: usize = 100;

/// The reactive admin-dashboard store (all `RwSignal`s → `Copy`).
#[derive(Clone, Copy)]
pub struct AdminState {
    /// Effective khorus (re-scoped when the chips switch).
    pub group_id: RwSignal<String>,
    pub users: RwSignal<Vec<User>>,
    pub points_log: RwSignal<Vec<PointLog>>,
    pub attendance: RwSignal<Vec<AttendanceRecord>>,
    pub subscriptions: RwSignal<Vec<Subscription>>,
    pub requests: RwSignal<Vec<RegistrationRequest>>,
    /// Visible error banner text ("" = none) — live `dashboardError`.
    pub error: RwSignal<String>,
    /// True once the users listener delivered its first snapshot.
    pub loaded: RwSignal<bool>,
    pub today: RwSignal<String>,
    pub month_key: RwSignal<String>,
}

thread_local! {
    /// Page listener guards — swapped by the re-scope effect (Drop unsubs,
    /// §3.2); the thread lives as long as the page.
    static ADMIN_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

impl AdminState {
    /// Creates the store for a signed-in staff user + effective khorus and
    /// installs the listener set.
    pub fn start(user: &User, effective_group: &str) -> Self {
        let today = now_local_date();
        let month_key = today.get(..7).unwrap_or("1970-01").to_string();
        let state = Self {
            group_id: RwSignal::new(effective_group.to_string()),
            users: RwSignal::new(Vec::new()),
            points_log: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            subscriptions: RwSignal::new(Vec::new()),
            requests: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
            today: RwSignal::new(today),
            month_key: RwSignal::new(month_key),
        };
        let _ = user; // uid travels via handlers, not the store
        state.install();
        state
    }

    /// Re-scope on khorus switch: clear stale cross-khorus data + swap the
    /// listener set (old guards Drop → unsub).
    pub fn reinstall(&self, gid: &str) {
        if gid == self.group_id.get_untracked() {
            return;
        }
        self.group_id.set(gid.to_string());
        self.error.set(String::new());
        self.users.set(Vec::new());
        self.points_log.set(Vec::new());
        self.attendance.set(Vec::new());
        self.subscriptions.set(Vec::new());
        self.requests.set(Vec::new());
        self.install();
    }

    fn install(&self) {
        let gid = self.group_id.get_untracked();
        let month = self.month_key.get_untracked();
        let guards = vec![
            listen(
                *self,
                "users",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                self.users,
                |_: &User| String::new(),
                "تعذّر تحميل بيانات المستخدمين — تحقق من الصلاحيات والاتصال.",
                Some(self.loaded),
            ),
            listen(
                *self,
                "points_log",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                self.points_log,
                |l: &PointLog| l.date.clone().unwrap_or_default(),
                "تعذّر تحميل سجل النقاط.",
                None,
            ),
            listen(
                *self,
                "attendance_records",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                self.attendance,
                |a: &AttendanceRecord| a.date.clone().unwrap_or_default(),
                "تعذّر تحميل سجل الحضور.",
                None,
            ),
            listen_subscriptions(*self, &month, &gid),
            listen(
                *self,
                "registration_requests",
                serde_json::json!({ "wheres": [["groupId", "==", gid], ["status", "==", "pending"]] }),
                self.requests,
                |r: &RegistrationRequest| r.created_at.clone().unwrap_or_default(),
                "تعذّر تحميل طلبات التسجيل.",
                None,
            ),
        ];
        ADMIN_GUARDS.with(|g| *g.borrow_mut() = guards);
    }

    // ---- pure derivations (live parity) ----

    /// Deacons of the active khorus.
    pub fn deacons(&self) -> Vec<User> {
        self.users
            .get()
            .into_iter()
            .filter(|u| u.role == Some(Role::Deacon))
            .collect()
    }

    /// Deacon ids with an attendance record today (date prefix match).
    pub fn present_today_ids(&self) -> HashSet<String> {
        let today = self.today.get();
        self.attendance
            .get()
            .into_iter()
            .filter(|a| a.date.as_deref().unwrap_or_default().starts_with(&today))
            .filter_map(|a| a.deacon_id)
            .collect()
    }

    /// Deacon ids with a PAID subscription this month.
    pub fn paid_sub_ids(&self) -> HashSet<String> {
        self.subscriptions
            .get()
            .into_iter()
            .filter(|s| s.paid.unwrap_or(false))
            .filter_map(|s| s.deacon_id)
            .collect()
    }

    /// Unpaid subscriptions this month (live alert math).
    pub fn unpaid_count(&self) -> usize {
        let subs = self.subscriptions.get();
        let paid = subs.iter().filter(|s| s.paid.unwrap_or(false)).count();
        subs.len().saturating_sub(paid)
    }

    /// Deacons with no attendance in the last 14 days (live alert math).
    pub fn inactive_deacon_count(&self) -> usize {
        let cutoff = now_epoch_ms() - FORTNIGHT_MS;
        let recent: HashSet<String> = self
            .attendance
            .get()
            .into_iter()
            .filter_map(|a| {
                let ts = date_ms(a.date.as_deref()).or_else(|| date_ms(a.timestamp.as_deref()));
                ts.is_some_and(|t| t >= cutoff)
                    .then_some(a.deacon_id)
                    .flatten()
            })
            .collect();
        self.deacons()
            .into_iter()
            .filter(|d| !recent.contains(d.id.as_deref().unwrap_or_default()))
            .count()
    }

    /// Top-3 XP podium (computeTotalXP parity — positives-only sum).
    pub fn top3(&self) -> Vec<(User, i64)> {
        let logs = self.points_log.get();
        let mut list: Vec<(User, i64)> = self
            .deacons()
            .into_iter()
            .map(|d| {
                let mine: Vec<PointLog> = logs
                    .iter()
                    .filter(|l| l.deacon_id.as_deref() == d.id.as_deref())
                    .cloned()
                    .collect();
                (d, compute_total_xp(&mine))
            })
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(role_order(&a.0).cmp(&role_order(&b.0))));
        list.truncate(3);
        list
    }

    /// Today + upcoming-7-day birthdays of the active khorus deacons (the
    /// live split logic verbatim: same-month upcoming only).
    pub fn split_birthdays(&self) -> (Vec<User>, Vec<User>) {
        split_birthdays(&self.deacons(), &self.today.get())
    }

    /// Full display name of a user id (fallback "شماس").
    pub fn user_name(&self, uid: &str) -> String {
        self.users
            .get()
            .into_iter()
            .find(|u| u.id.as_deref() == Some(uid))
            .and_then(|u| u.full_name)
            .unwrap_or_else(|| "شماس".into())
    }

    /// Filtered + sorted members table page (role filter → search → role
    /// order → name order → 100-row cap).
    pub fn filtered_members(&self, term: &str, role: RoleFilter) -> Vec<User> {
        let term = term.trim().to_lowercase();
        let mut list: Vec<User> = self
            .users
            .get()
            .into_iter()
            .filter(|u| role.matches(u))
            .filter(|u| {
                if term.is_empty() {
                    true
                } else {
                    u.full_name
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
                        || u.username
                            .as_deref()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&term)
                }
            })
            .collect();
        // Byte-wise name order (the live `localeCompare('ar')` has no std
        // equivalent; deterministic + stable for Arabic strings).
        list.sort_by(|a, b| {
            role_order(a)
                .cmp(&role_order(b))
                .then_with(|| full_name(a).cmp(&full_name(b)))
        });
        list.truncate(MEMBERS_CAP);
        list
    }
}

/// Generic collection listener → typed signal (id injected, date-desc sort,
/// visible Arabic error on failure — live `dashboardError` parity).
fn listen<T, F>(
    state: AdminState,
    coll: &'static str,
    opts: serde_json::Value,
    field: RwSignal<Vec<T>>,
    date_of: F,
    err_msg: &'static str,
    flag: Option<RwSignal<bool>>,
) -> SubGuard
where
    T: serde::de::DeserializeOwned + Send + Sync + 'static,
    F: Fn(&T) -> String + 'static,
{
    match interop::subscribe_err(
        coll,
        opts,
        move |docs: &[DocEntry]| {
            let mut list: Vec<T> = docs
                .iter()
                .filter_map(|d| {
                    let mut v = d.data.clone();
                    if let Some(map) = v.as_object_mut() {
                        map.insert("id".into(), serde_json::json!(d.id));
                    }
                    serde_json::from_value(v).ok()
                })
                .collect();
            list.sort_by_key(|item| std::cmp::Reverse(date_of(item)));
            field.set(list);
            if let Some(f) = flag {
                f.set(true);
            }
        },
        move |_| state.error.set(err_msg.to_string()),
    ) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
            state.error.set(err_msg.to_string());
            SubGuard::none()
        }
    }
}

/// Subscriptions listener: month-scoped query + STRICT khorus client filter
/// (the live two-step — no compound index needed).
fn listen_subscriptions(state: AdminState, month: &str, gid: &str) -> SubGuard {
    let gid = gid.to_string();
    let err_msg: &'static str = "تعذّر تحميل الاشتراكات الشهرية.";
    match interop::subscribe_err(
        "subscriptions",
        serde_json::json!({ "wheres": [["monthKey", "==", month]] }),
        move |docs: &[DocEntry]| {
            let list: Vec<Subscription> = docs
                .iter()
                .filter(|d| d.data.get("groupId").and_then(|v| v.as_str()) == Some(gid.as_str()))
                .filter_map(|d| {
                    let mut v = d.data.clone();
                    if let Some(map) = v.as_object_mut() {
                        map.insert("id".into(), serde_json::json!(d.id));
                    }
                    serde_json::from_value(v).ok()
                })
                .collect();
            state.subscriptions.set(list);
        },
        move |_| state.error.set(err_msg.to_string()),
    ) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في الاشتراكات الشهرية: {e}");
            state.error.set(err_msg.to_string());
            SubGuard::none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_re_exported_from_state_module() {
        // The split keeps every `super::state::*` path the views rely on.
        let _: Vec<(String, String)> = RoleFilter::options();
        assert_eq!(MEMBERS_CAP, 100);
    }
}
