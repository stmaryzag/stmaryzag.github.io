//! The khorus editor modal (plan §6): rename/description/color/icon/settings,
//! the أدمن الخورس / الخدام pickers → the ONE `assign_khorus_staff` batch
//! (group arrays + denormalized names + user `assignedGroupIds`/
//! `adminOfGroupIds`), and new-khorus creation (setDoc with the full doc —
//! staff arrays ride the same assign plan). The field builder, icon/color
//! tables and the StaffPicker component live in `editor_fields.rs`
//! (file-budget split).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::assign::assign_khorus_staff;
use stmary_core::model::group::{Group, GroupSettings};

use super::editor_fields::{group_fields, StaffPicker, ICONS, PALETTE};
use super::state::{next_chorus_order, GroupsState};
use crate::interop;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;

#[derive(Clone)]
pub(crate) struct EditorTargets {
    /// `None` ⇒ a NEW khorus (setDoc with createdAt).
    pub group: Option<Group>,
}

/// The save action: runs `assign_khorus_staff` and executes the plan + the
/// editor fields through ONE atomic batch (§6 unification of the two live
/// divergent paths — DIFFERENCES.md §staff-assign).
pub(super) fn save_group(
    state: &GroupsState,
    toasts: &Toasts,
    targets: &EditorTargets,
    doc_id: &str,
    fields: serde_json::Value,
    admin_ids: &[String],
    servant_ids: &[String],
) {
    // The assign plan needs the group doc's CURRENT staff arrays (for the
    // user-diff) — the live store copy, or an empty doc for a new khorus.
    let mut group = targets.group.clone().unwrap_or_else(|| Group {
        id: Some(doc_id.to_string()),
        ..Group::default()
    });
    if group.id.is_none() {
        group.id = Some(doc_id.to_string());
    }
    let staff = state.staff_universe();
    let plan = assign_khorus_staff(&group, admin_ids, servant_ids, &staff);
    // ONE group op: the assign fields + the editor fields (a Firestore batch
    // may touch a doc only once).
    let mut ops: Vec<serde_json::Value> = Vec::new();
    {
        let mut data = plan.group.data.clone();
        if let (Some(dst), Some(src)) = (data.as_object_mut(), fields.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        let mut op = serde_json::to_value(&plan.group).unwrap_or_default();
        if let Some(obj) = op.as_object_mut() {
            obj.insert("data".into(), data);
        }
        ops.push(op);
    }
    ops.extend(
        plan.users
            .iter()
            .filter_map(|op| serde_json::to_value(op).ok()),
    );
    let batch = serde_json::json!({ "ops": ops });
    let toasts2 = *toasts;
    leptos::task::spawn_local(async move {
        match interop::batch(batch).await {
            Ok(()) => toasts2.success("تم حفظ بيانات الخورس بنجاح ✅"),
            Err(e) => toasts2.error(format!("تعذر حفظ الخورس: {}", e.arabic())),
        }
    });
}

/// The new-khorus creation (setDoc with createdAt + staff via the plan).
pub(super) fn create_group(
    state: &GroupsState,
    toasts: &Toasts,
    doc_id: &str,
    fields: serde_json::Value,
    admin_ids: &[String],
    servant_ids: &[String],
) {
    let group = Group {
        id: Some(doc_id.to_string()),
        ..Group::default()
    };
    let staff = state.staff_universe();
    let plan = assign_khorus_staff(&group, admin_ids, servant_ids, &staff);
    let mut data = plan.group.data.clone();
    if let (Some(dst), Some(src)) = (data.as_object_mut(), fields.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    if let Some(dst) = data.as_object_mut() {
        dst.insert("code".into(), serde_json::json!(doc_id));
        dst.insert("createdAt".into(), serde_json::json!(interop::now_iso()));
    }
    let path = format!("groups/{doc_id}");
    let ops: Vec<serde_json::Value> = plan
        .users
        .iter()
        .filter_map(|op| serde_json::to_value(op).ok())
        .collect();
    let batch = serde_json::json!({ "ops": ops });
    let toasts2 = *toasts;
    leptos::task::spawn_local(async move {
        match interop::set_doc(&path, data, false).await {
            Ok(()) => {
                if !ops.is_empty() {
                    let _ = interop::batch(batch).await;
                }
                toasts2.success("تم إنشاء الخورس بنجاح ✅");
            }
            Err(e) => toasts2.error(format!("تعذر إنشاء الخورس: {}", e.arabic())),
        }
    });
}

#[component]
pub fn GroupEditor(
    open: RwSignal<bool>,
    state: GroupsState,
    groups: GroupStore,
    toasts: Toasts,
    targets: RwSignal<Option<EditorTargets>>,
) -> impl IntoView {
    let name: RwSignal<String> = RwSignal::new(String::new());
    let description: RwSignal<String> = RwSignal::new(String::new());
    let code: RwSignal<String> = RwSignal::new(String::new());
    let color: RwSignal<String> = RwSignal::new("#8B5CF6".into());
    let icon: RwSignal<String> = RwSignal::new("🕊️".into());
    let active: RwSignal<bool> = RwSignal::new(true);
    let amount: RwSignal<String> = RwSignal::new("30".into());
    let points: RwSignal<String> = RwSignal::new("300".into());
    let call_points: RwSignal<String> = RwSignal::new("50".into());
    let competitions: RwSignal<bool> = RwSignal::new(true);
    let admin_ids: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let servant_ids: RwSignal<Vec<String>> = RwSignal::new(Vec::new());

    // Load the edited group's fields when the editor opens.
    Effect::new(move |_| {
        let Some(t) = targets.get() else {
            return;
        };
        if !open.get() {
            return;
        }
        match t.group {
            Some(g) => {
                name.set(g.name.clone().unwrap_or_default());
                description.set(g.description.clone().unwrap_or_default());
                code.set(g.code.clone().unwrap_or_default());
                color.set(g.color.clone().unwrap_or_else(|| "#8B5CF6".into()));
                icon.set(g.icon.clone().unwrap_or_else(|| "🕊️".into()));
                active.set(g.active.unwrap_or(true));
                let s = g.settings.clone().unwrap_or_else(GroupSettings::default);
                amount.set(s.monthly_subscription_amount.unwrap_or(30).to_string());
                points.set(s.subscription_points.unwrap_or(300).to_string());
                call_points.set(s.afteqad_call_points.unwrap_or(50).to_string());
                competitions.set(s.enable_inter_group_competitions.unwrap_or(true));
                admin_ids.set(g.admin_ids.clone().unwrap_or_default());
                servant_ids.set(g.servant_ids.clone().unwrap_or_default());
            }
            None => {
                name.set(String::new());
                description.set(String::new());
                code.set(String::new());
                color.set("#8B5CF6".into());
                icon.set("🕊️".into());
                active.set(true);
                amount.set("30".into());
                points.set("300".into());
                call_points.set("50".into());
                competitions.set(true);
                admin_ids.set(Vec::new());
                servant_ids.set(Vec::new());
            }
        }
    });

    let toggle_in: Arc<dyn Fn(RwSignal<Vec<String>>, String) + Send + Sync> =
        Arc::new(|list: RwSignal<Vec<String>>, id: String| {
            list.update(|l| {
                if l.contains(&id) {
                    l.retain(|x| *x != id);
                } else {
                    l.push(id);
                }
            });
        });

    let save = {
        let (groups, state, toasts, targets) = (groups, state, toasts, targets);
        let (
            name,
            description,
            code,
            color,
            icon,
            active,
            amount,
            points,
            call_points,
            competitions,
            admin_ids,
            servant_ids,
            open,
        ) = (
            name,
            description,
            code,
            color,
            icon,
            active,
            amount,
            points,
            call_points,
            competitions,
            admin_ids,
            servant_ids,
            open,
        );
        move |_: leptos::ev::MouseEvent| {
            let n = name.get().trim().to_string();
            if n.is_empty() {
                toasts.error("يرجى إدخال اسم الخورس");
                return;
            }
            let t = targets.get();
            let fields = group_fields(
                &n,
                &description.get(),
                &color.get(),
                &icon.get(),
                t.as_ref()
                    .and_then(|x| x.group.as_ref())
                    .and_then(|g| g.order)
                    .unwrap_or_else(|| next_chorus_order(&groups)),
                active.get(),
                amount.get().parse::<i64>().unwrap_or(30),
                points.get().parse::<i64>().unwrap_or(300),
                call_points.get().parse::<i64>().unwrap_or(50),
                competitions.get(),
            );
            let doc_id = {
                let existing = t
                    .as_ref()
                    .and_then(|x| x.group.as_ref())
                    .and_then(|g| g.id.clone())
                    .unwrap_or_default();
                if !existing.is_empty() {
                    existing
                } else {
                    let c = code.get().trim().to_string();
                    if !c.is_empty() {
                        c
                    } else {
                        n.split_whitespace()
                            .collect::<Vec<&str>>()
                            .join("_")
                            .to_lowercase()
                    }
                }
            };
            let (admins, servants) = (admin_ids.get(), servant_ids.get());
            let tgt = targets.get();
            if tgt.as_ref().is_some_and(|t| t.group.is_some()) {
                if let Some(t) = tgt {
                    save_group(&state, &toasts, &t, &doc_id, fields, &admins, &servants);
                }
            } else {
                create_group(&state, &toasts, &doc_id, fields, &admins, &servants);
            }
            open.set(false);
        }
    };

    view! {
        <Modal open=open title="بيانات الخورس">
            <div class="grp-editor">
                <input class="input" placeholder="اسم الخورس *"
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <input class="input" placeholder="وصف الخورس"
                    prop:value=move || description.get()
                    on:input=move |ev| description.set(event_target_value(&ev))/>
                {move || {
                    (targets.get().is_some_and(|t| t.group.is_none())).then(|| view! {
                        <input class="input ltr-token" placeholder="كود الخورس (مثال: chorus_14)"
                            prop:value=move || code.get()
                            on:input=move |ev| code.set(event_target_value(&ev))/>
                    })
                }}
                // icon + color rows
                <div class="grp-icon-row">
                    {ICONS.iter().map(|ic| {
                        let ic2 = *ic;
                        let icon2 = icon;
                        view! {
                            <button type="button" class="grp-icon-pick" class:on=move || icon2.get() == ic2
                                on:click=move |_| icon2.set(ic2.to_string())>
                                {ic2}
                            </button>
                        }
                    }).collect_view()}
                </div>
                <div class="grp-icon-row">
                    {PALETTE.iter().map(|c| {
                        let c2 = *c;
                        let color2 = color;
                        view! {
                            <button type="button" class="grp-color-pick" class:on=move || color2.get() == c2
                                style=format!("background: {c2}")
                                on:click=move |_| color2.set(c2.to_string())>
                            </button>
                        }
                    }).collect_view()}
                    <input class="input ltr-token grp-color-input" type="color"
                        prop:value=move || color.get()
                        on:input=move |ev| color.set(event_target_value(&ev))/>
                </div>
                // settings
                <div class="ast-ctl-row">
                    <label class="req-label">
                        <span>"الاشتراك الشهري (ج.م)"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || amount.get()
                            on:input=move |ev| amount.set(event_target_value(&ev))/>
                    </label>
                    <label class="req-label">
                        <span>"نقاط الاشتراك"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || points.get()
                            on:input=move |ev| points.set(event_target_value(&ev))/>
                    </label>
                </div>
                <div class="ast-ctl-row">
                    <label class="req-label">
                        <span>"نقاط الافتقاد"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || call_points.get()
                            on:input=move |ev| call_points.set(event_target_value(&ev))/>
                    </label>
                    <label class="req-label grp-check">
                        <input type="checkbox"
                            prop:checked=move || competitions.get()
                            on:input=move |ev| competitions.set(event_target_checked(&ev))/>
                        <span>"تمكين المسابقات"</span>
                    </label>
                </div>
                // pickers (user checkbox lists)
                <h4 class="grp-picker-title">"أدمن الخورس"</h4>
                <StaffPicker list=admin_ids users=state.chorus_admins on_toggle=toggle_in.clone()/>
                <h4 class="grp-picker-title">"الخدام"</h4>
                <StaffPicker list=servant_ids users=state.assistants on_toggle=toggle_in.clone()/>
                <div class="ast-ctl-row grp-check">
                    <label class="grp-check">
                        <input type="checkbox"
                            prop:checked=move || active.get()
                            on:input=move |ev| active.set(event_target_checked(&ev))/>
                        <span>"الخورس مفعّل"</span>
                    </label>
                    <button type="button" class="btn btn-primary" on:click=save>
                        <Icon name=IconName::Check size=14/>
                        "حفظ الخورس"
                    </button>
                </div>
            </div>
        </Modal>
    }
}
