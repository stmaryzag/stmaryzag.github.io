//! FastAttendance data layer (plan §7 `/admin/attendance`): the active-khorus
//! deacons + activities + assistants (the `assignedAssistantId` filter) + the
//! whole-khorus attendance records, re-subscribed on khorus switch. The
//! OPTIMISTIC toggle layer (`optimistic`) flips the row visual instantly; the
//! 300ms undo window (rows.rs) can cancel the write before it dispatches;
//! a failed write reverts the visual + shakes the row.

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::ActivityType;
use stmary_core::model::user::User;
use stmary_core::timeutil::{add_days, liturgical_week_key};

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    /// Page listener guards.
    static FAST_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
    /// The pending 300ms undo timer (dropped ⇒ cancelled).
    static UNDO_TIMER: RefCell<Option<gloo_timers::callback::Timeout>> = const { RefCell::new(None) };
}

/// One optimistic toggle (the visual flip before the write resolves).
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OptToggle {
    pub deacon_id: String,
    pub activity_id: String,
    pub date: String,
    pub on: bool,
}

/// The undo-snackbar payload (the 300ms window).
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PendingUndo {
    pub deacon_id: String,
    pub deacon_name: String,
    pub on: bool,
}

/// The store behind the grid.
#[derive(Clone, Copy)]
pub(crate) struct FastState {
    pub deacons: RwSignal<Vec<User>>,
    pub activities: RwSignal<Vec<ActivityType>>,
    /// All assistants (the filter select).
    pub assistants: RwSignal<Vec<User>>,
    /// Whole-khorus attendance records (raw json — sparklines + present map).
    pub records: RwSignal<Vec<serde_json::Value>>,
    /// The optimistic layer (applied on top of `records`).
    pub optimistic: RwSignal<Vec<OptToggle>>,
    /// The row that just reverted after a failed write (the shake).
    pub shake_id: RwSignal<Option<String>>,
    /// Undo snackbar (300ms window) state.
    pub pending: RwSignal<Option<PendingUndo>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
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

fn parse_users(docs: &[DocEntry]) -> Vec<User> {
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

impl FastState {
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let groups = *groups;
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            activities: RwSignal::new(Vec::new()),
            assistants: RwSignal::new(Vec::new()),
            records: RwSignal::new(Vec::new()),
            optimistic: RwSignal::new(Vec::new()),
            shake_id: RwSignal::new(None),
            pending: RwSignal::new(None),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.deacons.set(Vec::new());
                s.activities.set(Vec::new());
                s.records.set(Vec::new());
                s.optimistic.set(Vec::new());
                s.loaded.set(false);
            }
            let d = s.deacons;
            let loaded = s.loaded;
            let error = s.error;
            let g1 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<User> = parse_users(docs);
                    list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                    d.set(list);
                    loaded.set(true);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}");
                    error.set("تعذر تحميل قائمة الشمامسة.".into());
                },
            );
            let a = s.activities;
            let g2 = interop::subscribe_err(
                "activity_types",
                serde_json::json!({ "wheres": [["active", "==", true], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| a.set(parse_activity(docs)),
                |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
            );
            let asst = s.assistants;
            let g3 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "assistant"]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<User> = parse_users(docs);
                    list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                    asst.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الخدام: {e}"),
            );
            let rec = s.records;
            let g4 = interop::subscribe_err(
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
                    rec.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في سجلات الحضور: {e}"),
            );
            FAST_GUARDS.with(|g| {
                *g.borrow_mut() = [g1, g2, g3, g4]
                    .into_iter()
                    .filter_map(|g| g.ok())
                    .collect();
            });
            gid
        });
        state
    }

    /// Server truth for (activity, date): the set of present deacon ids.
    fn server_present(&self, activity: &str, date: &str) -> Vec<String> {
        self.records
            .get()
            .iter()
            .filter(|r| {
                r.get("activityTypeId")
                    .and_then(|v| v.as_str())
                    .map(|a| a == activity)
                    .unwrap_or(false)
                    && r.get("date")
                        .and_then(|v| v.as_str())
                        .is_some_and(|d| d.starts_with(date))
            })
            .filter_map(|r| {
                r.get("deaconId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .collect()
    }

    /// Present ids (server records reconciled with the optimistic layer).
    pub(crate) fn present_ids(&self, activity: &str, date: &str) -> Vec<String> {
        let mut ids = self.server_present(activity, date);
        for t in self.optimistic.get() {
            if t.activity_id == activity && t.date == date {
                if t.on {
                    if !ids.iter().any(|i| i == &t.deacon_id) {
                        ids.push(t.deacon_id.clone());
                    }
                } else {
                    ids.retain(|i| i != &t.deacon_id);
                }
            }
        }
        ids
    }

    /// 4-week sparkline values for one deacon (1.0 = attended that
    /// liturgical week, 0.0 = missed) — live FastAttendance pattern parity
    /// (the 4 week keys END at the selected date).
    pub(crate) fn sparkline(&self, deacon_id: &str, activity: &str, date: &str) -> Vec<f64> {
        // Week keys oldest → newest ending at `date`.
        let mut keys_rev = Vec::new();
        let mut cursor = date.to_string();
        for _ in 0..4 {
            if let Some(wk) = liturgical_week_key(&cursor) {
                keys_rev.push(wk);
            }
            cursor = add_days(&cursor, -7).unwrap_or(cursor);
        }
        let keys: Vec<String> = keys_rev.into_iter().rev().collect();
        let records = self.records.get();
        let mut values = vec![0.0f64; 4];
        for (i, wk) in keys.iter().enumerate() {
            let attended = records.iter().any(|r| {
                r.get("deaconId").and_then(|v| v.as_str()) == Some(deacon_id)
                    && r.get("activityTypeId").and_then(|v| v.as_str()) == Some(activity)
                    && r.get("date")
                        .and_then(|v| v.as_str())
                        .and_then(liturgical_week_key)
                        .as_ref()
                        == Some(wk)
            });
            if attended {
                values[i] = 1.0;
            }
        }
        values
    }

    /// Drops the optimistic entry of one toggle (post-success / revert).
    pub(crate) fn clear_optimistic(&self, t: &OptToggle) {
        self.optimistic.update(|list| list.retain(|x| x != t));
    }
}

fn parse_activity(docs: &[DocEntry]) -> Vec<ActivityType> {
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

/// Cancels the pending 300ms undo timer (drop ⇒ cancel) — the undo click.
pub(crate) fn cancel_undo_timer() {
    UNDO_TIMER.with(|t| {
        let _ = t.borrow_mut().take();
    });
}

/// Installs the 300ms undo timer: on fire it dispatches `go` (the write);
/// until then the undo click can cancel it.
pub(crate) fn arm_undo_timer(go: impl FnOnce() + 'static) {
    let timer = gloo_timers::callback::Timeout::new(300, move || {
        UNDO_TIMER.with(|t| {
            let _ = t.borrow_mut().take();
        });
        go();
    });
    UNDO_TIMER.with(|t| {
        let mut slot = t.borrow_mut();
        if let Some(old) = slot.take() {
            old.cancel();
        }
        *slot = Some(timer);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparkline_four_week_keys_order() {
        // Keys built newest→oldest then reversed: 4 entries, Friday anchors.
        let mut keys_rev: Vec<String> = Vec::new();
        let mut cursor = "2026-01-04".to_string(); // a Sunday
        for _ in 0..4 {
            keys_rev.push(liturgical_week_key(&cursor).unwrap_or_default());
            cursor = add_days(&cursor, -7).unwrap();
        }
        let keys: Vec<String> = keys_rev.into_iter().rev().collect();
        assert_eq!(keys.len(), 4);
        // Consecutive distinct week keys, oldest first.
        assert_ne!(keys[0], keys[3]);
        assert!(keys[0] < keys[3]);
    }
}
