//! ActionSheet — mobile slide-up sheet (max-height 80vh, safe-area aware,
//! drag handle, plan §7 shell row / §8.2).

use leptos::prelude::*;

#[component]
pub fn ActionSheet(
    open: RwSignal<bool>,
    #[prop(optional, into)] title: Option<String>,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        {move || {
            open.get().then(|| {
                view! {
                    <div class="sheet-overlay" on:click=move |_| open.set(false)>
                        <div class="sheet" role="dialog" aria-modal="true">
                            <span class="sheet-handle" aria-hidden="true"/>
                            <div class="sheet-head">
                                {title.clone().map(|t| view! { <p class="sheet-title">{t}</p> })}
                                <button
                                    type="button"
                                    class="sheet-close"
                                    aria-label="إغلاق"
                                    on:click=move |_| open.set(false)
                                >
                                    "✕"
                                </button>
                            </div>
                            <div class="sheet-body">{children()}</div>
                        </div>
                    </div>
                }
            })
        }}
    }
}
