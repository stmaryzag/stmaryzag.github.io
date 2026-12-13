//! WelcomeMoment — first-login hero overlay + first-badge teaser (plan §9.3:
//! "first login → welcome hero overlay + first-badge teaser"). The teaser
//! badge is the live catalog's `first_attendance` (البداية المباركة +50 XP) —
//! imported from core, values never restated here.

use leptos::prelude::*;

use stmary_core::gamification::BADGES;

use web_sys::window;

fn first_badge() -> &'static stmary_core::gamification::Badge {
    BADGES
        .iter()
        .find(|b| b.id == "first_attendance")
        .unwrap_or(&BADGES[0])
}

/// localStorage guard key for the once-ever welcome overlay (§9.3):
/// `welcome_shown_<uid>` — survives logouts/re-logins and devices' private
/// modes alike (missing storage ⇒ treated as not-yet-shown).
fn welcome_key(uid: &str) -> String {
    format!("welcome_shown_{uid}")
}

/// True when the welcome overlay already played for this user.
pub fn welcome_shown(uid: &str) -> bool {
    window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(&welcome_key(uid)).ok().flatten())
        .is_some_and(|v| v == "1")
}

/// Marks the welcome overlay as played for this user.
pub fn mark_welcome_shown(uid: &str) {
    if let Some(Some(storage)) = window().map(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(&welcome_key(uid), "1");
    }
}

#[component]
pub fn WelcomeMoment(
    open: RwSignal<bool>,
    #[prop(optional, into)] name: Option<String>,
) -> impl IntoView {
    let badge = first_badge();
    let greeting = name
        .map(|n| format!("مرحباً بك يا {n}!"))
        .unwrap_or_else(|| "مرحباً بك!".into());
    view! {
        {move || {
            open.get().then(|| {
                view! {
                    <div class="welcome-overlay" role="dialog" aria-label="أهلاً بك">
                        <div class="welcome-hero">
                            <span class="welcome-glow" aria-hidden="true"/>
                            <h1 class="welcome-title">"تطبيق الشمامسة"</h1>
                            <p class="welcome-sub">{greeting.clone()}</p>
                            <div class="welcome-divider" aria-hidden="true"/>
                            <div class="badge-teaser" style=format!("--badge-color: {}", badge.color)>
                                <span class="teaser-icon">{badge.icon}</span>
                                <div class="teaser-body">
                                    <span class="teaser-name">{badge.name}</span>
                                    <span class="teaser-req">{badge.requirement}</span>
                                    <span class="teaser-xp ltr-token">{format!("+{} XP", badge.xp_reward)}</span>
                                </div>
                            </div>
                            <button
                                type="button"
                                class="welcome-cta"
                                on:click=move |_| open.set(false)
                            >
                                "ابدأ رحلتك"
                            </button>
                        </div>
                    </div>
                }
            })
        }}
    }
}
