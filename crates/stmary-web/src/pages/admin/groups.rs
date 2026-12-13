//! `/admin/groups` — ManageGroups.tsx parity (plan §6): the per-khorus editor
//! (rename/color/icon/settings + the أدمن/خدام pickers → the ONE
//! `assign_khorus_staff` batch), the §6 bootstrap-3 button
//! (CREATE-IF-MISSING ONLY — never overwrites existing chorus docs), derived
//! per-khorus member counts (live census — no stored counts), deactivate and
//! new-khorus creation.

pub(crate) mod editor;
pub(crate) mod editor_fields;
pub(crate) mod state;

use leptos::prelude::*;

use stmary_core::model::group::Group;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;
use editor::{EditorTargets, GroupEditor};
use state::{bootstrap_khoruses, GroupsState};

#[component]
pub fn GroupsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let state = GroupsState::start();
    let editor_open: RwSignal<bool> = RwSignal::new(false);
    let editor_target: RwSignal<Option<EditorTargets>> = RwSignal::new(None);
    let bootstrapping: RwSignal<bool> = RwSignal::new(false);

    let open_new = move |_| {
        editor_target.set(Some(EditorTargets { group: None }));
        editor_open.set(true);
    };

    let open_edit: std::sync::Arc<dyn Fn(Group) + Send + Sync> =
        std::sync::Arc::new(move |g: Group| {
            editor_target.set(Some(EditorTargets { group: Some(g) }));
            editor_open.set(true);
        });

    // §6 bootstrap-3 (CREATE-IF-MISSING ONLY).
    let bootstrap = move |_| {
        if bootstrapping.get() {
            return;
        }
        bootstrapping.set(true);
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match bootstrap_khoruses().await {
                Ok(0) => toasts2.info("الخوارس الثلاثة موجودة بالفعل — لم يُنشأ شيء."),
                Ok(n) => toasts2.success(format!(
                    "تم إنشاء {n} خورس من الإعداد الافتراضي 🕊️ (لم يُلمَس أي خورس قائم)"
                )),
                Err(e) => toasts2.error(format!("تعذر تشغيل الإعداد الافتراضي: {}", e.arabic())),
            }
            bootstrapping.set(false);
        });
    };

    // Deactivate/reactivate (the live toggle — `main` stays).
    let toggle_active: std::sync::Arc<dyn Fn(Group) + Send + Sync> =
        std::sync::Arc::new(move |g: Group| {
            let id = g.id.clone().unwrap_or_default();
            let next = !g.active.unwrap_or(true);
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                let res = crate::interop::update_fields(
                    &format!("groups/{id}"),
                    serde_json::json!({ "active": next }),
                )
                .await;
                match res {
                    Ok(()) => toasts2.success(if next {
                        "تم تفعيل الخورس ✅"
                    } else {
                        "تم إيقاف الخورس ⏸"
                    }),
                    Err(e) => toasts2.error(format!("تعذر تغيير حالة الخورس: {}", e.arabic())),
                }
            });
        });

    view! {
        <div class="dd-page grp-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::Layers/></span>
                <div>
                    <h1 class="adm-title">"إدارة الخوارس"</h1>
                    <p class="adm-sub">"تحرير بيانات الخورس، الأدمن والخدام، الإعدادات — والإنشاء والتجهيز الافتراضي"</p>
                </div>
                <button type="button" class="btn btn-soft"
                    disabled=move || bootstrapping.get()
                    on:click=bootstrap>
                    <Icon name=IconName::Sparkles size=14/>
                    {move || if bootstrapping.get() { "جاري التجهيز…" } else { "تجهيز الخوارس الثلاثة" }}
                </button>
                <button type="button" class="btn btn-primary" on:click=open_new>
                    <Icon name=IconName::Plus size=14/>
                    "خورس جديد"
                </button>
            </div>
            // the khorus cards
            {move || {
                if !state.loaded.get() && groups.groups.get().is_empty() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let list = groups.groups.get();
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState
                                icon=IconName::Layers
                                hint="لا توجد خوارس بعد — أنشئ واحداً أو شغّل التجهيز الافتراضي."/>
                        </div>
                    }.into_any();
                }
                let state2 = state;
                // Per-render clones (the captured Arcs are only borrowed).
                let (open_edit, toggle_active) = (open_edit.clone(), toggle_active.clone());
                list.into_iter().map(move |g| {
                    let open_edit = open_edit.clone();
                    let g2 = g.clone();
                    let gid = g.id.clone().unwrap_or_default();
                    let count = state2.member_count(&gid);
                    let name = g.name.clone().unwrap_or_default();
                    let color = g.color.clone().unwrap_or_else(|| "#8B5CF6".into());
                    let icon = g.icon.clone().unwrap_or_else(|| "🕊️".into());
                    let active = g.active.unwrap_or(true);
                    let settings = g.settings.clone().unwrap_or_default();
                    let amount = settings.monthly_subscription_amount.unwrap_or(30);
                    let points = settings.subscription_points.unwrap_or(300);
                    let admins = g.admin_names.clone().unwrap_or_default().len();
                    let servants = g.servant_names.clone().unwrap_or_default().len();
                    // The deactivate/reactivate button (hidden for `main`).
                    let toggle_btn = {
                        let toggle_active = toggle_active.clone();
                        let g3 = g.clone();
                        (gid != "main").then(move || {
                            let toggle_active2 = toggle_active.clone();
                            let g4 = g3.clone();
                            view! {
                                <button type="button" class="btn btn-soft"
                                    on:click=move |_| toggle_active2(g4.clone())>
                                    <Icon name=if active { IconName::X } else { IconName::Check } size=14/>
                                    {if active { "إيقاف" } else { "تفعيل" }}
                                </button>
                            }
                        })
                    };
                    view! {
                        <div class="grp-card" class:off=!active style=format!("--kh: {color}")>
                            <div class="grp-card-head">
                                <span class="grp-card-icon">{icon.clone()}</span>
                                <div>
                                    <h3 class="grp-card-name">{name.clone()}</h3>
                                    <span class="adm-muted ltr-token" dir="ltr">{gid.clone()}</span>
                                </div>
                                <span class="chip">{format!("{count} شماس")}</span>
                            </div>
                            <div class="grp-card-chips">
                                <span class="chip">{format!("اشتراك {amount} ج.م")}</span>
                                <span class="chip">{format!("+{points} نقطة")}</span>
                                <span class="chip">{format!("{} أدمن", admins)}</span>
                                <span class="chip">{format!("{} خادم", servants)}</span>
                            </div>
                            <div class="grp-card-actions">
                                <button type="button" class="btn btn-soft"
                                    on:click=move |_| open_edit(g2.clone())>
                                    <Icon name=IconName::Settings size=14/>
                                    "تحرير"
                                </button>
                                {toggle_btn}
                            </div>
                        </div>
                    }
                }).collect_view().into_any()
            }}
            <GroupEditor
                open=editor_open
                state=state
                groups=groups
                toasts=toasts
                targets=editor_target/>
        </div>
    }
    .into_any()
}
