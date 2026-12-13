//! Afetqad data layer (plan §7 `/admin/afetqad`): the khorus-scoped
//! deacons + `afetqad_assignments` (whole khorus; the effective week is
//! derived — today's Friday key, falling back to the khorus's latest
//! distribution) + `home_visits`, re-subscribed on khorus switch. Absentees
//! seed from the effective week's `priority` targets (live parity).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

use super::acts::current_week_key;

thread_local! {
    /// Page listener guards — swapped by the re-scope effect (Drop unsubs).
    static AFQ_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The reactive store behind the afetqad page (all `RwSignal`s → `Copy`).
#[derive(Clone, Copy)]
pub(crate) struct AfqState {
    pub deacons: RwSignal<Vec<User>>,
    /// Whole-khorus assignments (raw docs, id injected).
    pub assignments: RwSignal<Vec<AfetqadAssignment>>,
    /// `home_visits` docs (raw JSON, id injected, newest first).
    pub home_visits: RwSignal<Vec<serde_json::Value>>,
    /// The selected absentees (priority targets).
    pub absent_ids: RwSignal<Vec<String>>,
    /// One bulk action in flight (distribute/clone/reset/auto-import).
    pub busy: RwSignal<bool>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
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

impl AfqState {
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let groups: GroupStore = *groups;
        let state = Self {
            deacons: RwSignal::new(Vec::new()),
            assignments: RwSignal::new(Vec::new()),
            home_visits: RwSignal::new(Vec::new()),
            absent_ids: RwSignal::new(Vec::new()),
            busy: RwSignal::new(false),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        let s = state;
        Effect::new(move |prev: Option<String>| {
            let gid = groups.active_group_id.get();
            if prev.is_some() && prev != Some(gid.clone()) {
                s.deacons.set(Vec::new());
                s.assignments.set(Vec::new());
                s.home_visits.set(Vec::new());
                s.absent_ids.set(Vec::new());
                s.busy.set(false);
                s.loaded.set(false);
            }
            let d = s.deacons;
            let ld = s.loaded;
            let err = s.error;
            let g1 = interop::subscribe_err(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<User> = parse_users(docs);
                    list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                    d.set(list);
                    ld.set(true);
                },
                move |e| {
                    leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}");
                    err.set("تعذر تحميل بيانات الافتقاد. تحقق من الاتصال وحاول مرة أخرى.".into());
                },
            );
            let a = s.assignments;
            let g2 = interop::subscribe_err(
                "afetqad_assignments",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let list: Vec<AfetqadAssignment> = docs
                        .iter()
                        .filter_map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            serde_json::from_value(v).ok()
                        })
                        .collect();
                    a.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في مهام الافتقاد: {e}"),
            );
            let hv = s.home_visits;
            let g3 = interop::subscribe_err(
                "home_visits",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                move |docs: &[DocEntry]| {
                    let mut list: Vec<serde_json::Value> = docs
                        .iter()
                        .map(|d| {
                            let mut v = d.data.clone();
                            if let Some(map) = v.as_object_mut() {
                                map.insert("id".into(), serde_json::json!(d.id));
                            }
                            v
                        })
                        .collect();
                    list.sort_by(|a, b| {
                        let ad = a.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
                        let bd = b.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
                        bd.cmp(ad)
                    });
                    hv.set(list);
                },
                |e| leptos::logging::error!("فشل الاشتراك في الزيارات المنزلية: {e}"),
            );
            AFQ_GUARDS.with(|g| {
                *g.borrow_mut() = [g1, g2, g3].into_iter().filter_map(|g| g.ok()).collect();
            });
            gid
        });
        state
    }

    /// The effective week key: today's Friday key when it has assignments,
    /// else the khorus's latest distribution week (live fallback), else today.
    pub(crate) fn effective_week(&self) -> String {
        let today = current_week_key();
        let all = self.assignments.get();
        if all
            .iter()
            .any(|a| a.week_key.as_deref() == Some(today.as_str()))
        {
            return today;
        }
        all.iter()
            .filter_map(|a| a.week_key.clone())
            .max()
            .unwrap_or(today)
    }

    /// The assignments of the effective week.
    pub(crate) fn week_assignments(&self) -> Vec<AfetqadAssignment> {
        let week = self.effective_week();
        let mut list: Vec<AfetqadAssignment> = self
            .assignments
            .get()
            .into_iter()
            .filter(|a| a.week_key.as_deref() == Some(week.as_str()))
            .collect();
        list.sort_by_key(|a| (caller_key(a), a.target_id.clone().unwrap_or_default()));
        list
    }

    /// Seed the absentees from the effective week's priority targets once.
    pub(crate) fn seed_absentees(&self) {
        if !self.absent_ids.get_untracked().is_empty() {
            return;
        }
        let targets: Vec<String> = self
            .week_assignments()
            .into_iter()
            .filter(|a| a.priority.unwrap_or(false))
            .filter_map(|a| a.target_id.clone())
            .collect();
        let deduped: Vec<String> = {
            let mut v = targets.clone();
            v.sort();
            v.dedup();
            v
        };
        if !deduped.is_empty() {
            self.absent_ids.set(deduped);
        }
    }
}

/// Sort key grouping by caller (binding `deaconId` first, legacy `callerId`).
fn caller_key(a: &AfetqadAssignment) -> String {
    a.deacon_id
        .clone()
        .or_else(|| a.caller_id.clone())
        .unwrap_or_default()
}
