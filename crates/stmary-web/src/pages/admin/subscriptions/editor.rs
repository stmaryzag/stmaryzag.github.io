//! The admin-only group-scoped subscription points editor (split from
//! `subscriptions.rs`): input + presets + save — writes the group `settings`
//! and mirrors to `system_settings/general_config` (`acts.rs` write path).

use leptos::prelude::*;

use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::acts::{save_points_setting, scoped_amount_points};
use super::SubsState;

/// The amount/points editor card (admins only — live parity).
#[component]
pub(crate) fn SubsEditor(
    state: SubsState,
    groups: GroupStore,
    reviewer_id: String,
    points_input: RwSignal<String>,
    saving: RwSignal<bool>,
    toasts: Toasts,
    is_admin: bool,
) -> impl IntoView {
    // Editor input defaults to the current group-scoped value.
    Effect::new(move |_| {
        let g = groups
            .find(&groups.active_group_id.get())
            .unwrap_or_default();
        let (_, points) = scoped_amount_points(&g, state.system_points.get());
        points_input.set(points.to_string());
    });

    let save_points = {
        let reviewer_id = reviewer_id.clone();
        move |_: leptos::ev::MouseEvent| {
            if saving.get() {
                return;
            }
            let value: i64 = points_input.get().trim().parse().unwrap_or(-1);
            if value < 0 {
                toasts.error("يرجى إدخال عدد نقاط صحيح وموجب.");
                return;
            }
            let Some(group) = groups.find_untracked(&groups.active_group_id.get_untracked()) else {
                toasts.error("لا يوجد خورس نشط لضبط إعداداته.");
                return;
            };
            let updated_by = reviewer_id.clone();
            saving.set(true);
            leptos::task::spawn_local(async move {
                match save_points_setting(&group, value, &updated_by).await {
                    Ok(()) => toasts.success(format!(
                        "تم حفظ نقاط الاشتراك ({value} نقطة) لخورس «{}» ✨",
                        group.name.clone().unwrap_or_default()
                    )),
                    Err(e) => toasts.error(format!("تعذر حفظ الإعدادات: {}", e.arabic())),
                }
                saving.set(false);
            });
        }
    };

    view! {
        {is_admin.then(|| view! {
            <div class="dd-card subs-settings">
                <div class="subs-settings-main">
                    <span class="subs-settings-icon"><Icon name=IconName::Sparkles/></span>
                    <div>
                        <h3 class="adm-section-title">"مكافأة نقاط سداد الاشتراك الشهري"</h3>
                        <p class="adm-note">
                            "تُضاف هذه النقاط تلقائياً لرصيد الشماس فور تسجيل الدفع، وتُخصم عند الإلغاء — تُطبَّق على الخورس النشط وتُحفظ في إعداداته مع النسخة العامة."
                        </p>
                    </div>
                </div>
                <div class="subs-settings-input">
                    <input class="input" type="number" min="0" max="5000" step="10"
                        prop:value=move || points_input.get()
                        on:input=move |ev| points_input.set(event_target_value(&ev))/>
                    <span class="subs-points-unit">"نقطة"</span>
                    <button type="button" class="btn btn-primary" disabled=saving on:click=save_points>
                        {move || if saving.get() { "جاري الحفظ…" } else { "حفظ التعديل" }}
                    </button>
                    <span class="subs-presets">
                        {[100, 200, 300, 500].map(|v| {
                            let val = v.to_string();
                            view! {
                                <button type="button" class="subs-preset"
                                    on:click=move |_| points_input.set(val.clone())>
                                    {v}
                                </button>
                            }
                        })}
                    </span>
                </div>
            </div>
        })}
    }
}
