//! Members table section — live AdminDashboard.tsx parity: search + role
//! filter (default شمامسة) + 100-row cap; the six live columns; the transfer
//! ConfirmDialog (atomic batch in `transfer.rs`); the footer transfer hint +
//! the full-manager deep-link (`/admin/users`, built in D1b).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::khorus_switcher::visible_groups;
use crate::ui::search_input::SearchInput;
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::derive::RoleFilter;
use super::member_row::MemberRow;
use super::state::{AdminState, MEMBERS_CAP};
use super::transfer::{execute_transfer, PendingTransfer};

/// The one-click khorus transfer `<select>` per row — picking a new khorus
/// opens the ConfirmDialog (cancel reverts the pick, confirm runs the batch).
#[component]
pub(crate) fn KhorusSelect(
    user: User,
    groups: GroupStore,
    busy_id: RwSignal<Option<String>>,
    pending: RwSignal<Option<PendingTransfer>>,
    confirm_open: RwSignal<bool>,
) -> impl IntoView {
    let uid = user.id.clone().unwrap_or_default();
    let original = user.group_id.clone().unwrap_or_default();
    let (val, set_val) = signal(original.clone());
    let user_opts = user.clone();
    // Dialog dismissed without confirm → revert this row's pick + clear it.
    let revert_uid = uid.clone();
    let revert_original = original.clone();
    Effect::new(move |prev: Option<bool>| {
        let open_now = confirm_open.get();
        if prev == Some(true) && !open_now {
            if let Some(t) = pending.get_untracked() {
                if t.user.id.as_deref() == Some(revert_uid.as_str()) {
                    pending.set(None);
                    set_val.set(revert_original.clone());
                }
            }
        }
        open_now
    });
    let busy_uid = uid.clone();
    let change_user = user.clone();
    view! {
        <select
            class="select adm-transfer"
            disabled=move || busy_id.get().as_deref() == Some(busy_uid.as_str())
            prop:value=move || val.get()
            title="نقل العضو إلى خورس آخر"
            on:change=move |ev| {
                let picked = event_target_value(&ev);
                if picked == original || picked.is_empty() {
                    return;
                }
                set_val.set(picked.clone());
                pending.set(Some(PendingTransfer { user: change_user.clone(), new_group_id: picked }));
                confirm_open.set(true);
            }
        >
            {move || {
                let list = visible_groups(&groups.groups.get());
                // Unknown current khorus → synthetic option so the value shows.
                let current = user_opts.group_id.clone().unwrap_or_default();
                let known = current.is_empty()
                    || list.iter().any(|g| g.id.as_deref() == Some(current.as_str()));
                let mut options: Vec<(String, String)> = list
                    .iter()
                    .map(|g| {
                        (
                            g.id.clone().unwrap_or_default(),
                            g.name.clone().unwrap_or_else(|| "خورس".into()),
                        )
                    })
                    .collect();
                if !known {
                    options.insert(0, (current.clone(), current));
                }
                options
                    .into_iter()
                    .map(|(v, label)| {
                        let selected = v == val.get();
                        view! {
                            <option value=v selected=selected>
                                {label}
                            </option>
                        }
                    })
                    .collect_view()
            }}
        </select>
    }
}

/// The members table card.
#[component]
pub fn MembersSection(
    state: AdminState,
    groups: GroupStore,
    toasts: Toasts,
    router: RouterCtx,
) -> impl IntoView {
    let search: RwSignal<String> = RwSignal::new(String::new());
    let role_key: RwSignal<String> = RwSignal::new(RoleFilter::Deacon.key().into());
    let show_pwd: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let copied_key: RwSignal<Option<String>> = RwSignal::new(None);
    let busy_id: RwSignal<Option<String>> = RwSignal::new(None);
    let pending: RwSignal<Option<PendingTransfer>> = RwSignal::new(None);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);

    // ConfirmDialog "تأكيد" → the atomic transfer batch (+ Arabic toasts).
    let confirm_action: ConfirmFn = Arc::new(move |_| {
        let Some(t) = pending.get() else {
            return;
        };
        let uid = t.user.id.clone().unwrap_or_default();
        let name = t.user.full_name.clone().unwrap_or_else(|| "العضو".into());
        let old_gid = t.user.group_id.clone().unwrap_or_default();
        busy_id.set(Some(uid));
        state.error.set(String::new());
        leptos::task::spawn_local(async move {
            let old = groups.find_untracked(&old_gid);
            let new = groups.find_untracked(&t.new_group_id);
            let target = new
                .as_ref()
                .and_then(|g| g.name.clone())
                .unwrap_or_else(|| t.new_group_id.clone());
            match execute_transfer(&t, old, new).await {
                Ok(()) => toasts.success(format!("تم نقل {name} إلى {target} بنجاح.")),
                Err(e) => toasts.error(format!("تعذّر نقل {name}: {}", e.arabic())),
            }
            busy_id.set(None);
            pending.set(None);
        });
    });

    view! {
        <div class="dd-card reveal adm-members">
            <div class="dd-card-head adm-members-head">
                <h3 class="adm-section-title">
                    {move || format!(
                        "الأعضاء — {}",
                        groups.find(&state.group_id.get())
                            .and_then(|g| g.name)
                            .unwrap_or_else(|| "الخورس الحالي".into()),
                    )}
                    <span class="adm-count">
                        {move || state.filtered_members(&search.get(), role_from(&role_key)).len()}
                    </span>
                </h3>
                <div class="adm-members-tools">
                    <SearchInput query=search placeholder="بحث بالاسم أو اسم المستخدم…"/>
                    <Select value=role_key options=RoleFilter::options() aria_label="تصفية حسب الدور"/>
                </div>
            </div>
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = state.filtered_members(&search.get(), role_from(&role_key));
                if list.is_empty() {
                    return view! {
                        <div class="table-wrap">
                            <div class="table-empty">"لا يوجد أعضاء مطابقون في هذا الخورس."</div>
                        </div>
                    }.into_any();
                }
                let present = state.present_today_ids();
                let paid = state.paid_sub_ids();
                let birthday_ids: std::collections::HashSet<String> = state
                    .split_birthdays()
                    .0
                    .into_iter()
                    .filter_map(|d| d.id)
                    .collect();
                let capped = list.len() >= MEMBERS_CAP;
                let foot_router = router.clone();
                view! {
                    <div class="table-wrap adm-table-scroll">
                        <table class="table">
                            <thead>
                                <tr>
                                    <th>"العضو"</th>
                                    <th>"كلمة المرور"</th>
                                    <th>"الخورس (نقل)"</th>
                                    <th>"حضور اليوم"</th>
                                    <th>"اشتراك الشهر"</th>
                                    <th>"إجراءات"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {list
                                    .into_iter()
                                    .map(|u| {
                                        let birthday = u
                                            .id
                                            .as_deref()
                                            .map(|id| birthday_ids.contains(id))
                                            .unwrap_or(false);
                                        view! {
                                            <MemberRow
                                                user=u state=state groups=groups toasts=toasts
                                                router=router.clone() busy_id=busy_id pending=pending
                                                confirm_open=confirm_open show_pwd=show_pwd
                                                copied_key=copied_key present=present.clone()
                                                paid=paid.clone() birthday=birthday/>
                                        }
                                    })
                                    .collect_view()}
                            </tbody>
                        </table>
                    </div>
                    <div class="adm-members-foot">
                        <p class="adm-note">
                            "لنقل أي عضو إلى خورس آخر: غيّر «الخورس» في صفّه مباشرة — يتم نقل أولياء أموره المرتبطين تلقائياً."
                            {capped.then_some(" (يُعرض أول 100 عضو — القائمة الكاملة في «إدارة الشمامسة»)")}
                        </p>
                        <button type="button" class="adm-link-btn"
                            on:click=move |_| foot_router.navigate("/admin/users")>
                            "إدارة الشمامسة الكاملة ←"
                        </button>
                    </div>
                }.into_any()
            }}
            // Transfer confirm (message tracks the pending member).
            {move || {
                let msg = pending
                    .get()
                    .map(|t| {
                        let name = t.user.full_name.clone().unwrap_or_else(|| "العضو".into());
                        let target = groups
                            .find(&t.new_group_id)
                            .and_then(|g| g.name)
                            .unwrap_or_else(|| t.new_group_id.clone());
                        format!("نقل {name} إلى خورس «{target}»؟ ينتقل معه أولياء أموره المرتبطون، ويُفرَّغ فريقه ومنطقته.")
                    })
                    .unwrap_or_default();
                view! {
                    <ConfirmDialog
                        open=confirm_open
                        message=msg
                        danger=false
                        on_confirm=confirm_action.clone()/>
                }
            }}
        </div>
    }
}

fn role_from(key: &RwSignal<String>) -> RoleFilter {
    RoleFilter::from_key(&key.get())
}
