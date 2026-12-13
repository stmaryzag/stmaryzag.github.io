//! `/admin/afetqad` — ManageAfetqad.tsx parity (plan §7): the weekly-calling
//! manager — Friday weekKey header (week-range label), weekly/home tabs, the
//! admin afteqad-points config card (per-khorus settings + legacy mirror),
//! the absentees + algorithmic distribution, clone/reset week, per-task call
//! toggle + notes + the caller-reward award/revert, and the home-visits log
//! (doc + `users.lastHomeVisitDate`). Split: `state.rs` (listeners),
//! `acts.rs` (computations + distribution write), `weeks.rs` (week
//! bookkeeping), `reward.rs` (rewards + settings), `weekly.rs` (controller),
//! `cards.rs` + `rows.rs` (view split), `home.rs`.

pub(crate) mod acts;
pub(crate) mod cards;
pub(crate) mod home;
pub(crate) mod reward;
pub(crate) mod rows;
pub(crate) mod state;
pub(crate) mod weekly;
pub(crate) mod weeks;

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::roles::Role;

use acts::{afq_points, week_range_label};
use reward::save_afteqad_points;
use state::AfqState;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::{forbidden_once, staff_user};

/// The afteqad-points quick presets (live card).
const POINT_PRESETS: [i64; 4] = [20, 30, 50, 100];

#[component]
pub fn AfetqadPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let state = AfqState::start(&groups);

    let tab: RwSignal<usize> = RwSignal::new(0);
    let points_input: RwSignal<String> = RwSignal::new(String::new());
    let saving_points: RwSignal<bool> = RwSignal::new(false);
    let is_admin = user.role == Some(Role::Admin);
    let staff_id = user.id.clone().unwrap_or_default();
    let staff_id_points = staff_id.clone();
    let staff_id_tabs = staff_id.clone();

    // Prefill the points input with the khorus's configured value (follows
    // khorus switches).
    Effect::new(move |_| {
        let points = afq_points(&groups);
        if points_input.get_untracked().is_empty() {
            points_input.set(points.to_string());
        }
    });

    let save_points: Arc<dyn Fn(i64) + Send + Sync> = Arc::new(move |value: i64| {
        if saving_points.get_untracked() || value < 0 {
            if value < 0 {
                toasts.error("يرجى إدخال عدد نقاط صحيح وموجب.");
            }
            return;
        }
        saving_points.set(true);
        let gid = groups.active_group_id.get_untracked();
        let by = staff_id_points.clone();
        let (toasts2, value2, gid2) = (toasts, value, gid);
        leptos::task::spawn_local(async move {
            match save_afteqad_points(&gid2, value2, &by).await {
                Ok(()) => toasts2.success(format!(
                    "تم حفظ نقاط الافتقاد ({value2} نقطة لكل اتصال ناجح) بنجاح ✨"
                )),
                Err(e) => toasts2.error(format!("تعذر حفظ الإعدادات: {}", e.arabic())),
            }
            saving_points.set(false);
        });
    });
    let save_main = save_points.clone();

    view! {
        <div class="dd-page afq-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // banner + tabs
            <div class="dd-card reveal pts-header afq-banner">
                <span class="req-header-icon gold"><Icon name=IconName::Phone/></span>
                <div>
                    <div class="afq-chips">
                        <span class="afq-chip">"نظام الافتقاد الذكي الأسبوعي"</span>
                        <span class="afq-chip gold">
                            <Icon name=IconName::Sparkles size=12/>
                            {move || format!("مكافأة نجح الافتقاد: +{} نقطة عند الحضور", afq_points(&groups))}
                        </span>
                    </div>
                    <h1 class="adm-title">"توزيع ومتابعة افتقاد الشمامسة"</h1>
                    <p class="adm-sub afq-week-label">
                        <Icon name=IconName::Calendar size=14/>
                        {move || week_range_label(&state.effective_week())}
                    </p>
                </div>
                <div class="afq-tabs">
                    <button type="button"
                        class=move || if tab.get() == 0 { "btn btn-primary" } else { "btn btn-soft" }
                        on:click=move |_| tab.set(0)>
                        "الافتقاد الأسبوعي (3 أسماء)"
                    </button>
                    <button type="button"
                        class=move || if tab.get() == 1 { "btn btn-primary" } else { "btn btn-soft" }
                        on:click=move |_| tab.set(1)>
                        "الزيارات المنزلية"
                    </button>
                </div>
            </div>
            // afteqad-points config (admin only)
            {is_admin.then(|| view! {
                <div class="dd-card reveal afq-points-card">
                    <div class="afq-points-info">
                        <span class="afq-points-icon"><Icon name=IconName::Award size=18/></span>
                        <div>
                            <span class="afq-points-title">"مكافأة نقاط نجح الافتقاد"</span>
                            <span class="afq-points-note">"عند تعيين المهمة كمنجز وحضور الشماس المُفتقَد قداس الجمعة التالي تُضاف النقاط آلياً للشماس المتصل."</span>
                        </div>
                        <span class="afq-points-current ltr-token" dir="ltr">
                            {move || format!("{} نقطة", afq_points(&groups))}
                        </span>
                    </div>
                    <div class="afq-points-controls">
                        <label class="afq-points-input">
                            <input class="input ltr-token" type="number" min="0" max="1000" step="5" dir="ltr"
                                prop:value=move || points_input.get()
                                on:input=move |ev| points_input.set(event_target_value(&ev))/>
                            <span>"نقطة"</span>
                        </label>
                        <button type="button" class="btn btn-primary"
                            disabled=move || saving_points.get()
                            on:click=move |_| {
                                let value = points_input.get_untracked().parse::<i64>().unwrap_or(-1);
                                if value < 0 {
                                    toasts.error("يرجى إدخال عدد نقاط صحيح وموجب.");
                                } else {
                                    save_main(value);
                                }
                            }>
                            {move || if saving_points.get() { "جاري الحفظ…" } else { "حفظ التعديل" }}
                        </button>
                        {POINT_PRESETS.iter().map(|preset| {
                            let value = *preset;
                            let label = value.to_string();
                            let label_text = label.clone();
                            let save = save_points.clone();
                            let selected = move || afq_points(&groups) == value;
                            view! {
                                <button type="button"
                                    class=move || if selected() { "req-status-btn active" } else { "req-status-btn" }
                                    on:click=move |_| {
                                        points_input.set(label.clone());
                                        save(value);
                                    }>
                                    {label_text}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                </div>
            })}
            // tabs content
            {move || match tab.get() {
                0 => view! {
                    <weekly::WeeklyTab state=state groups=groups toasts=toasts
                        staff_id=staff_id_tabs.clone()/>
                }.into_any(),
                _ => view! {
                    <home::HomeTab state=state groups=groups toasts=toasts
                        staff_id=staff_id_tabs.clone()/>
                }.into_any(),
            }}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    #[test]
    fn presets_match_live() {
        assert_eq!(super::POINT_PRESETS, [20, 30, 50, 100]);
    }

    // `today_str` reads the JS clock — only meaningful on the wasm target
    // (js_sys::Date panics off-wasm; the pure label math is covered by
    // afetqad/acts.rs tests).
    #[cfg(target_family = "wasm")]
    #[test]
    fn today_str_shape() {
        let s = crate::pages::admin::today_str();
        assert_eq!(s.len(), 10);
        assert!(s.starts_with(|c: char| c.is_ascii_digit()));
    }
}
