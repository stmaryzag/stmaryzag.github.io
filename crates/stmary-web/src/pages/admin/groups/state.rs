//! ManageGroups data layer (plan §6/§7 `/admin/groups`): the staff universe
//! (assistants + chorus_admins — the two pickers), the deacon census per
//! khorus (derived member counts, live queries — no stored counts), and the
//! §6 bootstrap-3 preset writer (CREATE-IF-MISSING ONLY).

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

thread_local! {
    static GROUPS_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The store behind the khorus editor page.
#[derive(Clone, Copy)]
pub(crate) struct GroupsState {
    /// Assistants (servant picker universe).
    pub assistants: RwSignal<Vec<User>>,
    /// Chorus admins (admin picker universe).
    pub chorus_admins: RwSignal<Vec<User>>,
    /// ALL deacons (member counts derive per groupId client-side).
    pub deacons: RwSignal<Vec<User>>,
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

impl GroupsState {
    pub(crate) fn start() -> Self {
        let state = Self {
            assistants: RwSignal::new(Vec::new()),
            chorus_admins: RwSignal::new(Vec::new()),
            deacons: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        let s = state;
        let a = s.assistants;
        let g1 = interop::subscribe_err(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "assistant"]] }),
            move |docs: &[DocEntry]| a.set(parse_users(docs)),
            |e| leptos::logging::error!("فشل الاشتراك في الخدام: {e}"),
        );
        let c = s.chorus_admins;
        let g2 = interop::subscribe_err(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "chorus_admin"]] }),
            move |docs: &[DocEntry]| c.set(parse_users(docs)),
            |e| leptos::logging::error!("فشل الاشتراك في أدمن الخوارس: {e}"),
        );
        let d = s.deacons;
        let loaded = s.loaded;
        let g3 = interop::subscribe_err(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "deacon"]] }),
            move |docs: &[DocEntry]| {
                d.set(parse_users(docs));
                loaded.set(true);
            },
            |e| leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}"),
        );
        GROUPS_GUARDS.with(|g| {
            *g.borrow_mut() = [g1, g2, g3].into_iter().filter_map(|g| g.ok()).collect();
        });
        state
    }

    /// Derived member count of one khorus (live query census — never stored).
    pub(crate) fn member_count(&self, group_id: &str) -> usize {
        self.deacons
            .get()
            .iter()
            .filter(|d| d.group_id.as_deref() == Some(group_id))
            .count()
    }

    /// The full staff universe for the `assign_khorus_staff` call.
    pub(crate) fn staff_universe(&self) -> Vec<User> {
        let mut list: Vec<User> = self.assistants.get().into_iter().collect::<Vec<_>>();
        list.extend(self.chorus_admins.get());
        list
    }
}

/// The §6 preset rows (id, name, color, order) — CREATE-IF-MISSING ONLY.
pub(crate) const PRESETS: &[(&str, &str, &str, i64)] = &[
    ("chorus_11", "الخورس الحادي عشر", "#3B82F6", 11),
    ("chorus_12", "الخورس الثاني عشر", "#8B5CF6", 12),
    ("chorus_13", "الخورس الثالث عشر", "#EC4899", 13),
];

/// Runs the §6 bootstrap: for each preset, `getDoc` first; `setDoc` ONLY when
/// the doc is absent (existing docs are NEVER overwritten — plan §6; logged
/// in DIFFERENCES.md §bootstrap). Returns how many khoruses were created.
pub(crate) async fn bootstrap_khoruses() -> Result<usize, interop::InteropError> {
    let mut created = 0usize;
    for (id, name, color, order) in PRESETS.iter() {
        // ANY existing doc (even a nameless one) is left untouched — §6 says
        // `setDoc` ONLY when the doc is absent, NEVER an overwrite.
        if interop::get_doc(&format!("groups/{id}")).await?.is_some() {
            continue;
        }
        interop::set_doc(
            &format!("groups/{id}"),
            serde_json::json!({
                "name": name,
                "description": format!("{name} — خدمة القداسات والألحان والتسبحة"),
                "code": id,
                "order": order,
                "color": color,
                "icon": "🕊️",
                "active": true,
                "adminIds": [],
                "adminNames": [],
                "servantIds": [],
                "servantNames": [],
                "settings": {
                    "monthlySubscriptionAmount": 30,
                    "subscriptionPoints": 300,
                    "afetqadCallPoints": 50,
                    "enableInterGroupCompetitions": true,
                },
                "createdAt": interop::now_iso(),
            }),
            false,
        )
        .await?;
        created += 1;
    }
    Ok(created)
}

/// The next `order` for a new khorus (live `nextChorusOrder`: max order + 1,
/// floored at 11).
pub(crate) fn next_chorus_order(groups: &GroupStore) -> i64 {
    let orders: Vec<i64> = groups
        .groups
        .get()
        .into_iter()
        .filter_map(|g| g.order)
        .collect();
    orders.into_iter().max().map(|m| m + 1).unwrap_or(11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cover_the_three_khoruses() {
        assert_eq!(PRESETS.len(), 3);
        assert_eq!(PRESETS[0].0, "chorus_11");
        assert_eq!(PRESETS[2].3, 13);
        assert_eq!(PRESETS[1].2, "#8B5CF6");
    }
}
