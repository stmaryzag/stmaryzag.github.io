//! Reports data layer (plan §7 `/admin/reports`): the page store + listener
//! set — the active-khorus deacons + activities (re-subscribed on khorus
//! switch) and the THREE month-scoped collections of the monthly report:
//! `points_log`, `attendance_records` and `subscriptions` (monthKey query +
//! strict khorus client filter — no composite index, live parity with the
//! subscriptions page listener).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::{ActivityType, Subscription};
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    /// Khorus-scoped listeners (deacons + activities).
    static REP_SCOPED: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
    /// Month-scoped listeners (points / attendance / subscriptions).
    static REP_MONTH: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The store behind the monthly report.
#[derive(Clone, Copy)]
pub(crate) struct RepState {
    /// Active-khorus deacons (sorted by name).
    pub deacons: RwSignal<Vec<User>>,
    /// Active khorus activity types (sorted by name).
    pub activities: RwSignal<Vec<ActivityType>>,
    /// Month-scoped `points_log` docs (raw json — points per deacon).
    pub points: RwSignal<Vec<serde_json::Value>>,
    /// Month-scoped `attendance_records` docs (raw json — presence per
    /// deacon per activity).
    pub attendance: RwSignal<Vec<serde_json::Value>>,
    /// Month-scoped `subscriptions` docs (paid flag per deacon).
    pub subs: RwSignal<Vec<Subscription>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

/// "YYYY-MM" of a (year, month) pair.
pub(crate) fn month_key(year: i64, month: i64) -> String {
    format!("{:04}-{:02}", year, month)
}

impl RepState {
    /// Installs the listener set for the active khorus + selected month.
    pub(crate) fn start(groups: &GroupStore, year: RwSignal<i64>, month: RwSignal<i64>) -> Self {
        let groups = *groups; // Copy — 'static closures own it.
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            activities: RwSignal::new(Vec::new()),
            points: RwSignal::new(Vec::new()),
            attendance: RwSignal::new(Vec::new()),
            subs: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };

        // ---- khorus-scoped: deacons + activities ----
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.deacons.set(Vec::new());
                s.activities.set(Vec::new());
                s.loaded.set(false);
            }
            let (deacons, loaded, error) = (s.deacons, s.loaded, s.error);
            let g1 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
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
                    deacons.set(list);
                    loaded.set(true);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}");
                    error.set("تعذر تحميل قائمة الشمامسة.".into());
                },
            );
            let activities = s.activities;
            let g2 = interop::subscribe_err(
                "activity_types",
                serde_json::json!({ "wheres": [["active", "==", true], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<ActivityType> = docs
                        .iter()
                        .filter_map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            serde_json::from_value(v).ok()
                        })
                        .collect();
                    list.sort_by(|a, b| a.name.cmp(&b.name));
                    activities.set(list);
                },
                move |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
            );
            REP_SCOPED.with(|g| {
                *g.borrow_mut() = [g1, g2].into_iter().filter_map(|g| g.ok()).collect();
            });
            gid
        });

        // ---- month-scoped: points_log + attendance_records + subscriptions
        // (monthKey query + strict khorus client filter — live parity). ----
        let s2 = state;
        Effect::new(move |prev: Option<(String, String)>| {
            let key = month_key(year.get(), month.get());
            let gid = groups.active_group_id.get();
            let cur = (key.clone(), gid.clone());
            if prev.is_some() && prev != Some(cur.clone()) {
                s2.points.set(Vec::new());
                s2.attendance.set(Vec::new());
                s2.subs.set(Vec::new());
            }
            let error = s2.error;
            let raws: [(&'static str, RwSignal<Vec<serde_json::Value>>); 2] = [
                ("points_log", s2.points),
                ("attendance_records", s2.attendance),
            ];
            let mut guards: Vec<SubGuard> = Vec::new();
            for (coll, sig) in raws {
                let gid2 = gid.clone();
                let guard = interop::subscribe_err(
                    coll,
                    serde_json::json!({ "wheres": [["monthKey", "==", key]] }),
                    move |docs: &[DocEntry]| {
                        let list: Vec<serde_json::Value> = docs
                            .iter()
                            .filter(|d| {
                                d.data.get("groupId").and_then(|v| v.as_str())
                                    == Some(gid2.as_str())
                            })
                            .map(|d| d.data.clone())
                            .collect();
                        sig.set(list);
                    },
                    move |e| {
                        leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
                        error.set("تعذر تحميل بيانات التقرير الشهري.".into());
                    },
                );
                if let Ok(g) = guard {
                    guards.push(g);
                }
            }
            let subs_sig = s2.subs;
            let gid3 = gid.clone();
            let g3 = interop::subscribe_err(
                "subscriptions",
                serde_json::json!({ "wheres": [["monthKey", "==", key]] }),
                move |docs: &[DocEntry]| {
                    let list: Vec<Subscription> = docs
                        .iter()
                        .filter(|d| {
                            d.data.get("groupId").and_then(|v| v.as_str()) == Some(gid3.as_str())
                        })
                        .filter_map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            serde_json::from_value(v).ok()
                        })
                        .collect();
                    subs_sig.set(list);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الاشتراكات: {e}");
                    error.set("تعذر تحميل سجلات الاشتراك.".into());
                },
            );
            if let Ok(g) = g3 {
                guards.push(g);
            }
            REP_MONTH.with(|g| *g.borrow_mut() = guards);
            cur
        });

        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_key_shape() {
        assert_eq!(month_key(2026, 1), "2026-01");
        assert_eq!(month_key(1999, 12), "1999-12");
    }
}
