//! `/admin/activities` — ManageActivities.tsx parity (plan §7): CRUD of the
//! khorus's `activity_types` (name / defaultPoints / category /
//! requiresApproval / active with inline points editing), the seed-defaults
//! button (القداس 100 / الحصة 80 / العشية 50 / التسبحة 50 / نشاط آخر 10 +
//! approval — skipped when the name already exists), and the copy-from-group
//! modal (activities of another khorus are copied in, same-name skipped).
//! Row rendering lives in `activities/card.rs`; tables and mappers in
//! `activities/support.rs`.

mod card;
pub(crate) mod support;

use std::sync::Arc;

use leptos::prelude::*;

use crate::interop::{self, DocEntry};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;
use card::ActivityCard;
use support::{category_opts, parse_acts, ACT_GUARDS};

#[component]
pub fn ActivitiesPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let acts: RwSignal<Vec<serde_json::Value>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    // form state
    let name: RwSignal<String> = RwSignal::new(String::new());
    let points: RwSignal<String> = RwSignal::new("10".into());
    let category: RwSignal<String> = RwSignal::new("liturgy".into());
    let approval: RwSignal<bool> = RwSignal::new(false);
    let busy: RwSignal<bool> = RwSignal::new(false);
    // inline points editing
    let edit_id: RwSignal<Option<String>> = RwSignal::new(None);
    let edit_value: RwSignal<String> = RwSignal::new(String::new());
    // copy modal
    let copy_open: RwSignal<bool> = RwSignal::new(false);
    let copy_target: RwSignal<String> = RwSignal::new(String::new());
    let copying: RwSignal<bool> = RwSignal::new(false);
    // delete confirm
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<String>> = RwSignal::new(None);

    Effect::new(move |prev: Option<String>| {
        let gid = groups.active_group_id.get();
        if prev.is_some() && prev != Some(gid.clone()) {
            acts.set(Vec::new());
            loaded.set(false);
        }
        let a = acts;
        let ld = loaded;
        let guard = interop::subscribe_err(
            "activity_types",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            move |docs: &[DocEntry]| {
                a.set(parse_acts(docs));
                ld.set(true);
            },
            |e| leptos::logging::error!("فشل الاشتراك في الأنشطة: {e}"),
        );
        if let Ok(g) = guard {
            ACT_GUARDS.with(|s| *s.borrow_mut() = vec![g]);
        }
        gid
    });

    let gid_now = move || groups.active_group_id.get_untracked();

    let add = move |_: leptos::ev::MouseEvent| {
        let n = name.get().trim().to_string();
        let pts = points.get().parse::<i64>().unwrap_or(0);
        if n.is_empty() {
            toasts.error("يرجى إدخال اسم النشاط أو القداس.");
            return;
        }
        if busy.get() {
            return;
        }
        busy.set(true);
        let doc = serde_json::json!({
            "name": n,
            "defaultPoints": pts,
            "category": category.get(),
            "requiresApproval": approval.get(),
            "active": true,
            "groupId": gid_now(),
        });
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::add_doc("activity_types", doc).await {
                Ok(_) => toasts2.success("تمت إضافة النشاط بنجاح ✅"),
                Err(e) => toasts2.error(format!("تعذر إضافة النشاط: {}", e.arabic())),
            }
            name.set(String::new());
            points.set("10".into());
            approval.set(false);
            busy.set(false);
        });
    };

    // Seed defaults (skip same-name activities of THIS group only) — the
    // shared seed-defaults flow (support::seed_default_activities).
    let seed = move |_: leptos::ev::MouseEvent| {
        support::seed_default_activities(gid_now(), toasts, busy);
    };

    // Copy from another khorus (same-name skipped) — see support::copy_acts.
    let copy = support::copy_acts(busy, copy_open, copy_target, groups, toasts);

    let save_points: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |id: String| {
        let pts = edit_value.get_untracked().parse::<i64>().unwrap_or(-1);
        if pts < 0 {
            toasts.error("قيمة النقاط غير صالحة.");
            edit_id.set(None);
            return;
        }
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::update_fields(
                &format!("activity_types/{id}"),
                serde_json::json!({ "defaultPoints": pts }),
            )
            .await
            {
                Ok(()) => toasts2.success("تم تحديث النقاط ✅"),
                Err(e) => toasts2.error(format!("تعذر تحديث النقاط: {}", e.arabic())),
            }
            edit_id.set(None);
        });
    });

    let toggle_active: Arc<dyn Fn(serde_json::Value) + Send + Sync> =
        Arc::new(move |a: serde_json::Value| {
            let id = a
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let active = a.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                if let Err(e) = interop::update_fields(
                    &format!("activity_types/{id}"),
                    serde_json::json!({ "active": !active }),
                )
                .await
                {
                    toasts2.error(format!("تعذر تغيير حالة النشاط: {}", e.arabic()));
                }
            });
        });

    // Delete arm — opens the page-level confirm dialog for this row id.
    let delete: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |id: String| {
        pending_del.set(Some(id));
        confirm_open.set(true);
    });

    let on_confirm: ConfirmFn = {
        std::sync::Arc::new(move |_ev| {
            if let Some(id) = pending_del.get() {
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    match interop::del_doc(&format!("activity_types/{id}")).await {
                        Ok(()) => toasts2.success("تم حذف النشاط"),
                        Err(e) => toasts2.error(format!("تعذر حذف النشاط: {}", e.arabic())),
                    }
                });
            }
            pending_del.set(None);
        })
    };

    let other_groups = move || {
        groups
            .groups
            .get()
            .into_iter()
            .filter_map(|g| {
                let id = g.id?;
                let own = id == groups.active_group_id.get();
                (!own).then(|| (id, g.name.unwrap_or_default()))
            })
            .collect::<Vec<(String, String)>>()
    };

    view! {
        <div class="dd-page act-page">
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::CalendarCheck/></span>
                <div>
                    <h1 class="adm-title">"أنواع الأنشطة والقداسات"</h1>
                    <p class="adm-sub">"تحديد القداسات الأسبوعية، قداسات وسط الأسبوع، وحصص الألحان والاعترافات"</p>
                </div>
                <button type="button" class="btn btn-soft" disabled=move || busy.get()
                    on:click=seed>
                    <Icon name=IconName::Sparkles size=14/>
                    "إضافة حزمة القداسات الافتراضية"
                </button>
                <button type="button" class="btn btn-soft" on:click=move |_| copy_open.set(true)>
                    <Icon name=IconName::Copy size=14/>
                    "نسخ من خورس آخر"
                </button>
            </div>
            // add form
            <div class="dd-card reveal act-form">
                <input class="input" placeholder="اسم النشاط أو القداس *"
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <div class="ast-ctl-row">
                    <label class="req-label">
                        <span>"النقاط الافتراضية"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || points.get()
                            on:input=move |ev| points.set(event_target_value(&ev))/>
                    </label>
                    <label class="req-label">
                        <span>"التصنيف"</span>
                        <Select value=category options=category_opts() aria_label="التصنيف"/>
                    </label>
                    <label class="req-label act-check">
                        <input type="checkbox"
                            prop:checked=move || approval.get()
                            on:change=move |ev| approval.set(event_target_checked(&ev))/>
                        <span>"يتطلب موافقة"</span>
                    </label>
                </div>
                <button type="button" class="btn btn-primary" disabled=move || busy.get()
                    on:click=add>
                    <Icon name=IconName::Plus size=14/>
                    "إضافة النشاط"
                </button>
            </div>
            // the activities grid
            {move || {
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = acts.get();
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::CalendarCheck
                                hint="استخدم زر «إضافة حزمة القداسات الافتراضية» أو انسخ من خورس آخر للبدء."/>
                        </div>
                    }.into_any();
                }
                // Per-render clones (the Arc handlers are only borrowed).
                let (save_points, toggle_active, delete) =
                    (save_points.clone(), toggle_active.clone(), delete.clone());
                list.into_iter().map(move |a| {
                    view! {
                        <ActivityCard act=a
                            edit_id=edit_id
                            edit_value=edit_value
                            save_pts=save_points.clone()
                            toggle=toggle_active.clone()
                            delete=delete.clone()/>
                    }
                }).collect_view().into_any()
            }}
            // copy modal
            <Modal open=copy_open title="نسخ الأنشطة من خورس آخر">
                <p class="adm-muted">"تُنسخ أنشطة الخورس المختار إلى الخورس النشط — يتخطى الأنشطة التي تحمل نفس الاسم."</p>
                <Select value=copy_target options=other_groups() aria_label="الخورس المصدر"/>
                <button type="button" class="btn btn-primary" disabled=move || copying.get()
                    on:click=copy>
                    <Icon name=IconName::Copy size=14/>
                    {move || if copying.get() { "جاري النسخ…" } else { "نسخ الأنشطة" }}
                </button>
            </Modal>
            <ConfirmDialog
                open=confirm_open
                message="حذف هذا النشاط؟ لن تتمكن من تسجيل حضور جديد به."
                on_confirm=on_confirm/>
        </div>
    }
    .into_any()
}
