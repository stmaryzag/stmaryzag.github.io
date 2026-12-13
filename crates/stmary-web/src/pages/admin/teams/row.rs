//! One team row (ManageTeams.tsx parity): inline rename (button ⇄ input
//! with a reactive hidden flip), the member-count chip and the delete arm.

use std::sync::Arc;

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};

/// One team row: inline rename + delete.
#[component]
pub(super) fn TeamRow(
    team: serde_json::Value,
    rename_id: RwSignal<Option<String>>,
    rename_value: RwSignal<String>,
    on_rename: Arc<dyn Fn(String) + Send + Sync>,
    on_delete: Arc<dyn Fn(serde_json::Value) + Send + Sync>,
) -> impl IntoView {
    let id = team
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let tname = team
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let members = team
        .get("memberIds")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let (id_a, id_b, id_c) = (id.clone(), id.clone(), id.clone());
    let name_b = tname.clone();
    let rename = on_rename.clone();
    view! {
        <div class="tm-row">
            <span class="tm-row-icon"><Icon name=IconName::Users size=16/></span>
            <div class="tm-row-main">
                // inline rename (button ⇄ input, reactive hidden)
                <button type="button" class="tm-row-name"
                    class:hidden=move || rename_id.get().as_deref() == Some(id_a.as_str())
                    title="إعادة التسمية"
                    on:click=move |_| {
                        rename_value.set(name_b.clone());
                        rename_id.set(Some(id_b.clone()));
                    }>
                    {tname.clone()}
                </button>
                <input class="input tm-rename-input" placeholder="اسم الفريق"
                    class:hidden=move || rename_id.get().as_deref() != Some(id_c.as_str())
                    prop:value=move || rename_value.get()
                    on:input=move |ev| rename_value.set(event_target_value(&ev))
                    on:change=move |_| rename(id.clone())/>
                <span class="chip">{format!("{members} عضو")}</span>
            </div>
            <button type="button" class="adm-icon-btn" title="حذف الفريق"
                on:click=move |_| on_delete(team.clone())>
                <Icon name=IconName::X size=14/>
            </button>
        </div>
    }
}
