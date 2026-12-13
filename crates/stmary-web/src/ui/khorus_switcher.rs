//! KhorusSwitcher — prominent colored khorus chips with derived deacon
//! counts + active glow (plan §8.2). Hides the legacy "main" sandbox whenever
//! real khoruses exist (live `GroupSwitcher` semantics — stays the sole
//! fallback when it is the only one).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::group::Group;

const MAIN_ID: &str = "main";
const MAIN_NAME: &str = "الخورس الرئيسي";

/// Live visibility rule: real khoruses exist ⇒ "main" hidden; otherwise
/// "main" alone is kept (data fallback). Shared by the AdminDashboard
/// transfer `<select>` (D1a) — single source for the chip list rule.
pub(crate) fn visible_groups(groups: &[Group]) -> Vec<Group> {
    let real: Vec<Group> = {
        let mut real: Vec<Group> = groups
            .iter()
            .filter(|g| g.active.unwrap_or(true) && g.id.as_deref() != Some(MAIN_ID))
            .cloned()
            .collect();
        real.sort_by_key(|g| g.order.unwrap_or_default());
        real
    };
    if real.is_empty() {
        groups
            .iter()
            .filter(|g| g.id.as_deref() == Some(MAIN_ID))
            .cloned()
            .collect()
    } else {
        real
    }
}

#[component]
pub fn KhorusSwitcher(
    groups: Vec<Group>,
    active: RwSignal<String>,
    #[prop(optional)] counts: Option<Vec<(String, u32)>>,
    #[prop(optional)] on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
) -> impl IntoView {
    let list = visible_groups(&groups);
    if list.is_empty() {
        return view! {
            <div class="khorus-switcher">
                <span class="khorus-empty">"لا توجد خوارس بعد — أنشئها من «الخوارس»."</span>
            </div>
        }
        .into_any();
    }
    view! {
        <div class="khorus-switcher">
            <p class="khorus-title">"تبديل الخورس النشط"</p>
            <div class="khorus-chips">
                {list
                    .into_iter()
                    .map(|g| {
                        let gid = g.id.clone().unwrap_or_default();
                        let gid_class = gid.clone();
                        let gid_aria = gid.clone();
                        let name = g.name.clone().unwrap_or_else(|| MAIN_NAME.into());
                        let color = g.color.clone().unwrap_or_else(|| "#8B5CF6".into());
                        let icon = g.icon.clone().unwrap_or_default();
                        let count = counts
                            .as_ref()
                            .and_then(|c| c.iter().find(|(id, _)| id == &gid))
                            .map(|(_, n)| *n);
                        let active2 = active;
                        let on_select2 = on_select.clone();
                        view! {
                            <button
                                type="button"
                                class=move || {
                                    if active2.get() == gid_class { "khorus-chip chip-selected" } else { "khorus-chip" }
                                }
                                style=format!("--khorus: {color}")
                                title=format!("التبديل إلى {name}")
                                aria-pressed=move || active2.get() == gid_aria
                                on:click=move |_| {
                                    active2.set(gid.clone());
                                    if let Some(cb) = &on_select2 {
                                        cb(gid.clone());
                                    }
                                }
                            >
                                {(!icon.is_empty()).then(|| view! { <span class="khorus-icon">{icon.clone()}</span> })}
                                <span class="khorus-name">{name.clone()}</span>
                                {count.map(|n| view! {
                                    <span class="khorus-count ltr-token">{format!("{} شمامسة", n)}</span>
                                })}
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </div>
    }
    .into_any()
}
