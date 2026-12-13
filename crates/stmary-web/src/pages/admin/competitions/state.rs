//! Competitions data layer (plan §7 `/admin/competitions`): the live
//! ManageGroupCompetitions listener set — `group_competitions` (unscoped,
//! sorted active-first then createdAt desc) + the whole `activity_types`
//! collection (the category map). The groups list itself comes from the
//! app-lifetime [`GroupStore`]. `live_scores` caches the computed leaderboard
//! per competition id (active comps auto-compute on load).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::activity::ActivityType;
use stmary_core::model::competition::GroupCompetition;

use crate::interop::{self, DocEntry, SubGuard};

use super::acts::RankedGroup;

thread_local! {
    /// Page listener guards.
    static COMP_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The reactive store behind the competitions page (all `RwSignal`s → `Copy`).
#[derive(Clone, Copy)]
pub(crate) struct CompState {
    pub competitions: RwSignal<Vec<GroupCompetition>>,
    /// All activity types (the `activityTypeId → category` map source).
    pub activities: RwSignal<Vec<ActivityType>>,
    /// Cached live leaderboards `(competitionId, rows)` — active comps only.
    pub live_scores: RwSignal<Vec<(String, Vec<RankedGroup>)>>,
    /// The in-flight action key (`refresh_<id>` / `finalize_<id>` / `delete_<id>`).
    pub busy: RwSignal<Option<String>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

impl CompState {
    pub(crate) fn start() -> Self {
        let state = Self {
            competitions: RwSignal::new(Vec::new()),
            activities: RwSignal::new(Vec::new()),
            live_scores: RwSignal::new(Vec::new()),
            busy: RwSignal::new(None),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        let c = state.competitions;
        let ld = state.loaded;
        let err = state.error;
        let g1 = interop::subscribe_err(
            "group_competitions",
            serde_json::json!({}),
            move |docs: &[DocEntry]| {
                let mut list: Vec<GroupCompetition> = docs
                    .iter()
                    .filter_map(|d| {
                        let mut v = d.data.clone();
                        if let Some(map) = v.as_object_mut() {
                            map.insert("id".into(), serde_json::json!(d.id));
                        }
                        serde_json::from_value(v).ok()
                    })
                    .collect();
                // Live sort: active first, then createdAt desc.
                list.sort_by(|a, b| {
                    let av = a.active.unwrap_or(false);
                    let bv = b.active.unwrap_or(false);
                    bv.cmp(&av).then_with(|| {
                        b.created_at
                            .as_deref()
                            .unwrap_or("")
                            .cmp(a.created_at.as_deref().unwrap_or(""))
                    })
                });
                c.set(list);
                ld.set(true);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في المسابقات: {e}");
                err.set("تعذّر تحميل المسابقات — تحقق من الصلاحيات والاتصال ثم أعد المحاولة.".into());
            },
        );
        let a = state.activities;
        let g2 = interop::subscribe_err(
            "activity_types",
            serde_json::json!({}),
            move |docs: &[DocEntry]| {
                let list: Vec<ActivityType> = docs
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
            |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
        );
        COMP_GUARDS.with(|g| {
            *g.borrow_mut() = [g1, g2].into_iter().filter_map(|g| g.ok()).collect();
        });
        state
    }

    /// The cached live rows of one competition (empty when not computed yet).
    pub(crate) fn rows_of(&self, comp_id: &str) -> Vec<RankedGroup> {
        self.live_scores
            .get()
            .into_iter()
            .find(|(id, _)| id == comp_id)
            .map(|(_, rows)| rows)
            .unwrap_or_default()
    }

    /// Stores the computed rows for one competition (replaces a stale entry).
    pub(crate) fn set_rows(&self, comp_id: &str, rows: Vec<RankedGroup>) {
        self.live_scores.update(|list| {
            list.retain(|(id, _)| id != comp_id);
            list.push((comp_id.to_string(), rows));
        });
    }

    /// Drops the cached rows of one competition (after delete).
    pub(crate) fn drop_rows(&self, comp_id: &str) {
        self.live_scores
            .update(|list| list.retain(|(id, _)| id != comp_id));
    }
}
