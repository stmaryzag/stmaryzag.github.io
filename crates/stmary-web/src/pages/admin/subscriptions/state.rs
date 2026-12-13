//! ManageSubscriptions data layer (split from `subscriptions.rs`): the
//! page store + its listener set — the active-khorus deacons listener
//! (+ `system_settings/general_config` doc listener) re-subscribed on khorus
//! switch, and the month-scoped subscriptions listener re-subscribed on
//! month/year change (strict khorus client filter — no composite index).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::Subscription;
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

use super::derive::month_key;

thread_local! {
    /// Deacons + system-settings listeners (active-khorus scoped).
    static SUBS_DEACONS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
    /// The month-scoped subscriptions listener (swapped on month change).
    static SUBS_MONTH: RefCell<Option<SubGuard>> = const { RefCell::new(None) };
}

/// The store: deacons, month subscription docs + system settings points.
#[derive(Clone, Copy)]
pub(crate) struct SubsState {
    pub deacons: RwSignal<Vec<User>>,
    pub subs: RwSignal<Vec<Subscription>>,
    pub system_points: RwSignal<Option<i64>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

impl SubsState {
    /// Installs the listener set for the active khorus + selected month.
    pub(crate) fn start(groups: &GroupStore, year: RwSignal<i64>, month: RwSignal<i64>) -> Self {
        let groups = *groups; // Copy — the 'static listener closures own it.
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            subs: RwSignal::new(Vec::new()),
            system_points: RwSignal::new(None),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };

        // Deacons listener (active khorus — re-subscribed on khorus switch) +
        // system-settings doc listener.
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.deacons.set(Vec::new());
                s.loaded.set(false);
            }
            let deacons = s.deacons;
            let loaded = s.loaded;
            let error = s.error;
            let deacon_guard = interop::subscribe_err(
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
            let sys = interop::subscribe_doc(
                "system_settings/general_config",
                move |doc: Option<DocEntry>| {
                    let points = doc
                        .and_then(|d| {
                            serde_json::from_value::<stmary_core::model::group::SystemSettings>(
                                d.data,
                            )
                            .ok()
                        })
                        .and_then(|c| c.subscription_points);
                    s.system_points.set(points);
                },
            );
            SUBS_DEACONS.with(|g| {
                *g.borrow_mut() = match (deacon_guard, sys) {
                    (Ok(a), Ok(b)) => vec![a, b],
                    (Ok(a), Err(_)) => vec![a],
                    (Err(_), Ok(b)) => vec![b],
                    _ => Vec::new(),
                };
            });
            gid
        });

        // Month subscriptions listener — month-scoped query + strict khorus
        // client filter (no composite index needed).
        let s2 = state;
        Effect::new(move |prev: Option<String>| {
            let key = month_key(year.get(), month.get());
            if prev.is_some() && prev != Some(key.clone()) {
                s2.subs.set(Vec::new());
            }
            let gid = groups.active_group_id.get();
            let subs = s2.subs;
            let error = s2.error;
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
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الاشتراكات الشهرية: {e}");
                    error.set("تعذر تحميل سجلات الاشتراك.".into());
                },
            );
            if let Ok(g) = guard {
                SUBS_MONTH.with(|m| *m.borrow_mut() = Some(g));
            }
            key
        });

        state
    }
}
