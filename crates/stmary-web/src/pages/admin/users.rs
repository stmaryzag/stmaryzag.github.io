//! `/admin/users` — ManageUsers.tsx parity (plan §7 row): CRUD of every
//! role with secondary-app Auth creation, username uniqueness, khorus
//! select on creation, auto-parent for deacons, credentials
//! reveal/copy/reset, parent generator (ALL), CSV/paste import with the
//! transliteration dictionary, users CSV export, role + khorus filters,
//! `?add=1` / `?edit=<id>` deep-links. Split: `users/` sub-files.

pub(crate) mod dialogs;
pub(crate) mod edit_dialog;
pub(crate) mod import_csv;
pub(crate) mod import_modal;
pub(crate) mod parent_gen;
pub(crate) mod row;
pub(crate) mod state;

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::roles::Role;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::search_input::SearchInput;
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::{forbidden_once, staff_user, today_str};
use dialogs::AddUserDialog;
use edit_dialog::EditUserDialog;
use import_modal::ImportModal;
use parent_gen::{generate_all_parents, ParentGenModal};
use row::{RowActions, UserCard};
use state::UsersState;

/// The users CSV export (live columns + Arabic filename + BOM).
fn users_csv(rows: &[stmary_core::model::user::User]) -> String {
    let mut out = vec![vec![
        "الاسم".to_string(),
        "اسم الدخول".to_string(),
        "الرتبة".to_string(),
        "الهاتف".to_string(),
        "هاتف الوالدين".to_string(),
        "تاريخ الميلاد".to_string(),
        "العنوان".to_string(),
        "الصف الدراسي".to_string(),
    ]];
    for u in rows {
        let hay = |v: &Option<String>| v.clone().unwrap_or_default();
        let parent_phone = [hay(&u.parent_phone), hay(&u.dad_phone), hay(&u.mom_phone)]
            .into_iter()
            .find(|p| !p.is_empty())
            .unwrap_or_default();
        out.push(vec![
            hay(&u.full_name),
            hay(&u.username),
            u.role.map(super::role_key).unwrap_or_default(),
            hay(&u.own_phone),
            parent_phone,
            hay(&u.birth_date),
            hay(&u.address),
            hay(&u.grade),
        ]);
    }
    stmary_core::csv::to_csv_bom(&out)
}

/// Role filter options (live order + labels).
fn role_filter_options() -> Vec<(String, String)> {
    [
        ("all", "كل الأدوار"),
        ("deacon", "الشمامسة فقط"),
        ("assistant", "الخُدام"),
        ("parent", "أولياء الأمور"),
        ("admin", "المدراء (Admins)"),
        ("chorus_admin", "أدمن خورس"),
    ]
    .into_iter()
    .map(|(v, l)| (v.into(), l.into()))
    .collect()
}

#[component]
pub fn UsersPage(add: bool, edit: Option<String>) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let is_admin = user.role == Some(Role::Admin);
    let active_gid = groups.resolve_effective_group_id(Some(&user));
    let state = UsersState::start(&groups, &active_gid);

    let search: RwSignal<String> = RwSignal::new(String::new());
    let role_key: RwSignal<String> = RwSignal::new("all".into());
    let show_all_admins: RwSignal<bool> = RwSignal::new(true);
    let add_open: RwSignal<bool> = RwSignal::new(add);
    let edit_open: RwSignal<bool> = RwSignal::new(false);
    let editing: RwSignal<Option<stmary_core::model::user::User>> = RwSignal::new(None);
    let orig_group: RwSignal<String> = RwSignal::new(String::new());
    let delete_open: RwSignal<bool> = RwSignal::new(false);
    let delete_target: RwSignal<Option<(String, String)>> = RwSignal::new(None);
    let gen_open: RwSignal<bool> = RwSignal::new(false);
    let generating: RwSignal<bool> = RwSignal::new(false);
    let gen_results: RwSignal<Vec<parent_gen::ParentGenResult>> = RwSignal::new(Vec::new());
    let import_open: RwSignal<bool> = RwSignal::new(false);
    let show_pwd: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let copied_key: RwSignal<Option<String>> = RwSignal::new(None);
    let busy_id: RwSignal<Option<String>> = RwSignal::new(None);

    // Re-scope when the admin group filter changes (or the active khorus
    // itself flips while on "active").
    let groups_eff = groups;
    Effect::new(move |prev: Option<(String, String)>| {
        let filter = state.group_filter.get();
        let active = groups_eff.active_group_id.get_untracked();
        let current = (filter.clone(), active);
        if prev.is_some() && prev != Some(current.clone()) {
            state.reinstall(&groups_eff, &filter);
        }
        current
    });

    // ?edit=<id>: open the edit dialog once the user list has loaded.
    if let Some(id) = edit {
        Effect::new(move |_| {
            if state.loaded.get() && editing.get_untracked().is_none() {
                if let Some(u) = state
                    .merged(true)
                    .into_iter()
                    .find(|u| u.id.as_deref() == Some(id.as_str()))
                {
                    orig_group.set(u.group_id.clone().unwrap_or_default());
                    editing.set(Some(u));
                    edit_open.set(true);
                }
            }
        });
    }

    // ---- toolbar actions ----
    let generate_parents = move |_: leptos::ev::MouseEvent| {
        let deacons = state
            .merged(true)
            .into_iter()
            .filter(|u| u.role == Some(Role::Deacon))
            .count();
        if deacons == 0 {
            toasts.error("لا يوجد شمامسة مسجلين لتوليد حسابات أولياء أمور لهم");
            return;
        }
        generating.set(true);
        gen_open.set(true);
        gen_results.set(Vec::new());
        leptos::task::spawn_local(async move {
            let results = generate_all_parents(&state).await;
            gen_results.set(results);
            generating.set(false);
            toasts.success(format!(
                "اكتملت عملية فحص وتوليد حسابات أولياء الأمور لـ {deacons} شماس بنجاح!"
            ));
        });
    };

    let export_csv = move |_: leptos::ev::MouseEvent| {
        let rows = state.merged(true);
        let today = today_str();
        let filename = format!("تقرير_بيانات_الشمامسة_{today}.csv");
        match super::download_text_file(&filename, "text/csv;charset=utf-8;", &users_csv(&rows)) {
            Ok(()) => toasts.success("تم تنزيل تقرير بيانات الشمامسة (CSV)."),
            Err(_) => toasts.error("تعذّر تنزيل التقرير."),
        }
    };

    // ---- delete (Firestore-only; the auth identity remains — live hole) ----
    let confirm_delete: ConfirmFn = Arc::new(move |_| {
        let Some((id, name)) = delete_target.get() else {
            return;
        };
        delete_open.set(false);
        leptos::task::spawn_local(async move {
            match crate::interop::del_doc(&format!("users/{id}")).await {
                Ok(()) => toasts.success(format!(
                    "تم حذف {name} بنجاح (تُحذف بيانات Firestore فقط — هوية تسجيل الدخول تبقى موجودة)"
                )),
                Err(e) => toasts.error(format!("فشل في حذف المستخدم: {}", e.arabic())),
            }
            delete_target.set(None);
        });
    });

    let group_options = move || {
        let mut opts: Vec<(String, String)> = vec![(
            "active".into(),
            groups
                .find_untracked(&groups.active_group_id.get_untracked())
                .and_then(|g| g.name)
                .unwrap_or_else(|| "الخورس النشط".into()),
        )];
        opts.push(("all".into(), "كل الخوارس".into()));
        for g in groups.groups.get_untracked() {
            let id = g.id.clone().unwrap_or_default();
            if id != groups.active_group_id.get_untracked() {
                opts.push((id, g.name.clone().unwrap_or_else(|| "خورس".into())));
            }
        }
        opts
    };

    view! {
        <div class="dd-page mu-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                        <button type="button" class="adm-error-close" aria-label="إغلاق التنبيه"
                            on:click=move |_| state.error.set(String::new())>"✕"</button>
                    </div>
                })
            }}
            // header banner
            <div class="dd-card reveal mu-header">
                <div class="mu-header-main">
                    <span class="mu-header-icon"><Icon name=IconName::Users/></span>
                    <div>
                        <h1 class="adm-title">"إدارة حسابات الشمامسة والمستخدمين"</h1>
                        <p class="adm-sub">
                            {move || format!(
                                "إجمالي الحسابات المعروضة: {}",
                                state.merged(show_all_admins.get()).len(),
                            )}
                        </p>
                    </div>
                </div>
                <div class="mu-toolbar">
                    <button type="button" class="btn btn-primary" disabled=generating
                        on:click=generate_parents>
                        <Icon name=IconName::Users size=14/>
                        {move || if generating.get() { "جاري التوليد…" } else { "توليد وربط أولياء الأمور تلقائياً" }}
                    </button>
                    <button type="button" class="btn btn-soft" on:click=move |_| import_open.set(true)>
                        <Icon name=IconName::Upload size=14/>
                        "استيراد لصق/CSV"
                    </button>
                    <button type="button" class="btn btn-soft" on:click=export_csv>
                        <Icon name=IconName::Download size=14/>
                        "تصدير البيانات (CSV)"
                    </button>
                    <button type="button" class="btn btn-primary" on:click=move |_| add_open.set(true)>
                        <Icon name=IconName::Plus size=14/>
                        "إضافة حساب يدوي"
                    </button>
                </div>
            </div>
            // filter bar
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                view! {
                    <div class="dd-card mu-filters">
                        <SearchInput query=search placeholder="بحث بالاسم، اسم المستخدم، الهاتف، العنوان…"/>
                        <Select value=role_key options=role_filter_options() aria_label="تصفية حسب الدور"/>
                        {is_admin.then(|| view! {
                            <Select value=state.group_filter options=group_options() aria_label="تصفية حسب الخورس"/>
                        })}
                        <label class="mu-admins-toggle">
                            <input type="checkbox" prop:checked=move || show_all_admins.get()
                                on:change=move |ev| show_all_admins.set(event_target_checked(&ev))/>
                            "إظهار المدراء من كل الخوارس"
                        </label>
                    </div>
                }.into_any()
            }}
            // users grid
            {move || {
                if !state.loaded.get() {
                    return vec![view! {
                        <div class="mu-grid"><Skeleton kind=SkeletonKind::Card/></div>
                    }.into_any()];
                }
                let list = state.filtered(show_all_admins.get(), &search.get(), &role_key.get());
                if list.is_empty() {
                    return vec![view! {
                        <div class="dd-card mu-empty">
                            <EmptyState
                                icon=IconName::Upload
                                hint="لا توجد حسابات في هذا النطاق بعد — بدّل الخورس أو استورد حسابات عبر الاستيراد."
                                action_label="استيراد حسابات الآن"
                                on_action=Box::new(move |_| import_open.set(true))
                            />
                        </div>
                    }.into_any()];
                }
                let actions = RowActions {
                    editing, edit_open, orig_group, delete_target, delete_open,
                };
                let mut cards: Vec<AnyView> = Vec::with_capacity(list.len());
                for u in list {
                    cards.push(view! {
                        <UserCard user=u state=state groups=groups toasts=toasts
                            show_pwd=show_pwd copied_key=copied_key busy_id=busy_id
                            actions=actions.clone()/>
                    }.into_any());
                }
                vec![view! { <div class="mu-grid">{cards}</div> }.into_any()]
            }}
            // dialogs
            <AddUserDialog open=add_open state=state groups=groups toasts=toasts/>
            <EditUserDialog open=edit_open editing=editing orig_group=orig_group
                state=state groups=groups toasts=toasts/>
            <ImportModal open=import_open state=state toasts=toasts/>
            <ParentGenModal open=gen_open generating=generating results=gen_results toasts=toasts/>
            {move || {
                let msg = delete_target.get()
                    .map(|(_id, name)| {
                        format!("هل أنت متأكد من حذف حساب {name} من قاعدة البيانات؟ (يُحذف مستند Firestore فقط — تبقى هوية تسجيل الدخول، كالسلوك الحالي)")
                    })
                    .unwrap_or_default();
                view! {
                    <ConfirmDialog open=delete_open message=msg danger=true on_confirm=confirm_delete.clone()/>
                }
            }}
        </div>
    }
    .into_any()
}
