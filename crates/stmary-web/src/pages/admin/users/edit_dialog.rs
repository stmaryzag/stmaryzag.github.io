//! The edit-user dialog — live ManageUsers.tsx field set parity: contact
//! fields, role select, parent-link select (parents) / grade (others), the
//! khorus select (moving a deacon also moves his linked parent), area + team
//! selects, and the updateDoc write + linked-parent group sync.

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::interop;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;

use super::super::role_key;
use super::super::{role_from_key, role_options};
use super::dialogs::assignable_groups;
use super::state::UsersState;

/// Edit-dialog group options: assignable groups + the user's current khorus
/// (kept visible even when inactive).
pub(crate) fn edit_group_options(
    groups: &[stmary_core::model::group::Group],
    current: &str,
) -> Vec<(String, String)> {
    let mut opts = assignable_groups(groups);
    if !current.is_empty() && !opts.iter().any(|(id, _)| id == current) {
        let name = groups
            .iter()
            .find(|g| g.id.as_deref() == Some(current))
            .and_then(|g| g.name.clone())
            .unwrap_or_else(|| "خورس غير معروف".into());
        opts.push((current.to_string(), name));
    }
    opts
}

/// The edit-user dialog (live field set + khorus move with linked parent).
#[component]
pub(crate) fn EditUserDialog(
    open: RwSignal<bool>,
    editing: RwSignal<Option<User>>,
    orig_group: RwSignal<String>,
    state: UsersState,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let busy: RwSignal<bool> = RwSignal::new(false);
    let error: RwSignal<String> = RwSignal::new(String::new());

    let set_field = move |f: fn(&mut User, String)| {
        move |ev: leptos::ev::Event| {
            let v = event_target_value(&ev);
            editing.update(|u| {
                if let Some(u) = u {
                    f(u, v);
                }
            });
        }
    };

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(user) = editing.get() else {
            return;
        };
        if busy.get() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let orig_gid = orig_group.get();
        leptos::task::spawn_local(async move {
            let uid = user.id.clone().unwrap_or_default();
            let new_gid = user.group_id.clone().unwrap_or_default();
            let parent_phone = user
                .parent_phone
                .clone()
                .filter(|p| !p.is_empty())
                .or_else(|| {
                    user.dad_phone
                        .clone()
                        .filter(|p| !p.is_empty())
                        .or_else(|| user.mom_phone.clone().filter(|p| !p.is_empty()))
                })
                .unwrap_or_default();
            let fields = serde_json::json!({
                "fullName": user.full_name.clone().unwrap_or_default(),
                "ownPhone": user.own_phone.clone().unwrap_or_default(),
                "dadPhone": user.dad_phone.clone().unwrap_or_default(),
                "momPhone": user.mom_phone.clone().unwrap_or_default(),
                "parentPhone": parent_phone,
                "address": user.address.clone().unwrap_or_default(),
                "birthDate": user.birth_date.clone().unwrap_or_default(),
                "grade": user.grade.clone().unwrap_or_default(),
                "areaId": user.area_id.clone().unwrap_or_default(),
                "teamId": user.team_id.clone().unwrap_or_default(),
                "role": role_key(user.role.unwrap_or(Role::Deacon)),
                "parentOfDeaconId": user.parent_of_deacon_id.clone().unwrap_or_default(),
                "groupId": new_gid,
            });
            let res = interop::update_fields(&format!("users/{uid}"), fields).await;
            if let Err(e) = res {
                error.set(format!("تعذر حفظ التعديلات: {}", e.arabic()));
                busy.set(false);
                return;
            }
            // Deacon moved khorus ⇒ the linked parent moves with him
            // (live `ensureParentGroupId`-style sync, non-fatal).
            if user.role == Some(Role::Deacon) && new_gid != orig_gid {
                if let Ok(parents) = interop::get(
                    "users",
                    serde_json::json!({ "wheres": [["parentOfDeaconId", "==", uid]] }),
                )
                .await
                {
                    for p in parents {
                        if p.id != uid {
                            let _ = interop::update_fields(
                                &format!("users/{}", p.id),
                                serde_json::json!({ "groupId": new_gid }),
                            )
                            .await;
                        }
                    }
                }
            }
            toasts.success(format!(
                "تم تحديث بيانات {} بنجاح",
                user.full_name.clone().unwrap_or_default()
            ));
            busy.set(false);
            editing.set(None);
            open.set(false);
        });
    };

    view! {
        <crate::ui::modal::Modal open=open title="تعديل بيانات العضو".to_string()>
            {move || {
                let user = editing.get();
                user.map(|u| {
                    let role_key_now = u.role.map(role_key).unwrap_or_default();
                    view! {
                        <form class="mu-form" on:submit=submit>
                            {move || {
                                let err = error.get();
                                (!err.is_empty()).then(|| view! {
                                    <p class="login-error" role="alert">{err}</p>
                                })
                            }}
                            <label class="mu-field">
                                <span>"الاسم الكامل"</span>
                                <input class="input"
                                    prop:value=move || editing.get().map(|u| u.full_name.clone().unwrap_or_default()).unwrap_or_default()
                                    on:input=set_field(|u, v| u.full_name = Some(v))/>
                            </label>
                            <div class="mu-grid">
                                <label class="mu-field">
                                    <span>"هاتف الشماس"</span>
                                    <input class="input ltr-token" dir="ltr" placeholder="01xxxxxxxxx"
                                        prop:value=move || editing.get().and_then(|u| u.own_phone.clone()).unwrap_or_default()
                                        on:input=set_field(|u, v| u.own_phone = Some(v))/>
                                </label>
                                <label class="mu-field">
                                    <span>"تاريخ الميلاد"</span>
                                    <input class="input" placeholder="يوم/شهر/سنة"
                                        prop:value=move || editing.get().and_then(|u| u.birth_date.clone()).unwrap_or_default()
                                        on:input=set_field(|u, v| u.birth_date = Some(v))/>
                                </label>
                                <label class="mu-field">
                                    <span>"هاتف الأب"</span>
                                    <input class="input ltr-token" dir="ltr"
                                        prop:value=move || editing.get().and_then(|u| u.dad_phone.clone()).unwrap_or_default()
                                        on:input=set_field(|u, v| u.dad_phone = Some(v))/>
                                </label>
                                <label class="mu-field">
                                    <span>"هاتف الأم"</span>
                                    <input class="input ltr-token" dir="ltr"
                                        prop:value=move || editing.get().and_then(|u| u.mom_phone.clone()).unwrap_or_default()
                                        on:input=set_field(|u, v| u.mom_phone = Some(v))/>
                                </label>
                            </div>
                            <label class="mu-field">
                                <span>"العنوان السكني"</span>
                                <input class="input"
                                    prop:value=move || editing.get().and_then(|u| u.address.clone()).unwrap_or_default()
                                    on:input=set_field(|u, v| u.address = Some(v))/>
                            </label>
                            <div class="mu-grid">
                                <label class="mu-field">
                                    <span>"الدور (Role)"</span>
                                    <select class="select"
                                        prop:value=role_key_now
                                        on:change=set_field(|u, v| u.role = role_from_key(&v))>
                                        {role_options()
                                            .into_iter()
                                            .map(|(v, label)| {
                                                let selected = v == role_key_now;
                                                view! { <option value=v selected=selected>{label}</option> }
                                            })
                                            .collect_view()}
                                    </select>
                                </label>
                                {move || {
                                    let u = editing.get();
                                    if u.as_ref().map(|u| u.role) == Some(Some(Role::Parent)) {
                                        view! {
                                            <label class="mu-field mu-parent-link">
                                                <span class="mu-field-label">"الشماس التابع له (الابن)"</span>
                                                <select class="select"
                                                    prop:value=move || editing.get().and_then(|u| u.parent_of_deacon_id.clone()).unwrap_or_default()
                                                    on:change=set_field(|u, v| u.parent_of_deacon_id = Some(v))>
                                                    <option value="">"-- اختر الشماس المرتبط --"</option>
                                                    {super::dialogs::deacon_options(&state)}
                                                </select>
                                            </label>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <label class="mu-field">
                                                <span>"الصف الدراسي"</span>
                                                <input class="input" placeholder="أولى إعدادي…"
                                                    prop:value=move || editing.get().and_then(|u| u.grade.clone()).unwrap_or_default()
                                                    on:input=set_field(|u, v| u.grade = Some(v))/>
                                            </label>
                                        }.into_any()
                                    }
                                }}
                            </div>
                            <label class="mu-field">
                                <span class="mu-field-label">"الخورس"</span>
                                <select class="select"
                                    prop:value=move || editing.get().and_then(|u| u.group_id.clone()).unwrap_or_default()
                                    on:change=set_field(|u, v| u.group_id = Some(v))>
                                    {move || {
                                        let current = editing.get().and_then(|u| u.group_id.clone()).unwrap_or_default();
                                        edit_group_options(&groups.groups.get(), &current)
                                            .into_iter()
                                            .map(|(v, label)| {
                                                let selected = v == current;
                                                view! { <option value=v selected=selected>{label}</option> }
                                            })
                                            .collect_view()
                                    }}
                                </select>
                                {move || {
                                    (editing.get().map(|u| u.role) == Some(Some(Role::Deacon)))
                                        .then(|| view! {
                                            <span class="adm-note">
                                                "عند نقل الشماس لخورس آخر يُنقل معه ولي أمره المرتبط تلقائياً."
                                            </span>
                                        })
                                }}
                            </label>
                            <div class="mu-grid">
                                <label class="mu-field">
                                    <span>"المنطقة"</span>
                                    <select class="select"
                                        prop:value=move || editing.get().and_then(|u| u.area_id.clone()).unwrap_or_default()
                                        on:change=set_field(|u, v| u.area_id = Some(v))>
                                        <option value="">"بدون منطقة"</option>
                                        {state
                                            .areas
                                            .get()
                                            .into_iter()
                                            .map(|a| view! { <option value=a.id.unwrap_or_default()>{a.name.unwrap_or_default()}</option> })
                                            .collect_view()}
                                    </select>
                                </label>
                                <label class="mu-field">
                                    <span>"الفريق"</span>
                                    <select class="select"
                                        prop:value=move || editing.get().and_then(|u| u.team_id.clone()).unwrap_or_default()
                                        on:change=set_field(|u, v| u.team_id = Some(v))>
                                        <option value="">"بدون فريق"</option>
                                        {state
                                            .teams
                                            .get()
                                            .into_iter()
                                            .map(|t| view! { <option value=t.id.unwrap_or_default()>{t.name.unwrap_or_default()}</option> })
                                            .collect_view()}
                                    </select>
                                </label>
                            </div>
                            <div class="confirm-actions">
                                <button type="button" class="btn btn-ghost"
                                    on:click=move |_| {
                                        editing.set(None);
                                        open.set(false);
                                    }>"إلغاء"</button>
                                <button type="submit" class="btn btn-primary" disabled=busy>
                                    {move || if busy.get() { "جاري الحفظ…" } else { "حفظ التعديلات" }}
                                </button>
                            </div>
                        </form>
                    }
                })
            }}
        </crate::ui::modal::Modal>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stmary_core::model::group::Group;

    #[test]
    fn edit_options_keep_unknown_current_group() {
        // An unknown/deactivated current khorus stays selectable + main ensured.
        let groups = vec![Group {
            id: Some("chorus_11".into()),
            name: Some("الخورس الحادي عشر".into()),
            active: Some(true),
            ..Group::default()
        }];
        let opts = edit_group_options(&groups, "chorus_99");
        assert!(opts.iter().any(|(id, _)| id == "chorus_99"));
        assert!(opts.iter().any(|(id, _)| id == "main"));
        assert!(opts.iter().any(|(id, _)| id == "chorus_11"));
    }
}
