//! Home `/` — the role dispatcher (plan §4 / §7 row 2): ProtectedRoute
//! semantics (auth + auto-assign missing `groupId` → `main`) then the
//! per-role dashboard. C1 ships the DeaconDashboard, C2 the ParentDashboard,
//! D1a the simplified AdminDashboard, D2 the AssistantDashboard +
//! ChorusAdminDashboard.

use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::group::DEFAULT_GROUP_ID;
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use leptos::prelude::*;
use stmary_core::model::user::User;
use stmary_core::roles::Role;

/// Auto-assigns a missing/empty `groupId` to `main` (ProtectedRoute §4)
/// and returns the user with the fix applied locally.
fn ensure_group(user: User) -> User {
    match user.group_id.as_deref() {
        Some(g) if !g.trim().is_empty() => user,
        _ => {
            let mut fixed = user.clone();
            fixed.group_id = Some(DEFAULT_GROUP_ID.to_string());
            let uid = fixed.id.clone().unwrap_or_default();
            let path = format!("users/{uid}");
            leptos::task::spawn_local(async move {
                let _ = crate::interop::set_doc(
                    &path,
                    serde_json::json!({ "groupId": DEFAULT_GROUP_ID }),
                    true,
                )
                .await;
            });
            fixed
        }
    }
}

#[component]
pub fn Home() -> impl IntoView {
    let auth: AuthStore = expect_context();

    // ProtectedRoute guard: boot finished + no user → back to /login.
    Effect::new(move |_| {
        if auth.ready.get() && auth.user.get().is_none() {
            let router: RouterCtx = expect_context();
            router.navigate("/login");
        }
    });

    view! {
        <div class="home-dispatch">
            {move || {
                match auth.user.get() {
                    None => view! {
                        <div class="center-screen">
                            <Skeleton kind=SkeletonKind::Card/>
                        </div>
                    }
                    .into_any(),
                    Some(user) => dispatch(user),
                }
            }}
        </div>
    }
}

/// Per-role dashboard dispatch (plan §4 role table).
fn dispatch(user: User) -> AnyView {
    let user = ensure_group(user);
    match user.role {
        Some(Role::Deacon) => view! {
            <crate::pages::dashboard::deacon::DeaconDashboard user=user.clone()/>
        }
        .into_any(),
        Some(Role::Parent) => view! {
            <crate::pages::dashboard::parent::ParentDashboard user=user.clone()/>
        }
        .into_any(),
        // D1a: the simplified AdminDashboard (admin only).
        Some(Role::Admin) => view! {
            <crate::pages::dashboard::admin::AdminDashboard user=user.clone()/>
        }
        .into_any(),
        // D2: the assistant + chorus-admin panels.
        Some(Role::Assistant) => view! {
            <crate::pages::dashboard::assistant::AssistantDashboard user=user.clone()/>
        }
        .into_any(),
        Some(Role::ChorusAdmin) => view! {
            <crate::pages::dashboard::chorus_admin::ChorusAdminDashboard user=user.clone()/>
        }
        .into_any(),
        other => view! {
            <crate::pages::stub::StubView
                title="لوحة الخدمة"
                hint=other
                    .map(|_| "هذا الحساب بلا دور مسجل — راجع مدير الخدمة".to_string())
                    .unwrap_or_else(|| "هذا الحساب بلا دور مسجل — راجع مدير الخدمة".to_string())
            />
        }
        .into_any(),
    }
}
