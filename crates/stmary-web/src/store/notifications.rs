//! Notifications store — the unread-inbox count signal subscribing
//! `userId == me AND read == false` (plan §5.2: the badge sub shape), swapped
//! on every auth change; wired to the shell's BellBadge + nav badges.

use std::cell::RefCell;

use leptos::prelude::*;

use crate::interop::{self, SubGuard};
use crate::store::auth::AuthStore;

#[derive(Clone, Copy)]
pub struct NotificationsStore {
    /// Unread inbox count (bell badge + nav badge; capped "9+" at render).
    pub unread: RwSignal<u32>,
}

thread_local! {
    /// The store's listener guard — swapped on every auth-uid change (Drop →
    /// unsub, §3.2). Held outside the reactive tree (the JS closure is !Send).
    static STORE_SUB: RefCell<Option<SubGuard>> = const { RefCell::new(None) };
}

impl NotificationsStore {
    /// Installs the auth-following unread listener (app-lifetime).
    pub fn start(auth: &AuthStore) -> Self {
        let store = Self {
            unread: RwSignal::new(0),
        };
        let unread_s = store.unread;
        let uid_sig = auth.uid;
        Effect::new(move |_| {
            // Auth change → swap the listener (old guard Drop → unsub, §3.2).
            STORE_SUB.with(|slot| *slot.borrow_mut() = None);
            unread_s.set(0);
            let Some(uid) = uid_sig.get() else {
                return;
            };
            if uid.is_empty() {
                return;
            }
            let guard = interop::subscribe(
                "notifications_inbox",
                serde_json::json!({ "wheres": [["userId", "==", uid], ["read", "==", false]] }),
                move |docs| unread_s.set(docs.len() as u32),
            )
            .ok();
            STORE_SUB.with(|slot| *slot.borrow_mut() = guard);
        });
        store
    }
}
