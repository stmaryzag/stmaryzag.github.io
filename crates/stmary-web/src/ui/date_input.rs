//! DateInput — native date picker + the Arabic weekday name of the selected
//! date (computed by `stmary-core` timeutil — no business math here; plan
//! §8.2 "DateInput (Arabic weekdays)").

use leptos::prelude::*;

use stmary_core::timeutil::{weekday, weekday_name_ar};

#[component]
pub fn DateInput(
    value: RwSignal<String>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let label = label.unwrap_or_else(|| "التاريخ".into());
    view! {
        <label class="date-input">
            <span class="date-label">{label}</span>
            <span class="date-row">
                <input
                    type="date"
                    class="input ltr-token"
                    prop:value=move || value.get()
                    on:input=move |ev| value.set(event_target_value(&ev))
                />
                <span class="weekday-chip">
                    {move || {
                        let name = weekday(&value.get())
                            .and_then(weekday_name_ar)
                            .unwrap_or("—");
                        name.to_string()
                    }}
                </span>
            </span>
        </label>
    }
}
