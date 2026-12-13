//! Hall of fame data layer (plan §7 `/admin/hall-of-fame`): the
//! `monthly_winners` subscription — groupId-scoped for the active khorus, or
//! the WHOLE collection (no filter) in inter-group mode (plan §7 row). Docs
//! are kept as raw JSON (the live shape: `{monthKey, groupId, top3[],
//! declaredAt, declaredBy}`), sorted monthKey-desc client-side (no composite
//! index — live parity). The groups list comes from the app-lifetime
//! [`GroupStore`].

use std::cell::RefCell;

use leptos::prelude::*;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    /// Page listener guards — swapped by the re-scope effect (Drop unsubs).
    static HOF_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The reactive store behind the hall of fame page.
#[derive(Clone, Copy)]
pub(crate) struct HofState {
    /// `monthly_winners` docs (id injected), sorted monthKey desc.
    pub winners: RwSignal<Vec<serde_json::Value>>,
    /// Inter-group (read-only) mode toggle.
    pub all_groups_mode: RwSignal<bool>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

impl HofState {
    /// Installs the winner docs listener for the active khorus.
    pub(crate) fn start(groups: &GroupStore) -> Self {
        let state = Self {
            winners: RwSignal::new(Vec::new()),
            all_groups_mode: RwSignal::new(false),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        state.rescope(groups);
        state
    }

    /// (Re)installs the listener set for the active group + current mode
    /// (inter-group mode drops the groupId filter entirely — plan row).
    pub(crate) fn rescope(&self, groups: &GroupStore) {
        let gid = groups.active_group_id.get_untracked();
        let mode = self.all_groups_mode.get_untracked();
        self.winners.set(Vec::new());
        self.loaded.set(false);
        let w = self.winners;
        let ld = self.loaded;
        let err = self.error;
        let opts = if mode {
            serde_json::json!({})
        } else {
            serde_json::json!({ "wheres": [["groupId", "==", gid]] })
        };
        let guard = interop::subscribe_err(
            "monthly_winners",
            opts,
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
                // Client-side sort monthKey desc (single-field index only).
                list.sort_by(|a, b| {
                    let am = a.get("monthKey").and_then(|v| v.as_str()).unwrap_or("");
                    let bm = b.get("monthKey").and_then(|v| v.as_str()).unwrap_or("");
                    bm.cmp(am)
                });
                w.set(list);
                ld.set(true);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في الفائزين الشهريين: {e}");
                err.set(
                    "تعذر تحميل الفائزين الشهريين من قاعدة البيانات — تحقق من الصلاحيات.".into(),
                );
            },
        );
        HOF_GUARDS.with(|g| {
            *g.borrow_mut() = guard.ok().map(|g| vec![g]).unwrap_or_default();
        });
    }

    /// The winners doc of one monthKey (latest in inter-group mode: the first
    /// matching doc — group-scoped mode has one doc per month anyway).
    pub(crate) fn month_doc(&self, month_key: &str) -> Option<serde_json::Value> {
        self.winners
            .get()
            .into_iter()
            .find(|w| w.get("monthKey").and_then(|v| v.as_str()) == Some(month_key))
    }
}
