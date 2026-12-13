//! One per-activity row card (ManageActivities.tsx parity): name + category
//! label + approval chip, the inline points editor (chip ⇄ input with a
//! reactive hidden flip), the activate/deactivate toggle and the delete arm
//! (which routes through the page's confirm dialog).

use std::sync::Arc;

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};

use super::support::category_label;

/// A single `activity_types` row.
#[component]
pub(super) fn ActivityCard(
    act: serde_json::Value,
    edit_id: RwSignal<Option<String>>,
    edit_value: RwSignal<String>,
    save_pts: Arc<dyn Fn(String) + Send + Sync>,
    toggle: Arc<dyn Fn(serde_json::Value) + Send + Sync>,
    delete: Arc<dyn Fn(String) + Send + Sync>,
) -> impl IntoView {
    // Static per-card values (a row doc never mutates its own shape).
    let id = act
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let name = act
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let pts = act
        .get("defaultPoints")
        .and_then(|v| v.as_i64())
        .unwrap_or_default();
    let active = act.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
    let approval_on = act
        .get("requiresApproval")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let cat = act
        .get("category")
        .and_then(|v| v.as_str())
        .unwrap_or("other");
    let cat_label = category_label(cat);
    view! {
        <div class="act-card" class:off=!active>
            <div class="act-card-main">
                <p class="act-card-name">{name.clone()}</p>
                <span class="adm-muted">{cat_label.clone()}</span>
                {approval_on.then(|| view! { <span class="chip">"موافقة مطلوبة"</span> })}
            </div>
            <div class="act-card-side">
                // inline points editing (chip ⇄ input, reactive hidden)
                <div class="act-pts-wrap">
                    {let (id_a, id_b) = (id.clone(), id.clone());
                    view! {
                    <button type="button" class="chip gold act-pts"
                        class:hidden=move || edit_id.get().as_deref() == Some(id_a.as_str())
                        title="تعديل النقاط"
                        on:click=move |_| {
                            edit_value.set(pts.to_string());
                            edit_id.set(Some(id_b.clone()));
                        }>
                        {format!("+{pts} نقطة")}
                    </button>
                    }}
                    {let (id_c, id_d) = (id.clone(), id.clone());
                    view! {
                    <input class="input act-pts-input" type="number" inputmode="numeric"
                        class:hidden=move || edit_id.get().as_deref() != Some(id_c.as_str())
                        prop:value=move || edit_value.get()
                        on:input=move |ev| edit_value.set(event_target_value(&ev))
                        on:change=move |_| save_pts(id_d.clone())/>
                    }}
                </div>
                <button type="button" class="btn btn-soft"
                    on:click=move |_| toggle(act.clone())>
                    {if active { "إيقاف" } else { "تفعيل" }}
                </button>
                <button type="button" class="adm-icon-btn" title="حذف"
                    on:click=move |_| delete(id.clone())>
                    <Icon name=IconName::X size=14/>
                </button>
            </div>
        </div>
    }
}
