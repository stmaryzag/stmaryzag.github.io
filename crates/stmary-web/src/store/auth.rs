//! Auth store — `onAuthChange` → user doc fetch, legacy re-link + first-user
//! bootstrap semantics (plan §4), OneSignal identify/logout stub interop.

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::interop::{self, AuthIdentity, InteropError};

/// Authenticated identity + user document (provided as app context).
#[derive(Clone, Copy)]
pub struct AuthStore {
    /// Firebase auth uid (present as soon as the auth state fires).
    pub uid: RwSignal<Option<String>>,
    /// `users/{uid}` document (loaded asynchronously after each auth change).
    pub user: RwSignal<Option<User>>,
    /// Whether the initial auth state has been observed (boot finished).
    pub ready: RwSignal<bool>,
}

impl AuthStore {
    /// Installs the app-lifetime `onAuthChange` listener and returns the store.
    pub fn start() -> Self {
        let store = Self {
            uid: RwSignal::new(None),
            user: RwSignal::new(None),
            ready: RwSignal::new(false),
        };
        let (uid_s, user_s, ready_s) = (store.uid, store.user, store.ready);
        interop::on_auth_change(move |ident| {
            ready_s.set(true);
            match ident {
                Some(a) => {
                    uid_s.set(Some(a.uid.clone()));
                    user_s.set(None);
                    leptos::task::spawn_local(async move {
                        match load_user(&a).await {
                            Ok(Some(mut u)) => {
                                u.id = Some(a.uid.clone());
                                user_s.set(Some(u.clone()));
                                crate::interop::onesignal::identify(&u);
                            }
                            Ok(None) => {
                                // Signed in but no user doc yet (approval flows).
                            }
                            Err(e) => {
                                leptos::logging::error!("فشل تحميل بيانات المستخدم: {}", e);
                            }
                        }
                    });
                }
                None => {
                    uid_s.set(None);
                    user_s.set(None);
                }
            }
        });
        store
    }

    /// Signs out (OneSignal logout stub + Firebase signOut; the
    /// `onAuthChange` listener clears the signals).
    pub fn logout(&self) {
        leptos::task::spawn_local(async {
            let _ = interop::sign_out().await;
        });
        crate::interop::onesignal::logout();
    }
}

async fn load_user(a: &AuthIdentity) -> Result<Option<User>, InteropError> {
    match interop::get_doc(&format!("users/{}", a.uid)).await? {
        Some(entry) => {
            let mut u: User = serde_json::from_value(entry.data)
                .map_err(|e| InteropError::new("unmarshal", e.to_string()))?;
            maybe_upgrade_admin(&mut u, a).await;
            Ok(Some(u))
        }
        None => legacy_relink_or_bootstrap(a).await,
    }
}

/// §4 admin cross-check: if the user (by username or email prefix) is
/// registered in the `admin` collection, silently upgrade the role to admin
/// (persisted to the user doc) — live `verifyIsAdmin` parity.
async fn maybe_upgrade_admin(u: &mut User, a: &AuthIdentity) {
    if u.role == Some(Role::Admin) {
        return;
    }
    let username = u.username.clone().unwrap_or_else(|| email_prefix(a));
    if !verify_is_admin(&username, a.email.as_deref()).await {
        return;
    }
    let _ = interop::update_fields(
        &format!("users/{}", a.uid),
        serde_json::json!({ "role": "admin" }),
    )
    .await;
    u.role = Some(Role::Admin);
}

/// Live `verifyIsAdmin(username, email)`: `admin/{username.lower()}` doc,
/// then `admin/{emailPrefix}` (when different) — a doc whose `role` field is
/// `'admin'` grants admin status.
async fn verify_is_admin(username: &str, email: Option<&str>) -> bool {
    let lower = username.to_lowercase();
    if admin_doc_declares(&format!("admin/{lower}")).await {
        return true;
    }
    if let Some(email) = email {
        let prefix = email.split('@').next().unwrap_or_default().to_lowercase();
        if !prefix.is_empty() && prefix != lower {
            return admin_doc_declares(&format!("admin/{prefix}")).await;
        }
    }
    false
}

async fn admin_doc_declares(path: &str) -> bool {
    interop::get_doc(path)
        .await
        .ok()
        .flatten()
        .is_some_and(|d| d.data.get("role").and_then(|v| v.as_str()) == Some("admin"))
}

/// §4 legacy re-link: `username == emailPrefix` → copy the legacy doc to the
/// uid; if no doc at all AND the `users` collection is empty → bootstrap the
/// first user as admin (+ `admin/{username}` registry doc).
async fn legacy_relink_or_bootstrap(a: &AuthIdentity) -> Result<Option<User>, InteropError> {
    let prefix = email_prefix(a);
    let found = interop::get(
        "users",
        serde_json::json!({ "wheres": [["username", "==", prefix]] }),
    )
    .await?;
    if let Some(entry) = found.first() {
        // Re-link: copy the legacy doc to the uid-named doc (§4 verbatim).
        interop::set_doc(&format!("users/{}", a.uid), entry.data.clone(), false).await?;
        let mut u: User = serde_json::from_value(entry.data.clone())
            .map_err(|e| InteropError::new("unmarshal", e.to_string()))?;
        u.id = Some(a.uid.clone());
        return Ok(Some(u));
    }
    first_user_bootstrap(a).await
}

async fn first_user_bootstrap(a: &AuthIdentity) -> Result<Option<User>, InteropError> {
    let all = interop::get("users", serde_json::json!({})).await?;
    if !all.is_empty() {
        return Ok(None);
    }
    let prefix = email_prefix(a);
    let now = interop::now_iso();
    let doc = serde_json::json!({
        "username": prefix,
        "email": a.email,
        "role": "admin",
        "fullName": prefix,
        "groupId": "main",
        "createdAt": now,
    });
    interop::set_doc(&format!("users/{}", a.uid), doc.clone(), false).await?;
    interop::set_doc(
        &format!("admin/{prefix}"),
        serde_json::json!({ "role": "admin", "createdAt": now }),
        false,
    )
    .await?;
    let u: User =
        serde_json::from_value(doc).map_err(|e| InteropError::new("unmarshal", e.to_string()))?;
    Ok(Some(u))
}

fn email_prefix(a: &AuthIdentity) -> String {
    a.email
        .as_deref()
        .and_then(|e| e.split('@').next())
        .unwrap_or_default()
        .to_string()
}
