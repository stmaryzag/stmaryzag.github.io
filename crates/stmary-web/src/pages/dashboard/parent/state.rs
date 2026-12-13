//! ParentDashboard data layer — the reactive store + live Firestore
//! subscriptions (live `ParentDashboard.tsx` listener set). READ-ONLY by
//! design (plan §7: "parents never write" — the only write is the one-time
//! legacy `p_<username>` re-link, same shape as ProtectedRoute's groupId
//! auto-assign). Child resolution: `parentOfDeaconId` → else the legacy
//! `p_<username>` username search.

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::gamification::Streak;
use stmary_core::model::activity::{AttendanceRecord, PointLog, Subscription};
use stmary_core::model::quiz::QuizSubmission;
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};

use super::super::deacon::now_local_date;

thread_local! {
    /// The parent-dashboard listener guards (single parent dashboard is alive
    /// at a time — CSR single thread). Swapped by the install effect.
    static PARENT_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The reactive parent-dashboard store (all `RwSignal`s; raw snapshots keep
/// the live app's query scopes).
#[derive(Clone, Copy)]
pub struct ParentState {
    // ---- resolution ----
    /// The linked child deacon id (parentOfDeaconId / legacy p_<username>).
    pub child_id: RwSignal<Option<String>>,
    /// Child deacon doc (None until the listener delivers).
    pub child: RwSignal<Option<User>>,
    /// Child's groupId ('' until known).
    pub child_group: RwSignal<String>,
    /// The assigned servant (assistant) user doc, one-shot.
    pub assistant: RwSignal<Option<User>>,
    // ---- raw snapshots (group-scoped once the child group is known) ----
    pub points_log: RwSignal<Vec<PointLog>>,
    pub group_log: RwSignal<Vec<PointLog>>,
    pub attendance: RwSignal<Vec<AttendanceRecord>>,
    pub submissions: RwSignal<Vec<QuizSubmission>>,
    pub deacons: RwSignal<Vec<User>>,
    /// Current-month subscription doc.
    pub subscription: RwSignal<Option<Subscription>>,
    /// One-shot last-6-months payment history (desc).
    pub history: RwSignal<Vec<Subscription>>,
    // ---- derived (refresh effect in derive.rs) ----
    pub total_xp: RwSignal<i64>,
    pub month_points: RwSignal<i64>,
    pub streak: RwSignal<Streak>,
    pub attendance_rate: RwSignal<i64>,
    pub child_rank: RwSignal<u32>,
    pub leaderboard_len: RwSignal<u32>,
    pub unlocked_ids: RwSignal<Vec<String>>,
    // ---- first-load flags ----
    pub got_child: RwSignal<bool>,
    pub got_log: RwSignal<bool>,
    pub got_deacons: RwSignal<bool>,
    // ---- mount constants ----
    pub today: RwSignal<String>,
    pub month_key: RwSignal<String>,
}

impl ParentState {
    /// Resolves the child then installs the listener set.
    pub fn start(parent: &User) -> Self {
        let today = now_local_date();
        let state = Self {
            child_id: RwSignal::new(parent.parent_of_deacon_id.clone()),
            child: RwSignal::new(None),
            child_group: RwSignal::new(String::new()),
            assistant: RwSignal::new(None),
            points_log: RwSignal::new(Vec::new()),
            group_log: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            submissions: RwSignal::new(Vec::new()),
            deacons: RwSignal::new(Vec::new()),
            subscription: RwSignal::new(None),
            history: RwSignal::new(Vec::new()),
            total_xp: RwSignal::new(0),
            month_points: RwSignal::new(0),
            streak: RwSignal::new(Streak::default()),
            attendance_rate: RwSignal::new(0),
            child_rank: RwSignal::new(0),
            leaderboard_len: RwSignal::new(0),
            unlocked_ids: RwSignal::new(Vec::new()),
            got_child: RwSignal::new(false),
            got_log: RwSignal::new(false),
            got_deacons: RwSignal::new(false),
            month_key: RwSignal::new(today.get(..7).unwrap_or("1970-01").to_string()),
            today: RwSignal::new(today),
        };
        state.resolve_legacy(parent);
        state.install_effect();
        state.fetch_history();
        state
    }

    /// True once the load-critical data has arrived.
    pub fn loaded(&self) -> bool {
        self.got_child.get() && self.got_log.get() && self.got_deacons.get()
    }

    /// Live `p_<username>` legacy resolution: search the deacon by the
    /// username suffix, then persist the link (one-time data-repair write —
    /// the same shape as ProtectedRoute's missing-groupId auto-assign).
    fn resolve_legacy(&self, parent: &User) {
        if self.child_id.get_untracked().is_some() {
            return;
        }
        let Some(username) = parent.username.as_deref() else {
            return;
        };
        let Some(deacon_username) = username.strip_prefix("p_") else {
            return;
        };
        if deacon_username.is_empty() {
            return;
        }
        // Owned BEFORE the spawn (the async block must be 'static).
        let deacon_username = deacon_username.to_string();
        let child_id = self.child_id;
        let parent_uid = parent.id.clone().unwrap_or_default();
        leptos::task::spawn_local(async move {
            let found = interop::get(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "deacon"], ["username", "==", deacon_username]] }),
            )
            .await;
            if let Ok(list) = found {
                if let Some(entry) = list.first() {
                    child_id.set(Some(entry.id.clone()));
                    if !parent_uid.is_empty() {
                        // One-time re-link write (live updateDoc parity).
                        let _ = interop::set_doc(
                            &format!("users/{parent_uid}"),
                            serde_json::json!({ "parentOfDeaconId": entry.id }),
                            true,
                        )
                        .await;
                    }
                }
            }
        });
    }

    /// Installs the listener effect: child doc (as soon as resolved) + the
    /// group-scoped set (once the child's groupId is known). Guard swap →
    /// Drop → unsub (§3.2).
    fn install_effect(&self) {
        let state = *self;
        Effect::new(move |_| {
            let child_id = state.child_id.get();
            let gid = state.child_group.get();
            let mut guards: Vec<SubGuard> = Vec::new();
            if let Some(cid) = child_id.clone().filter(|c| !c.is_empty()) {
                guards.push(listen_child_doc(&state, &cid));
                if !gid.is_empty() {
                    guards.extend(group_scoped_guards(&state, &cid, &gid));
                }
            }
            PARENT_GUARDS.with(|g| *g.borrow_mut() = guards);
        });
    }

    /// One-shot last-6-months subscription history (live `lastNMonthKeys(6)`
    /// getDoc fan-out, sorted monthKey-desc).
    fn fetch_history(&self) {
        let state = *self;
        Effect::new(move |prev: Option<Option<String>>| {
            let cid = state.child_id.get();
            if prev != Some(cid.clone()) {
                if let Some(cid2) = cid.clone().filter(|c| !c.is_empty()) {
                    let month_keys = last_month_keys(&state.today.get_untracked(), 6);
                    leptos::task::spawn_local(async move {
                        let mut records: Vec<Subscription> = Vec::new();
                        for mk in month_keys {
                            let path = format!("subscriptions/{cid2}_{mk}");
                            if let Ok(Some(entry)) = interop::get_doc(&path).await {
                                if let Ok(mut s) =
                                    serde_json::from_value::<Subscription>(entry.data)
                                {
                                    s.month_key = s.month_key.or(Some(mk));
                                    records.push(s);
                                }
                            }
                        }
                        records.sort_by_key(|s| {
                            std::cmp::Reverse(s.month_key.clone().unwrap_or_default())
                        });
                        state.history.set(records);
                    });
                }
            }
            cid
        });
    }
}

/// "YYYY-MM" month keys of the last `n` months (oldest first).
pub fn last_month_keys(today: &str, n: usize) -> Vec<String> {
    let Some((y, m, _)) = stmary_core::timeutil::parse_date(today) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in (0..n).rev() {
        // month 1..=12 → 0-based month index arithmetic with carry.
        let total = y as i64 * 12 + (m as i64 - 1) - i as i64;
        let yy = total.div_euclid(12) as i32;
        let mm = total.rem_euclid(12) as u32 + 1;
        if let Some(key) = stmary_core::timeutil::format_date(yy, mm, 1) {
            out.push(key.get(..7).unwrap_or_default().to_string());
        }
    }
    out
}

/// Child user-doc listener → child + childGroup + assistant one-shot.
fn listen_child_doc(state: &ParentState, cid: &str) -> SubGuard {
    let child_s = state.child;
    let group_s = state.child_group;
    let assistant_s = state.assistant;
    let got_child = state.got_child;
    match interop::subscribe_doc(&format!("users/{cid}"), move |doc: Option<DocEntry>| {
        got_child.set(true);
        let Some(doc) = doc else {
            child_s.set(None);
            return;
        };
        let Ok(mut user) = serde_json::from_value::<User>(doc.data) else {
            return;
        };
        let assistant_id = user.assigned_assistant_id.clone();
        user.id = Some(doc.id.clone());
        let group = user.group_id.clone().unwrap_or_default();
        child_s.set(Some(user));
        // Only notify when the group actually changes (prevents listener churn).
        if group_s.get() != group {
            group_s.set(group);
        }
        // Re-fetch the assigned servant when the link is set (one-shot).
        leptos::task::spawn_local(async move {
            match assistant_id.filter(|a| !a.is_empty()) {
                Some(aid) => {
                    if let Ok(Some(entry)) = interop::get_doc(&format!("users/{aid}")).await {
                        assistant_s.set(serde_json::from_value(entry.data).ok());
                    }
                }
                None => assistant_s.set(None),
            }
        });
    }) {
        Ok(g) => g,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في بيانات الابن: {e}");
            SubGuard::none()
        }
    }
}

/// The group-scoped listener set (live order 1-6).
fn group_scoped_guards(state: &ParentState, cid: &str, gid: &str) -> Vec<SubGuard> {
    vec![
        // 1) child points_log (XP source of truth, group-scoped).
        listen_vec(
            "points_log",
            serde_json::json!({ "wheres": [["deaconId", "==", cid], ["groupId", "==", gid]] }),
            state.points_log,
            |l: &PointLog| l.date.clone().unwrap_or_default(),
            Some(state.got_log),
        ),
        // 2) whole-group points_log (leaderboard month totals).
        listen_vec(
            "points_log",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            state.group_log,
            |l: &PointLog| l.date.clone().unwrap_or_default(),
            None,
        ),
        // 3) child attendance (group-scoped).
        listen_vec(
            "attendance_records",
            serde_json::json!({ "wheres": [["deaconId", "==", cid], ["groupId", "==", gid]] }),
            state.attendance,
            |r: &AttendanceRecord| r.date.clone().unwrap_or_default(),
            None,
        ),
        // 4) child quiz submissions.
        listen_vec(
            "quiz_submissions",
            serde_json::json!({ "wheres": [["deaconId", "==", cid]] }),
            state.submissions,
            |s: &QuizSubmission| s.submitted_at.clone().unwrap_or_default(),
            None,
        ),
        // 5) group deacons (leaderboard roster).
        listen_vec(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
            state.deacons,
            |_: &User| String::new(),
            Some(state.got_deacons),
        ),
        // 6) current-month subscription doc (live status).
        listen_subscription_doc(state, cid),
    ]
}

/// Collection listener → typed signal (parse-tolerant, date-desc sort) —
/// the shared shape from the deacon state (id injected for User rows).
fn listen_vec<T, F>(
    coll: &str,
    opts: serde_json::Value,
    field: RwSignal<Vec<T>>,
    date_of: F,
    flag: Option<RwSignal<bool>>,
) -> SubGuard
where
    T: serde::de::DeserializeOwned + Send + Sync + 'static,
    F: Fn(&T) -> String + 'static,
{
    match interop::subscribe(coll, opts, move |docs: &[DocEntry]| {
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
    }) {
        Ok(g) => g,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
            SubGuard::none()
        }
    }
}

fn listen_subscription_doc(state: &ParentState, cid: &str) -> SubGuard {
    let sub_s = state.subscription;
    let path = format!("subscriptions/{cid}_{}", state.month_key.get_untracked());
    match interop::subscribe_doc(&path, move |doc: Option<DocEntry>| {
        sub_s.set(doc.and_then(|d| serde_json::from_value(d.data).ok()));
    }) {
        Ok(g) => g,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في حالة الاشتراك الشهري: {e}");
            SubGuard::none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_keys_last_six_with_carry() {
        // Mid-year: 2026-06 → [2026-01..2026-06].
        let keys = last_month_keys("2026-06-15", 6);
        assert_eq!(keys.len(), 6);
        assert_eq!(keys.first().map(String::as_str), Some("2026-01"));
        assert_eq!(keys.last().map(String::as_str), Some("2026-06"));
        // Year boundary carry: 2026-02 → back into 2025.
        let keys = last_month_keys("2026-02-01", 6);
        assert_eq!(keys.first().map(String::as_str), Some("2025-09"));
        assert_eq!(keys.last().map(String::as_str), Some("2026-02"));
        // Unparseable date → empty.
        assert!(last_month_keys("junk", 6).is_empty());
    }
}
