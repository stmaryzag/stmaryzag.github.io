//! ChorusAdminDashboard data layer — the live listener set, khorus-scoped:
//! deacons + servants (assistants/chorus_admins filtered client-side) +
//! parents (all, linked-parent derive) + activities + month subscriptions +
//! study materials + quizzes (group|'all') + quiz submissions + points log,
//! re-subscribed on khorus switch.

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::{ActivityType, PointLog, Subscription};
use stmary_core::model::quiz::QuizSubmission;
use stmary_core::model::study::StudyMaterial;
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    static CHORUS_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
    static CHORUS_SUBS: RefCell<Option<SubGuard>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
pub(crate) struct ChorusState {
    pub deacons: RwSignal<Vec<User>>,
    /// Servants of the active khorus (assistants + chorus_admins).
    pub servants: RwSignal<Vec<User>>,
    /// ALL parents (linked-parent derive is per-khorus, client-side).
    pub parents: RwSignal<Vec<User>>,
    pub activities: RwSignal<Vec<ActivityType>>,
    pub subs: RwSignal<Vec<Subscription>>,
    pub materials: RwSignal<Vec<StudyMaterial>>,
    pub quizzes: RwSignal<Vec<serde_json::Value>>,
    pub submissions: RwSignal<Vec<QuizSubmission>>,
    pub points_log: RwSignal<Vec<PointLog>>,
    /// Whole-khorus attendance records (today count + the attendance tab).
    pub attendance: RwSignal<Vec<serde_json::Value>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

pub(crate) fn month_key_now() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}", d.get_full_year(), d.get_month() + 1)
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

/// Parses snapshot docs with the doc id injected (the live spread).
fn parse_docs<T: serde::de::DeserializeOwned>(docs: &[DocEntry]) -> Vec<T> {
    docs.iter()
        .filter_map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            serde_json::from_value(v).ok()
        })
        .collect()
}

impl ChorusState {
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let groups = *groups;
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            servants: RwSignal::new(Vec::new()),
            parents: RwSignal::new(Vec::new()),
            activities: RwSignal::new(Vec::new()),
            subs: RwSignal::new(Vec::new()),
            materials: RwSignal::new(Vec::new()),
            quizzes: RwSignal::new(Vec::new()),
            submissions: RwSignal::new(Vec::new()),
            points_log: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.reset();
            }
            let g1 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    s.deacons.set(parse_docs(docs));
                    s.loaded.set(true);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في شمامسة الخورس: {e}");
                    s.error.set("تعذّر تحميل قائمة الشمامسة لهذا الخورس.".into());
                    s.loaded.set(true);
                },
            );
            // Per-closure clones (the move callbacks capture by value).
            let gid2 = gid.clone();
            // Servants: all assistants + chorus_admins, khorus-membership filter.
            let g2 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "in", ["assistant", "chorus_admin"]]] }),
                move |docs: &[DocEntry]| {
                    let list: Vec<User> = parse_docs(docs);
                    let filtered: Vec<User> = list
                        .into_iter()
                        .filter(|u| {
                            u.group_id.as_deref() == Some(gid2.as_str())
                                || u.assigned_group_ids
                                    .clone()
                                    .unwrap_or_default()
                                    .iter()
                                    .any(|g| g == &gid2)
                                || u.admin_of_group_ids
                                    .clone()
                                    .unwrap_or_default()
                                    .iter()
                                    .any(|g| g == &gid2)
                        })
                        .collect();
                    s.servants.set(filtered);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الخدام: {e}"),
            );
            let g3 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "parent"]] }),
                move |docs: &[DocEntry]| s.parents.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في أولياء الأمور: {e}"),
            );
            let g4 = interop::subscribe_err(
                "activity_types",
                serde_json::json!({ "wheres": [["active", "==", true], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| s.activities.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
            );
            let gid5 = gid.clone();
            let g5 = interop::subscribe_err(
                "study_materials",
                serde_json::json!({}),
                move |docs: &[DocEntry]| {
                    let list: Vec<StudyMaterial> = parse_docs(docs);
                    s.materials.set(
                        list.into_iter()
                            .filter(|m| {
                                m.group_id.as_deref() == Some("all")
                                    || m.group_id.as_deref() == Some(gid5.as_str())
                            })
                            .collect(),
                    );
                },
                |e| leptos::logging::error!("فشل الاشتراك في المواد: {e}"),
            );
            let gid6 = gid.clone();
            let g6 = interop::subscribe_err(
                "quizzes",
                serde_json::json!({}),
                move |docs: &[DocEntry]| {
                    let list: Vec<serde_json::Value> = docs
                        .iter()
                        .map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            v
                        })
                        .collect();
                    let filtered: Vec<serde_json::Value> = list
                        .into_iter()
                        .filter(|q| {
                            let qg = q.get("groupId").and_then(|v| v.as_str());
                            qg == Some("all") || qg == Some(gid6.as_str())
                        })
                        .collect();
                    s.quizzes.set(filtered);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الاختبارات: {e}"),
            );
            let g7 = interop::subscribe_err(
                "quiz_submissions",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| s.submissions.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في محاولات الاختبار: {e}"),
            );
            let g8 = interop::subscribe_err(
                "points_log",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| s.points_log.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في سجل النقاط: {e}"),
            );
            let g9 = interop::subscribe_err(
                "attendance_records",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let list: Vec<serde_json::Value> = docs
                        .iter()
                        .map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            v
                        })
                        .collect();
                    s.attendance.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في سجلات الحضور: {e}"),
            );
            CHORUS_GUARDS.with(|g| {
                *g.borrow_mut() = [g1, g2, g3, g4, g5, g6, g7, g8, g9]
                    .into_iter()
                    .filter_map(|g| g.ok())
                    .collect();
            });
            gid
        });
        // Month subscriptions listener.
        let s2 = state;
        Effect::new(move |_| {
            let key = month_key_now();
            let gid = groups.active_group_id.get();
            let subs = s2.subs;
            let guard = interop::subscribe_err(
                "subscriptions",
                serde_json::json!({ "wheres": [["monthKey", "==", key], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| subs.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الاشتراكات: {e}"),
            );
            if let Ok(g) = guard {
                CHORUS_SUBS.with(|m| *m.borrow_mut() = Some(g));
            }
        });
        state
    }

    fn reset(&self) {
        self.deacons.set(Vec::new());
        self.servants.set(Vec::new());
        self.activities.set(Vec::new());
        self.subs.set(Vec::new());
        self.materials.set(Vec::new());
        self.quizzes.set(Vec::new());
        self.submissions.set(Vec::new());
        self.points_log.set(Vec::new());
        self.attendance.set(Vec::new());
        self.loaded.set(false);
    }

    /// Per-deacon XP from the khorus points log (sum of points).
    pub(crate) fn xp_map(&self) -> std::collections::HashMap<String, i64> {
        let mut map = std::collections::HashMap::new();
        for p in self.points_log.get().iter() {
            if let Some(id) = p.deacon_id.as_deref() {
                *map.entry(id.to_string()).or_default() += p.points.unwrap_or_default();
            }
        }
        map
    }

    /// Per-deacon month points (same map filtered by monthKey).
    pub(crate) fn month_map(&self) -> std::collections::HashMap<String, i64> {
        let key = month_key_now();
        let mut map = std::collections::HashMap::new();
        for p in self.points_log.get().iter() {
            if p.month_key.as_deref() == Some(key.as_str()) {
                if let Some(id) = p.deacon_id.as_deref() {
                    *map.entry(id.to_string()).or_default() += p.points.unwrap_or_default();
                }
            }
        }
        map
    }

    /// Distinct deacons with an attendance record dated today (hero card).
    pub(crate) fn today_attendance_count(&self) -> usize {
        let today = today_str();
        let records = self.attendance.get();
        let mut ids: Vec<String> = records
            .iter()
            .filter(|r| {
                r.get("date")
                    .and_then(|v| v.as_str())
                    .is_some_and(|d| d.starts_with(&today))
            })
            .filter_map(|r| {
                r.get("deaconId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .collect();
        ids.sort();
        ids.dedup();
        ids.len()
    }

    /// Parents linked to this khorus's deacons (`parentOfDeaconId`, legacy
    /// `p_<username>` fallback — the broadcast audience resolution).
    pub(crate) fn linked_parents(&self) -> Vec<User> {
        let deacon_ids: Vec<String> = self
            .deacons
            .get()
            .iter()
            .filter_map(|d| d.id.clone())
            .collect();
        let deacon_usernames: Vec<String> = self
            .deacons
            .get()
            .iter()
            .filter_map(|d| d.username.clone())
            .collect();
        self.parents
            .get()
            .into_iter()
            .filter(|p| {
                p.parent_of_deacon_id
                    .as_deref()
                    .is_some_and(|pid| deacon_ids.iter().any(|d| d == pid))
                    || p.username.as_deref().is_some_and(|u| {
                        let bare = u.trim_start_matches("p_");
                        deacon_usernames.iter().any(|d| d == bare)
                    })
            })
            .collect()
    }
}
