//! Group (khorus) store — `activeGroupId` signal + localStorage persistence +
//! `resolveEffectiveGroupId` (APP_INVENTORY §6 / live `src/lib/groups.ts`).

use leptos::prelude::*;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::window;

use stmary_core::model::group::Group;
use stmary_core::model::user::User;
use stmary_core::roles::Role;

/// localStorage key — verbatim from the live app (`groups.ts`).
pub const STORAGE_KEY: &str = "deacons.activeGroupId";
/// Default group id — verbatim from the live app (`types.ts`).
pub const DEFAULT_GROUP_ID: &str = "main";

#[derive(Clone, Copy)]
pub struct GroupStore {
    /// The active khorus (switcher state; staff-only control in the live app).
    pub active_group_id: RwSignal<String>,
    /// Live `groups` collection (sorted by `order`).
    pub groups: RwSignal<Vec<Group>>,
}

impl GroupStore {
    /// Installs the app-lifetime groups listener + group-change events.
    pub fn start() -> Self {
        let store = Self {
            active_group_id: RwSignal::new(read_active()),
            groups: RwSignal::new(Vec::new()),
        };
        let groups_s = store.groups;
        let guard = interop_subscribe_groups(groups_s);
        // App-lifetime sub (preflight note 4 pattern).
        guard.leak();
        listen_group_changed(store.active_group_id);
        store
    }

    /// Persists + dispatches `active-group-changed` (live parity).
    pub fn set_active(&self, id: &str) {
        let safe = id.trim();
        let safe = if safe.is_empty() {
            DEFAULT_GROUP_ID
        } else {
            safe
        };
        self.active_group_id.set(safe.to_string());
        persist_active(safe);
        dispatch_group_changed();
    }

    /// APP_INVENTORY §6: staff (admin/assistant/chorus_admin) use the active
    /// (switcher) group; deacons/parents always use their own `groupId`.
    pub fn resolve_effective_group_id(&self, user: Option<&User>) -> String {
        match user.map(|u| u.role) {
            Some(Some(Role::Admin))
            | Some(Some(Role::Assistant))
            | Some(Some(Role::ChorusAdmin)) => self.active_group_id.get(),
            _ => user
                .and_then(|u| u.group_id.clone())
                .filter(|g| !g.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_GROUP_ID.to_string()),
        }
    }

    /// The group document for an effective id (name/color for chips).
    pub fn find(&self, id: &str) -> Option<Group> {
        self.groups
            .get()
            .into_iter()
            .find(|g| g.id.as_deref() == Some(id))
    }

    /// One-shot (untracked) variant for mount-time constants — avoids the
    /// reactive "access outside a tracking context" warning for reads that
    /// are intentionally non-reactive.
    pub fn find_untracked(&self, id: &str) -> Option<Group> {
        self.groups
            .get_untracked()
            .into_iter()
            .find(|g| g.id.as_deref() == Some(id))
    }

    /// Effective group for display (user-aware, falls back to a synthetic doc).
    pub fn effective_group(&self, user: Option<&User>) -> Group {
        let id = self.resolve_effective_group_id(user);
        self.find(&id).unwrap_or_else(|| synthetic_main(&id))
    }
}

fn synthetic_main(id: &str) -> Group {
    Group {
        id: Some(id.to_string()),
        name: Some("الخورس الرئيسي".into()),
        active: Some(true),
        ..Group::default()
    }
}

fn interop_subscribe_groups(groups_s: RwSignal<Vec<Group>>) -> crate::interop::SubGuard {
    match crate::interop::subscribe("groups", serde_json::json!({}), move |docs| {
        // Inject the snapshot doc id into the value first (live spread
        // pattern `{...data, id: doc.id}` — Group docs key their own id).
        let mut list: Vec<Group> = docs
            .iter()
            .filter_map(|d| {
                let mut v = d.data.clone();
                if let Some(map) = v.as_object_mut() {
                    map.insert("id".into(), serde_json::json!(d.id));
                }
                serde_json::from_value(v).ok()
            })
            .collect();
        list.sort_by_key(|g| g.order.unwrap_or_default());
        groups_s.set(list);
    }) {
        Ok(guard) => guard,
        Err(e) => {
            leptos::logging::error!("فشل الاشتراك في الخوارس: {}", e);
            // No listener — keep the empty signal rather than failing the app.
            crate::interop::SubGuard::none()
        }
    }
}

fn read_active() -> String {
    window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(STORAGE_KEY).ok().flatten())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_GROUP_ID.to_string())
}

fn persist_active(id: &str) {
    let _ = window()
        .and_then(|w| w.local_storage().ok().flatten())
        .map(|s| s.set_item(STORAGE_KEY, id));
}

fn dispatch_group_changed() {
    if let Some(w) = window() {
        let ev = web_sys::CustomEvent::new("active-group-changed");
        if let Ok(ev) = ev {
            let _ = w.dispatch_event(&ev);
        }
    }
}

/// Same-tab `active-group-changed` listener (app-lifetime).
fn listen_group_changed(active: RwSignal<String>) {
    let cb: Closure<dyn Fn()> = Closure::new(move || active.set(read_active()));
    if let Some(w) = window() {
        let _ =
            w.add_event_listener_with_callback("active-group-changed", cb.as_ref().unchecked_ref());
    }
    cb.forget();
}
