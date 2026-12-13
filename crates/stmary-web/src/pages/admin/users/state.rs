//! ManageUsers data layer — live ManageUsers.tsx listener set parity: the
//! group-scoped users subscription (re-scoped by the admin group filter:
//! "active" → active khorus, "all" → every khorus, else a specific id), the
//! ALL-admins subscription (merged into the list so sibling admins stay
//! manageable), `areas` (edit dialog) and active-khorus `teams`. The groups
//! list itself comes from the app-lifetime [`GroupStore`] (same live
//! collection). Pure derivations: the merged list + search/role filters +
//! linked-parent resolution.

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::group::{Area, Team};
use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;

use super::parent_gen::generate_parent_username;

thread_local! {
    /// Page listener guards — swapped by the re-scope effect (Drop unsubs).
    static USERS_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The reactive ManageUsers store (all `RwSignal`s → `Copy`).
#[derive(Clone, Copy)]
pub(crate) struct UsersState {
    /// Effective scope id ("active" resolves to the active khorus at install).
    pub group_filter: RwSignal<String>,
    /// The active khorus id (teams scope + default target group for creation).
    pub active_gid: RwSignal<String>,
    pub group_users: RwSignal<Vec<User>>,
    pub all_admins: RwSignal<Vec<User>>,
    pub areas: RwSignal<Vec<Area>>,
    pub teams: RwSignal<Vec<Team>>,
    /// Visible Arabic error text ("" = none).
    pub error: RwSignal<String>,
    /// True once the users listener delivered its first snapshot.
    pub loaded: RwSignal<bool>,
}

impl UsersState {
    /// Installs the listener set for a staff user + active khorus.
    pub(crate) fn start(_groups: &GroupStore, active_gid: &str) -> Self {
        let state = Self {
            group_filter: RwSignal::new("active".into()),
            active_gid: RwSignal::new(active_gid.to_string()),
            group_users: RwSignal::new(Vec::new()),
            all_admins: RwSignal::new(Vec::new()),
            areas: RwSignal::new(Vec::new()),
            teams: RwSignal::new(Vec::new()),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        state.install();
        state
    }

    /// Re-scope (admin group filter change / active khorus switch): clears
    /// stale cross-khorus data and swaps the listener set.
    pub(crate) fn reinstall(&self, groups: &GroupStore, filter: &str) {
        self.group_filter.set(filter.to_string());
        self.active_gid.set(groups.active_group_id.get_untracked());
        self.error.set(String::new());
        self.group_users.set(Vec::new());
        self.areas.set(Vec::new());
        self.teams.set(Vec::new());
        self.loaded.set(false);
        self.install();
    }

    /// The scope the users subscription queries ("all" or a concrete gid).
    fn effective_filter(&self) -> String {
        match self.group_filter.get_untracked().as_str() {
            "active" => self.active_gid.get_untracked(),
            other => other.to_string(),
        }
    }

    fn install(&self) {
        let scope = self.effective_filter();
        let gid = self.active_gid.get_untracked();
        let guards = vec![
            listen_users(*self, &scope),
            listen(
                "users",
                serde_json::json!({ "wheres": [["role", "==", "admin"]] }),
                self.all_admins,
                self.error,
                "تعذر تحميل قائمة المدراء من قاعدة البيانات.",
            ),
            listen(
                "areas",
                serde_json::json!({}),
                self.areas,
                self.error,
                "تعذر تحميل المناطق من قاعدة البيانات.",
            ),
            listen(
                "teams",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
                self.teams,
                self.error,
                "تعذر تحميل الفرق من قاعدة البيانات.",
            ),
        ];
        USERS_GUARDS.with(|g| *g.borrow_mut() = guards);
    }

    // ---- pure derivations (live parity) ----

    /// Merged rendered list: group-scoped users + (optionally) every admin.
    pub(crate) fn merged(&self, show_all_admins: bool) -> Vec<User> {
        merge_lists(
            &self.group_users.get(),
            &self.all_admins.get(),
            show_all_admins,
        )
    }

    /// Search (name / username / address / own+parent phone) + role filter.
    pub(crate) fn filtered(&self, show_all_admins: bool, term: &str, role: &str) -> Vec<User> {
        filter_users(&self.merged(show_all_admins), term, role)
    }

    /// The linked parent of a deacon (parentOfDeaconId or the `p_<username>`
    /// legacy convention) — the live card lookup verbatim.
    pub(crate) fn linked_parent(&self, deacon: &User) -> Option<User> {
        find_linked_parent(&self.merged(true), deacon)
    }
}

/// Firestore role key of a user ("" when unset).
pub(crate) fn role_key_of(u: &User) -> String {
    u.role.map(super::super::role_key).unwrap_or_default()
}

/// Merge the group list with the cross-khorus admins (dedup by id).
pub(crate) fn merge_lists(
    group_users: &[User],
    all_admins: &[User],
    show_all_admins: bool,
) -> Vec<User> {
    let mut merged: Vec<User> = group_users.to_vec();
    if show_all_admins {
        for a in all_admins {
            let id = a.id.as_deref().unwrap_or_default();
            if !merged.iter().any(|u| u.id.as_deref() == Some(id)) {
                merged.push(a.clone());
            }
        }
    }
    merged
}

/// `&Option<String>` → `&str` (empty when unset) — the search haystack
/// helper (a fn, not a closure: closure return lifetimes don't elide).
pub(crate) fn hay(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or_default()
}

/// Search (name / username / address / own+parent phone) + role filter.
pub(crate) fn filter_users(list: &[User], term: &str, role: &str) -> Vec<User> {
    let term = term.trim().to_lowercase();
    list.iter()
        .filter(|u| {
            if role == "all" {
                true
            } else {
                role_key_of(u) == role
            }
        })
        .filter(|u| {
            if term.is_empty() {
                return true;
            }
            hay(&u.full_name).to_lowercase().contains(&term)
                || hay(&u.username).to_lowercase().contains(&term)
                || hay(&u.address).to_lowercase().contains(&term)
                || hay(&u.own_phone).contains(&term)
                || hay(&u.parent_phone).contains(&term)
        })
        .cloned()
        .collect()
}

/// The linked parent of a deacon (parentOfDeaconId or `p_<username>` legacy).
pub(crate) fn find_linked_parent(list: &[User], deacon: &User) -> Option<User> {
    let deacon_id = deacon.id.clone().unwrap_or_default();
    let p_username = generate_parent_username(deacon.username.as_deref().unwrap_or_default());
    list.iter()
        .find(|p| {
            p.role == Some(Role::Parent)
                && (p.parent_of_deacon_id.as_deref() == Some(deacon_id.as_str())
                    || p.username.as_deref() == Some(p_username.as_str()))
        })
        .cloned()
}

/// Group-scoped (or all-khorus) users listener.
fn listen_users(state: UsersState, scope: &str) -> SubGuard {
    let opts = if scope == "all" {
        serde_json::json!({})
    } else {
        serde_json::json!({ "wheres": [["groupId", "==", scope]] })
    };
    let err_msg: &'static str = if scope == "all" {
        "تعذر تحميل قائمة المستخدمين من قاعدة البيانات."
    } else {
        "تعذر تحميل حسابات هذا الخورس من قاعدة البيانات."
    };
    listen_users_raw(opts, state.group_users, state.loaded, state.error, err_msg)
}

/// Users listener variant (sets the loaded flag on the first snapshot).
fn listen_users_raw(
    opts: serde_json::Value,
    field: RwSignal<Vec<User>>,
    loaded: RwSignal<bool>,
    error: RwSignal<String>,
    err_msg: &'static str,
) -> SubGuard {
    match interop::subscribe_err(
        "users",
        opts,
        move |docs: &[DocEntry]| {
            let list: Vec<User> = docs
                .iter()
                .filter_map(|d| {
                    let mut v = d.data.clone();
                    if let Some(map) = v.as_object_mut() {
                        map.insert("id".into(), serde_json::json!(d.id));
                    }
                    serde_json::from_value(v).ok()
                })
                .collect();
            field.set(list);
            loaded.set(true);
        },
        move |e| {
            leptos::logging::error!("فشل الاشتراك في المستخدمين: {e}");
            error.set(err_msg.to_string());
        },
    ) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في المستخدمين: {e}");
            error.set(err_msg.to_string());
            SubGuard::none()
        }
    }
}

/// Generic collection listener → typed signal (id injected, error surfaced
/// on the shared error signal).
fn listen<T>(
    coll: &'static str,
    opts: serde_json::Value,
    field: RwSignal<Vec<T>>,
    error: RwSignal<String>,
    err_msg: &'static str,
) -> SubGuard
where
    T: serde::de::DeserializeOwned + Send + Sync + 'static,
{
    match interop::subscribe_err(
        coll,
        opts,
        move |docs: &[DocEntry]| {
            let list: Vec<T> = docs
                .iter()
                .filter_map(|d| {
                    let mut v = d.data.clone();
                    if let Some(map) = v.as_object_mut() {
                        map.insert("id".into(), serde_json::json!(d.id));
                    }
                    serde_json::from_value(v).ok()
                })
                .collect();
            field.set(list);
        },
        move |e| {
            leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
            error.set(err_msg.to_string());
        },
    ) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في {coll}: {e}");
            error.set(err_msg.to_string());
            SubGuard::none()
        }
    }
}

/// Client-side username uniqueness check across ALL groups (live #5 guard).
pub(crate) async fn is_username_taken(username: &str) -> bool {
    if username.is_empty() {
        return false;
    }
    interop::get(
        "users",
        serde_json::json!({ "wheres": [["username", "==", username]] }),
    )
    .await
    .map(|docs| !docs.is_empty())
    .unwrap_or(false)
}

/// Patch a parent doc's groupId after creation (live `ensureParentGroupId`).
pub(crate) async fn ensure_parent_group_id(parent_username: &str, gid: &str) {
    let found = interop::get(
        "users",
        serde_json::json!({ "wheres": [["username", "==", parent_username]] }),
    )
    .await;
    if let Ok(docs) = found {
        if let Some(doc) = docs.first() {
            let _ = interop::set_doc(
                &format!("users/{}", doc.id),
                serde_json::json!({ "groupId": gid }),
                true,
            )
            .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str, role: Role, username: &str) -> User {
        User {
            id: Some(name.into()),
            username: Some(username.into()),
            role: Some(role),
            full_name: Some(name.into()),
            ..User::default()
        }
    }

    #[test]
    fn merged_dedupes_admins_by_id() {
        let group = vec![user("a", Role::Deacon, "a")];
        let admins = vec![
            user("a", Role::Deacon, "a"), // duplicate id → dropped
            user("boss", Role::Admin, "boss"),
        ];
        let merged = merge_lists(&group, &admins, true);
        assert_eq!(merged.len(), 2);
        assert_eq!(merge_lists(&group, &admins, false).len(), 1);
    }

    #[test]
    fn filter_users_search_and_role() {
        let list = vec![
            user("مينا عبد الملك", Role::Deacon, "mina"),
            user("بشلي", Role::Assistant, "beshoy2"),
        ];
        // Role filter keys are the Firestore strings.
        assert_eq!(filter_users(&list, "", "deacon").len(), 1);
        assert_eq!(filter_users(&list, "", "all").len(), 2);
        // Search matches username + full name + phone.
        assert_eq!(filter_users(&list, "mina", "all").len(), 1);
        assert_eq!(filter_users(&list, "بشلي", "all").len(), 1);
        assert_eq!(filter_users(&list, "nope", "all").len(), 0);
    }

    #[test]
    fn linked_parent_resolution() {
        let deacon = user("مينا عبد الملك", Role::Deacon, "mina.abd");
        let list = vec![
            deacon.clone(),
            User {
                role: Some(Role::Parent),
                username: Some("p_mina.abd".into()),
                parent_of_deacon_id: Some("مينا عبد الملك".into()),
                full_name: Some("والد مينا".into()),
                ..User::default()
            },
        ];
        let parent = find_linked_parent(&list, &deacon);
        assert_eq!(parent.and_then(|p| p.username), Some("p_mina.abd".into()));
        // No parent in the list → None.
        let deacon_only = vec![deacon.clone()];
        assert!(find_linked_parent(&deacon_only, &deacon).is_none());
    }
}
