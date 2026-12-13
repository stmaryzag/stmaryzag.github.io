//! DeaconDashboard data layer — the reactive store + the live Firestore
//! subscriptions (live `DeaconDashboard.tsx` listener set, §5.2 semantics:
//! XP computed from points_log; `users.totalXP/currentLevel` are a derived
//! cache). Sub-tab views read the signals; the derived-signal refresh lives
//! in `derive.rs`.

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::gamification::{BadgeCheckContext, Streak};
use stmary_core::model::activity::{ActivityType, AttendanceRecord, PointLog, Subscription};
use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::competition::{
    GroupCompetition, GroupCompetitionParticipant, MonthlyWinner,
};
use stmary_core::model::group::SystemSettings;
use stmary_core::model::notification::InboxNotification;
use stmary_core::model::quiz::{Quiz, QuizSubmission};
use stmary_core::model::study::StudyMaterial;
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};

/// Browser-local "today" as "YYYY-MM-DD" (live `new Date()` behavior — local
/// calendar, not UTC).
pub fn now_local_date() -> String {
    let d = js_sys::Date::new_0();
    stmary_core::timeutil::format_date(d.get_full_year() as i32, d.get_month() + 1, d.get_date())
        .unwrap_or_else(|| stmary_core::timeutil::date_from_epoch_ms(now_epoch_ms()))
}

/// Epoch milliseconds now (the compute_streak clock injection point).
pub fn now_epoch_ms() -> i64 {
    js_sys::Date::now() as i64
}

/// The reactive deacon-dashboard store. All fields are `RwSignal`s so tab
/// views re-render from any listener tick; raw snapshots keep the live app's
/// query scopes (my log / group log / my attendance / group deacons…).
#[derive(Clone, Copy)]
pub struct DeaconState {
    pub uid: RwSignal<String>,
    pub group_id: RwSignal<String>,
    // --- raw snapshots ---
    pub points_log: RwSignal<Vec<PointLog>>,
    pub group_log: RwSignal<Vec<PointLog>>,
    pub attendance: RwSignal<Vec<AttendanceRecord>>,
    pub subscription: RwSignal<Option<Subscription>>,
    pub activities: RwSignal<Vec<ActivityType>>,
    pub afetqad: RwSignal<Vec<AfetqadAssignment>>,
    pub quizzes: RwSignal<Vec<Quiz>>,
    pub submissions: RwSignal<Vec<QuizSubmission>>,
    pub materials: RwSignal<Vec<StudyMaterial>>,
    pub deacons: RwSignal<Vec<User>>,
    pub winners: RwSignal<Vec<MonthlyWinner>>,
    pub competitions: RwSignal<Vec<GroupCompetition>>,
    pub participants: RwSignal<Vec<GroupCompetitionParticipant>>,
    /// My UNREAD inbox cards (`userId == me AND read == false` — the §9.3
    /// moment banners' source: 'transfer' welcome + isAward podium).
    pub inbox: RwSignal<Vec<InboxNotification>>,
    pub settings: RwSignal<Option<SystemSettings>>,
    pub call_points: RwSignal<i64>,
    // --- derived (refresh effect in derive.rs) ---
    pub total_xp: RwSignal<i64>,
    pub month_points: RwSignal<i64>,
    pub streak: RwSignal<Streak>,
    pub attendance_pct: RwSignal<i64>,
    pub quizzes_passed: RwSignal<i64>,
    pub unlocked_ids: RwSignal<Vec<String>>,
    pub badge_ctx: RwSignal<BadgeCheckContext>,
    pub month_rank: RwSignal<(u32, u32)>,
    pub badges_count: RwSignal<i64>,
    // --- one-shot moment flags (rank-up / badge / welcome) ---
    pub rank_checked: RwSignal<bool>,
    pub badges_checked: RwSignal<bool>,
    pub welcome_checked: RwSignal<bool>,
    // --- first-load flags (skeleton → content) ---
    pub got_points: RwSignal<bool>,
    pub got_deacons: RwSignal<bool>,
    // --- mount constants (signal-wrapped so the whole store stays `Copy`
    // — every view closure captures an independent copy) ---
    pub today: RwSignal<String>,
    pub month_key: RwSignal<String>,
    pub birthday_today: RwSignal<bool>,
}

thread_local! {
    /// The live dashboard listener guards (single deacon dashboard is alive
    /// at a time — CSR single thread). `install()` swaps the set (old
    /// guards Drop → unsub, §3.2); the thread lives as long as the tab.
    static DASHBOARD_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

impl DeaconState {
    /// Creates the store for a signed-in deacon and installs the listener
    /// set (guards live in a signal: re-run swaps them, Drop unsubs — §3.2).
    pub fn start(user: &User, effective_group: &str) -> Self {
        let today = now_local_date();
        let month_key = today.get(..7).unwrap_or("1970-01").to_string();
        let state = Self {
            uid: RwSignal::new(user.id.clone().unwrap_or_default()),
            group_id: RwSignal::new(effective_group.to_string()),
            points_log: RwSignal::new(Vec::new()),
            group_log: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            subscription: RwSignal::new(None),
            activities: RwSignal::new(Vec::new()),
            afetqad: RwSignal::new(Vec::new()),
            quizzes: RwSignal::new(Vec::new()),
            submissions: RwSignal::new(Vec::new()),
            materials: RwSignal::new(Vec::new()),
            deacons: RwSignal::new(Vec::new()),
            winners: RwSignal::new(Vec::new()),
            competitions: RwSignal::new(Vec::new()),
            participants: RwSignal::new(Vec::new()),
            inbox: RwSignal::new(Vec::new()),
            settings: RwSignal::new(None),
            call_points: RwSignal::new(50),
            total_xp: RwSignal::new(0),
            month_points: RwSignal::new(0),
            streak: RwSignal::new(Streak::default()),
            attendance_pct: RwSignal::new(0),
            quizzes_passed: RwSignal::new(0),
            unlocked_ids: RwSignal::new(Vec::new()),
            badge_ctx: RwSignal::new(BadgeCheckContext::default()),
            month_rank: RwSignal::new((0, 0)),
            badges_count: RwSignal::new(0),
            rank_checked: RwSignal::new(false),
            badges_checked: RwSignal::new(false),
            welcome_checked: RwSignal::new(false),
            got_points: RwSignal::new(false),
            got_deacons: RwSignal::new(false),
            month_key: RwSignal::new(month_key),
            birthday_today: RwSignal::new(birthday_is_today(user.birth_date.as_deref(), &today)),
            today: RwSignal::new(today),
        };
        state.install();
        state
    }

    /// True once the two load-critical listeners have delivered first data.
    pub fn loaded(&self) -> bool {
        self.got_points.get() && self.got_deacons.get()
    }

    fn install(&self) {
        let uid = self.uid.get_untracked();
        let gid = self.group_id.get_untracked();
        let list = subscribe_all(self, &uid, &gid);
        DASHBOARD_GUARDS.with(|g| *g.borrow_mut() = list);
    }
}

/// Live `isBirthdayToday` port (tolerant of YYYY-MM-DD and DD-MM(/YYYY)).
pub fn birthday_is_today(birth_date: Option<&str>, today: &str) -> bool {
    let Some(clean) = birth_date.map(str::trim).filter(|b| !b.is_empty()) else {
        return false;
    };
    let tparts: Vec<u32> = today.split('-').filter_map(|p| p.parse().ok()).collect();
    let [ty, tm, td] = tparts.as_slice() else {
        return false;
    };
    let _ = ty;
    let (b_day, b_month) = if clean.contains('-') {
        let parts: Vec<&str> = clean.split('-').collect();
        if parts.len() != 3 {
            (0, 0)
        } else if parts[0].len() == 4 {
            (parse_or(parts[2]), parse_or(parts[1]))
        } else {
            (parse_or(parts[0]), parse_or(parts[1]))
        }
    } else if clean.contains('/') {
        let parts: Vec<&str> = clean.split('/').collect();
        if parts.len() == 3 {
            (parse_or(parts[0]), parse_or(parts[1]))
        } else {
            (0, 0)
        }
    } else {
        (0, 0)
    };
    b_day == *td && b_month == *tm
}

fn parse_or(s: &str) -> u32 {
    s.parse().unwrap_or(0)
}

/// Collection listener → typed signal (parse-tolerant, date-desc sort).
fn listen<T, F>(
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
        // Inject the snapshot doc id into the value first (the live app
        // spreads `id` into every snapshot object; models without an `id`
        // field ignore it — tolerant reads).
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
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
            SubGuard::none()
        }
    }
}

/// Doc listener → `Option<T>` signal (subscription + system settings).
fn listen_doc<T: serde::de::DeserializeOwned + Send + Sync + 'static>(
    path: &str,
    field: RwSignal<Option<T>>,
) -> SubGuard {
    match interop::subscribe_doc(path, move |doc: Option<DocEntry>| {
        field.set(doc.and_then(|d| serde_json::from_value(d.data).ok()));
    }) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في {path}: {e}");
            SubGuard::none()
        }
    }
}

/// The full listener set (live DeaconDashboard order 1-12 + competitions).
fn subscribe_all(state: &DeaconState, uid: &str, gid: &str) -> Vec<SubGuard> {
    vec![
        // 1) my points_log (XP source of truth, §5.2)
        listen(
            "points_log",
            serde_json::json!({ "wheres": [["deaconId", "==", uid]] }),
            state.points_log,
            |l: &PointLog| l.date.clone().unwrap_or_default(),
            Some(state.got_points),
        ),
        // 2) whole-group points_log (leaderboard + month rank)
        listen(
            "points_log",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            state.group_log,
            |l: &PointLog| l.date.clone().unwrap_or_default(),
            None,
        ),
        // 3) my attendance (group-scoped)
        listen(
            "attendance_records",
            serde_json::json!({ "wheres": [["deaconId", "==", uid], ["groupId", "==", gid]] }),
            state.attendance,
            |r: &AttendanceRecord| r.date.clone().unwrap_or_default(),
            None,
        ),
        // 4) this month's subscription doc
        listen_doc(
            &format!("subscriptions/{uid}_{}", state.month_key.get_untracked()),
            state.subscription,
        ),
        // 5) approvable activities (request modal)
        listen(
            "activity_types",
            serde_json::json!({ "wheres": [["active", "==", true], ["requiresApproval", "==", true], ["groupId", "==", gid]] }),
            state.activities,
            |_: &ActivityType| String::new(),
            None,
        ),
        // 6) afetqad assignments I call (inventory: deaconId = caller)
        listen(
            "afetqad_assignments",
            serde_json::json!({ "wheres": [["deaconId", "==", uid], ["groupId", "==", gid]] }),
            state.afetqad,
            |a: &AfetqadAssignment| a.created_at.clone().unwrap_or_default(),
            None,
        ),
        // 7) quizzes visible to my khorus (client-side 'all'/group filter —
        //    the same pattern the live app uses for study_materials)
        listen(
            "quizzes",
            serde_json::json!({}),
            state.quizzes,
            |q: &Quiz| q.created_at.clone().unwrap_or_default(),
            None,
        ),
        // 8) my submissions
        listen(
            "quiz_submissions",
            serde_json::json!({ "wheres": [["deaconId", "==", uid]] }),
            state.submissions,
            |s: &QuizSubmission| s.submitted_at.clone().unwrap_or_default(),
            None,
        ),
        // 9) study materials ('all' + my group, filtered client-side)
        listen(
            "study_materials",
            serde_json::json!({}),
            state.materials,
            |m: &StudyMaterial| m.created_at.clone().unwrap_or_default(),
            None,
        ),
        // 10) group deacons (leaderboard)
        listen(
            "users",
            serde_json::json!({ "wheres": [["groupId", "==", gid], ["role", "==", "deacon"]] }),
            state.deacons,
            |_: &User| String::new(),
            Some(state.got_deacons),
        ),
        // 11) monthly winners (read-only parity)
        listen(
            "monthly_winners",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            state.winners,
            |w: &MonthlyWinner| w.month_key.clone().unwrap_or_default(),
            None,
        ),
        // 12) active competitions + participants (read-only standings)
        listen(
            "group_competitions",
            serde_json::json!({ "wheres": [["active", "==", true]] }),
            state.competitions,
            |c: &GroupCompetition| c.start_date.clone().unwrap_or_default(),
            None,
        ),
        listen(
            "group_competition_participants",
            serde_json::json!({}),
            state.participants,
            |_: &GroupCompetitionParticipant| String::new(),
            None,
        ),
        // 13) my unread inbox cards (transfer welcome + award podium §9.3;
        //     marking read removes the doc from this query → banner clears)
        listen(
            "notifications_inbox",
            serde_json::json!({ "wheres": [["userId", "==", uid], ["read", "==", false]] }),
            state.inbox,
            |n: &InboxNotification| n.created_at.clone().unwrap_or_default(),
            None,
        ),
        // afteqad call-points system-settings fallback doc
        listen_doc("system_settings/general_config", state.settings),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birthday_matches_today_both_formats() {
        assert!(birthday_is_today(Some("2010-05-04"), "2025-05-04"));
        assert!(birthday_is_today(Some("04-05-2010"), "2025-05-04"));
        assert!(birthday_is_today(Some("04/05/2010"), "2025-05-04"));
        assert!(!birthday_is_today(Some("2010-05-04"), "2025-05-05"));
        assert!(!birthday_is_today(Some(""), "2025-05-04"));
        assert!(!birthday_is_today(None, "2025-05-04"));
        // Date-only without year separators can't be birthday-checked.
        assert!(!birthday_is_today(Some("05-04"), "2025-05-04"));
    }
}
