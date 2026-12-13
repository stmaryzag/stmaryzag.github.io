//! XPBar — animated level-progress fill + remaining-XP text (plan §8.2).
//! ALL level math comes from `stmary-core` (no business math in web).

use leptos::prelude::*;

use crate::ui::number_display::format_grouped;
use stmary_core::gamification::compute_level;

#[component]
pub fn XPBar(
    total_xp: RwSignal<i64>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let title = label.unwrap_or_else(|| "تقدم المستوى".into());
    let pct: RwSignal<f64> = RwSignal::new(0.0);
    let remaining: RwSignal<i64> = RwSignal::new(0);
    let level_info: RwSignal<(u32, &'static str, &'static str)> =
        RwSignal::new((1, "مبتدئ", "#94A3B8"));
    let at_max: RwSignal<bool> = RwSignal::new(false);
    Effect::new(move |prev: Option<i64>| {
        let xp = total_xp.get();
        if prev != Some(xp) {
            let computed = compute_level(xp);
            pct.set(computed.progress_percent);
            level_info.set((
                computed.level.level,
                computed.level.title,
                computed.level.color,
            ));
            at_max.set(computed.next_level.is_none());
            remaining.set(computed.xp_for_next_level - computed.xp_into_level);
        }
        xp
    });
    view! {
        <div class="xp-bar">
            <div class="xp-head">
                <span class="xp-title">{title}</span>
                <span class="xp-level" style=move || format!("color: {}", level_info.get().2)>
                    {move || format!("المستوى {} — {}", level_info.get().0, level_info.get().1)}
                </span>
            </div>
            <div class="xp-track">
                <div class="xp-fill" style=move || format!("inline-size: {:.1}%", pct.get())/>
            </div>
            <div class="xp-remaining">
                {move || {
                    if at_max.get() {
                        "وصلت إلى أعلى مستوى 🌟".to_string()
                    } else {
                        format!("باقي {} XP للمستوى التالي", format_grouped(remaining.get()))
                    }
                }}
            </div>
            <div class="xp-total ltr-token">
                {move || format!("{} XP", format_grouped(total_xp.get()))}
            </div>
        </div>
    }
}
