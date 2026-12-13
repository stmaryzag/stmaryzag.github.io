//! The two `/admin/points` entry modes (plan §7 /admin/points row): the
//! manual ±points form (deacon select + reason + value) and the
//! "نقاط سريعة" keypad card (±5/10/25 presets + deacon chip picker) —
//! both sharing the §5.1 manual-entry write via `super::manual_entry`.

use leptos::prelude::*;

use stmary_core::roles::Role;

use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::{manual_entry, PointsState};

/// The quick keypad presets (live QUICK_VALUES verbatim).
pub(crate) const QUICK_VALUES: [(&str, i64); 6] = [
    ("+5", 5),
    ("+10", 10),
    ("+25", 25),
    ("-5", -5),
    ("-10", -10),
    ("-25", -25),
];

/// True when the selected deacon is staff (no manual points for staff).
fn staff_selected(state: PointsState, selected: &RwSignal<String>) -> bool {
    state
        .deacons
        .get()
        .into_iter()
        .find(|d| d.id.as_deref() == Some(selected.get().as_str()))
        .map(|d| matches!(d.role, Some(Role::Admin) | Some(Role::Assistant)))
        .unwrap_or(false)
}

/// The manual form (deacon select + reason + ±value) — live ManualPoints form.
#[component]
pub(crate) fn ManualForm(
    state: PointsState,
    selected: RwSignal<String>,
    points: RwSignal<String>,
    reason: RwSignal<String>,
    busy: RwSignal<bool>,
    added_by: String,
    added_by_name: String,
    gid: String,
    toasts: Toasts,
) -> impl IntoView {
    let submit = {
        let added_by = added_by.clone();
        let added_by_name = added_by_name.clone();
        let gid = gid.clone();
        move |ev: leptos::ev::SubmitEvent| {
            ev.prevent_default();
            if busy.get() {
                return;
            }
            let sid = selected.get();
            if sid.is_empty() {
                toasts.error("اختر الشماس أولاً.");
                return;
            }
            let deacon = state
                .deacons
                .get()
                .into_iter()
                .find(|d| d.id.as_deref() == Some(sid.as_str()));
            let Some(deacon) = deacon else {
                toasts.error("الشماس غير موجود.");
                return;
            };
            if matches!(deacon.role, Some(Role::Admin) | Some(Role::Assistant)) {
                toasts.error("⚠️ لا يمكن إضافة نقاط لمدير أو مساعد. اختر شماساً عادياً.");
                return;
            }
            let value: i64 = points.get().trim().parse().unwrap_or(i64::MAX);
            if value == i64::MAX || value == 0 {
                toasts.error("عدد النقاط غير صحيح.");
                return;
            }
            let r = reason.get();
            if r.trim().is_empty() {
                toasts.error("أدخل السبب / البيان.");
                return;
            }
            busy.set(true);
            let entry = manual_entry(&deacon, value, &r, &added_by, &added_by_name, &gid);
            let toasts = toasts;
            leptos::task::spawn_local(async move {
                match crate::interop::add_doc("points_log", entry).await {
                    Ok(_) => toasts.success("تمت إضافة النقاط بنجاح!"),
                    Err(e) => toasts.error(format!("حدث خطأ أثناء إضافة النقاط: {}", e.arabic())),
                }
                busy.set(false);
            });
        }
    };

    view! {
        <div class="dd-card pts-manual">
            <form class="mu-form" on:submit=submit>
                <label class="mu-field">
                    <span>"اختر الشماس"</span>
                    <select class="select"
                        prop:value=move || selected.get()
                        on:change=move |ev| selected.set(event_target_value(&ev))>
                        <option value="">"-- اختر --"</option>
                        {state
                            .deacons
                            .get()
                            .into_iter()
                            .map(|d| {
                                let id = d.id.clone().unwrap_or_default();
                                let name = d.full_name.clone().unwrap_or_default();
                                let selected_now = selected.get() == id;
                                view! { <option value=id selected=selected_now>{name}</option> }
                            })
                            .collect_view()}
                    </select>
                    {staff_selected(state, &selected).then(|| view! {
                        <span class="pts-warn">"تحذير: لا يمكن إضافة نقاط لمدير أو مساعد."</span>
                    })}
                </label>
                <label class="mu-field">
                    <span>"السبب / البيان"</span>
                    <input class="input" placeholder="مثال: تصحيح درجات، مكافأة مسابقة…"
                        prop:value=move || reason.get()
                        on:input=move |ev| reason.set(event_target_value(&ev))/>
                </label>
                <label class="mu-field">
                    <span>"عدد النقاط"</span>
                    <input class="input ltr-token" dir="ltr" type="number"
                        placeholder="يمكن إضافة قيمة سالبة للخصم"
                        prop:value=move || points.get()
                        on:input=move |ev| points.set(event_target_value(&ev))/>
                </label>
                <div class="confirm-actions">
                    <button type="submit" class="btn btn-primary" disabled=busy>
                        <Icon name=IconName::Plus size=14/>
                        {move || if busy.get() { "جاري الحفظ…" } else { "إضافة السجل" }}
                    </button>
                </div>
            </form>
        </div>
    }
}

/// The quick keypad card (±presets over the picked deacon chip).
#[component]
pub(crate) fn QuickCard(
    state: PointsState,
    quick_id: RwSignal<String>,
    quick_reason: RwSignal<String>,
    quick_busy: RwSignal<bool>,
    added_by: String,
    added_by_name: String,
    gid: String,
    toasts: Toasts,
) -> impl IntoView {
    let quick_add = {
        let added_by = added_by.clone();
        let added_by_name = added_by_name.clone();
        let gid = gid.clone();
        move |delta: i64| {
            if quick_busy.get() {
                return;
            }
            let qid = quick_id.get();
            if qid.is_empty() {
                toasts.error("اختر الشماس أولاً من القائمة.");
                return;
            }
            let deacon = state
                .deacons
                .get()
                .into_iter()
                .find(|d| d.id.as_deref() == Some(qid.as_str()));
            let Some(deacon) = deacon else {
                toasts.error("الشماس غير موجود.");
                return;
            };
            if matches!(deacon.role, Some(Role::Admin) | Some(Role::Assistant)) {
                toasts.error("⚠️ لا يمكن إضافة نقاط لمدير أو مساعد.");
                return;
            }
            quick_busy.set(true);
            let entry = manual_entry(
                &deacon,
                delta,
                &quick_reason.get(),
                &added_by,
                &added_by_name,
                &gid,
            );
            let name = deacon.full_name.clone().unwrap_or_default();
            let toasts = toasts;
            leptos::task::spawn_local(async move {
                match crate::interop::add_doc("points_log", entry).await {
                    Ok(_) => toasts.success(format!(
                        "تم {} {} نقطة لـ {}!",
                        if delta > 0 { "إضافة" } else { "خصم" },
                        delta.abs(),
                        name
                    )),
                    Err(e) => toasts.error(format!(
                        "حدث خطأ أثناء تسجيل النقاط السريعة: {}",
                        e.arabic()
                    )),
                }
                quick_busy.set(false);
            });
        }
    };

    view! {
        <div class="dd-card pts-quick">
            <p class="adm-note">"اختر الشماس ثم اضغط على زر القيمة لإضافة أو خصم النقاط فوراً."</p>
            <label class="mu-field">
                <span>"السبب (اختياري)"</span>
                <input class="input" placeholder="نقاط سريعة"
                    prop:value=move || quick_reason.get()
                    on:input=move |ev| quick_reason.set(event_target_value(&ev))/>
            </label>
            <div class="pts-chips">
                {state
                    .deacons
                    .get()
                    .into_iter()
                    .map(|d| {
                        let id = d.id.clone().unwrap_or_default();
                        let name = d.full_name.clone().unwrap_or_default();
                        let id2 = id.clone();
                        view! {
                            <button type="button"
                                class=move || if quick_id.get() == id { "pts-chip active" } else { "pts-chip" }
                                on:click=move |_| quick_id.set(id2.clone())>
                                {name}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="pts-keypad">
                {QUICK_VALUES
                    .iter()
                    .map(|(label, delta)| {
                        let delta = *delta;
                        let label = *label;
                        let cls = if delta > 0 { "pts-key pos" } else { "pts-key neg" };
                        let quick_add = quick_add.clone();
                        let disabled = move || quick_id.get().is_empty() || quick_busy.get();
                        view! {
                            <button type="button"
                                class=cls
                                disabled=disabled
                                on:click=move |_| quick_add(delta)>
                                {label}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}
