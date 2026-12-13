//! Field-builder + pickers for the khorus editor (plan §6): the editor
//! payload builder (name/description/color/icon/order/settings/active), the
//! icon quick-set and color palette tables, and the staff checkbox picker
//! used for both the أدمن الخورس and الخدام lists.

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::ui::icon::{Icon, IconName};

/// The icon quick-set (live emoji set).
pub(super) const ICONS: &[&str] = &["🕊️", "⛪", "🎶", "✨", "🔔", "👑", "🎸", "🎼"];

/// The color palette (live hex set).
pub(super) const PALETTE: &[&str] = &[
    "#3B82F6", "#8B5CF6", "#EC4899", "#10B981", "#F59E0B", "#EF4444", "#06B6D4", "#6366F1",
];

/// Builds the editor payload fields (name/description/color/icon/order/
/// settings/active) — merged into the ONE group op of the assign batch.
#[allow(clippy::too_many_arguments)] // plain field-bag helper
pub(super) fn group_fields(
    name: &str,
    description: &str,
    color: &str,
    icon: &str,
    order: i64,
    active: bool,
    amount: i64,
    points: i64,
    call_points: i64,
    competitions: bool,
) -> serde_json::Value {
    serde_json::json!({
        "name": name.trim(),
        "description": description.trim(),
        "color": color,
        "icon": icon.trim(),
        "order": order,
        "active": active,
        "settings": {
            "monthlySubscriptionAmount": amount,
            "subscriptionPoints": points,
            "afetqadCallPoints": call_points,
            "enableInterGroupCompetitions": competitions,
        },
    })
}

/// One staff picker — a checkbox list of staff users (live parity).
#[component]
pub(super) fn StaffPicker(
    list: RwSignal<Vec<String>>,
    users: RwSignal<Vec<User>>,
    on_toggle: Arc<dyn Fn(RwSignal<Vec<String>>, String) + Send + Sync>,
) -> impl IntoView {
    view! {
        <div class="grp-picker">
            {move || {
                let staff = users.get();
                if staff.is_empty() {
                    return view! { <p class="adm-muted">"لا يوجد مستخدمون بهذا الدور."</p> }.into_any();
                }
                let list2 = list;
                let on_toggle = on_toggle.clone();
                staff.into_iter().map(move |u| {
                    let uid = u.id.clone().unwrap_or_default();
                    let uid2 = uid.clone();
                    let label = u.full_name.clone().unwrap_or_default();
                    let uname = u.username.clone().unwrap_or_default();
                    let list3 = list2;
                    let on_toggle2 = on_toggle.clone();
                    view! {
                        <button type="button" class="grp-pick-user" class:on=move || list3.get().contains(&uid)
                            on:click=move |_| on_toggle2(list3, uid2.clone())>
                            <Icon name=IconName::UserCheck size=14/>
                            <span class="grp-pick-name">{label.clone()}</span>
                            <span class="adm-muted ltr-token" dir="ltr">"@"{uname.clone()}</span>
                        </button>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}
