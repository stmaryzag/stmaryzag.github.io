//! AssistantDashboard data layer (live listeners, plan §7 dashboards row):
//! the active-khorus deacons + activities + teams + current-month
//! subscriptions + all attendance records + recent points log + active
//! quizzes, re-subscribed on khorus switch (live effect set parity).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::{ActivityType, Subscription};
use stmary_core::model::group::{SystemSettings, Team};
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    /// Page listener guards (khorus-scoped set + month-scoped subscriptions).
    static ASST_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
    static ASST_SUBS: RefCell<Option<SubGuard>> = const { RefCell::new(None) };
}

/// The store behind the 4 tabs.
#[derive(Clone, Copy)]
pub(crate) struct AssistantState {
    pub deacons: RwSignal<Vec<User>>,
    pub activities: RwSignal<Vec<ActivityType>>,
    pub teams: RwSignal<Vec<Team>>,
    pub subs: RwSignal<Vec<Subscription>>,
    /// Whole-khorus attendance records (sparklines + today map derive).
    pub attendance: RwSignal<Vec<serde_json::Value>>,
    /// Recent 20 points entries (date-desc).
    pub points_log: RwSignal<Vec<serde_json::Value>>,
    pub active_quizzes: RwSignal<usize>,
    /// Legacy system-settings fallback (group settings preferred).
    pub system_points: RwSignal<Option<i64>>,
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
pub(crate) fn parse_docs<T: serde::de::DeserializeOwned>(docs: &[DocEntry]) -> Vec<T> {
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

fn inject_id_values(docs: &[DocEntry]) -> Vec<serde_json::Value> {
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

impl AssistantState {
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let groups = *groups;
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            activities: RwSignal::new(Vec::new()),
            teams: RwSignal::new(Vec::new()),
            subs: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            points_log: RwSignal::new(Vec::new()),
            active_quizzes: RwSignal::new(0),
            system_points: RwSignal::new(None),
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
                    let mut list: Vec<User> = parse_docs(docs);
                    list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                    s.deacons.set(list);
                    s.loaded.set(true);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}");
                    s.error.set("تعذر تحميل قائمة الشمامسة.".into());
                },
            );
            let g2 = interop::subscribe_err(
                "activity_types",
                serde_json::json!({ "wheres": [["active", "==", true], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    s.activities.set(parse_docs(docs));
                },
                |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
            );
            let g3 = interop::subscribe_err(
                "teams",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| s.teams.set(parse_docs(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الفرق: {e}"),
            );
            let g4 = interop::subscribe_err(
                "attendance_records",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| s.attendance.set(inject_id_values(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في سجلات الحضور: {e}"),
            );
            let g5 = interop::subscribe_err(
                "points_log",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut entries = inject_id_values(docs);
                    entries.sort_by_key(|v| {
                        std::cmp::Reverse(
                            v.get("date")
                                .and_then(|d| d.as_str())
                                .unwrap_or_default()
                                .to_string(),
                        )
                    });
                    entries.truncate(20);
                    s.points_log.set(entries);
                },
                |e| leptos::logging::error!("فشل الاشتراك في سجل النقاط: {e}"),
            );
            let gid6 = gid.clone();
            let g6 = interop::subscribe_err(
                "quizzes",
                serde_json::json!({ "wheres": [["active", "==", true]] }),
                move |docs: &[DocEntry]| {
                    let all = inject_id_values(docs);
                    let n = all
                        .iter()
                        .filter(|q| {
                            let qg = q.get("groupId").and_then(|v| v.as_str());
                            qg == Some(gid6.as_str()) || qg == Some("all")
                        })
                        .count();
                    s.active_quizzes.set(n);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الاختبارات: {e}"),
            );
            let g7 = interop::subscribe_doc(
                "system_settings/general_config",
                move |doc: Option<DocEntry>| {
                    let points = doc
                        .and_then(|d| serde_json::from_value::<SystemSettings>(d.data).ok())
                        .and_then(|c| c.subscription_points);
                    s.system_points.set(points);
                },
            );
            ASST_GUARDS.with(|g| {
                *g.borrow_mut() = [g1, g2, g3, g4, g5, g6]
                    .into_iter()
                    .filter_map(|g| g.ok())
                    .chain(g7.ok())
                    .collect();
            });
            gid
        });
        // Month subscriptions listener (month-scoped + strict khorus filter).
        let s2 = state;
        Effect::new(move |prev: Option<String>| {
            let key = month_key_now();
            if prev.is_some() && prev != Some(key.clone()) {
                s2.subs.set(Vec::new());
            }
            let gid = groups.active_group_id.get();
            let subs = s2.subs;
            let guard = interop::subscribe_err(
                "subscriptions",
                serde_json::json!({ "wheres": [["monthKey", "==", key]] }),
                move |docs: &[DocEntry]| {
                    let list: Vec<Subscription> = docs
                        .iter()
                        .filter(|d| {
                            d.data.get("groupId").and_then(|v| v.as_str()) == Some(gid.as_str())
                        })
                        .filter_map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            serde_json::from_value(v).ok()
                        })
                        .collect();
                    subs.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الاشتراكات: {e}"),
            );
            if let Ok(g) = guard {
                ASST_SUBS.with(|m| *m.borrow_mut() = Some(g));
            }
            key
        });
        state
    }

    fn reset(&self) {
        self.deacons.set(Vec::new());
        self.activities.set(Vec::new());
        self.teams.set(Vec::new());
        self.attendance.set(Vec::new());
        self.points_log.set(Vec::new());
        self.loaded.set(false);
    }
}
