//! Deacons tab — deacon cards (level chip, sub paid chip, recent points) +
//! quick +50 points + profile link + the create-deacon modal (secondary-app
//! auth creation + the users doc write). Live ChorusAdminDashboard parity.

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::{month_key_now, ChorusState};
use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

#[component]
pub fn DeaconsTab(
    state: ChorusState,
    staff_id: String,
    groups: GroupStore,
    toasts: Toasts,
    confetti: RwSignal<bool>,
) -> impl IntoView {
    let router: RouterCtx = expect_context();
    let search: RwSignal<String> = RwSignal::new(String::new());
    let modal: RwSignal<bool> = RwSignal::new(false);
    let creating: RwSignal<bool> = RwSignal::new(false);
    let name: RwSignal<String> = RwSignal::new(String::new());
    let username: RwSignal<String> = RwSignal::new(String::new());
    let password: RwSignal<String> = RwSignal::new(String::new());
    let own_phone: RwSignal<String> = RwSignal::new(String::new());
    let parent_phone: RwSignal<String> = RwSignal::new(String::new());
    let grade: RwSignal<String> = RwSignal::new(String::new());

    let filtered = move || {
        let term = search.get().trim().to_lowercase();
        if term.is_empty() {
            return state.deacons.get();
        }
        state
            .deacons
            .get()
            .into_iter()
            .filter(|d| {
                d.full_name
                    .clone()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&term)
                    || d.username
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
            })
            .collect::<Vec<User>>()
    };

    let xp_map = move || state.xp_map();

    let quick_points = move |deacon: User| {
        let uid = deacon.id.clone().unwrap_or_default();
        let name = deacon.full_name.clone().unwrap_or_default();
        if uid.is_empty() {
            return;
        }
        let gid = groups.active_group_id.get_untracked();
        let mkey = month_key_now();
        let (sid, toasts2, confetti2) = (staff_id.clone(), toasts, confetti);
        leptos::task::spawn_local(async move {
            let doc = serde_json::json!({
                "deaconId": uid,
                "reason": "مكافأة تشجيعية من أدمن الخورس",
                "points": 50,
                "date": crate::interop::now_iso(),
                "addedBy": sid,
                "monthKey": mkey,
                "groupId": gid,
            });
            match crate::interop::add_doc("points_log", doc).await {
                Ok(_) => {
                    toasts2.success(format!("تمت إضافة +50 نقطة لـ {name} ✨"));
                    confetti2.set(true);
                }
                Err(e) => toasts2.error(format!("تعذّر إضافة النقاط: {}", e.arabic())),
            }
        });
    };

    // Create deacon: secondary-app auth account + users doc (live parity).
    let create_deacon = move |_: leptos::ev::MouseEvent| {
        if creating.get() {
            return;
        }
        let clean_username = username.get().trim().to_lowercase();
        if name.get().trim().is_empty()
            || clean_username.is_empty()
            || password.get().trim().is_empty()
        {
            toasts.error("يرجى ملء الاسم واسم المستخدم وكلمة المرور.");
            return;
        }
        creating.set(true);
        let email = format!("{clean_username}@deacons-app.local");
        let pass = password.get().trim().to_string();
        let gid = groups.active_group_id.get_untracked();
        let full = name.get().trim().to_string();
        let phone = own_phone.get().trim().to_string();
        let pphone = parent_phone.get().trim().to_string();
        let gr = grade.get().trim().to_string();
        let toasts2 = toasts;
        let confetti2 = confetti;
        leptos::task::spawn_local(async move {
            match crate::interop::sign_up_secondary(&email, &pass).await {
                Ok(ident) => {
                    let doc = serde_json::json!({
                        "username": clean_username,
                        "role": "deacon",
                        "fullName": full,
                        "tempPassword": pass,
                        "ownPhone": phone,
                        "parentPhone": pphone,
                        "grade": gr,
                        "groupId": gid,
                        "createdAt": crate::interop::now_iso(),
                        "totalXP": 0,
                        "currentLevel": 1,
                        "currentStreak": 0,
                        "longestStreak": 0,
                        "badges": [],
                    });
                    match crate::interop::set_doc(&format!("users/{}", ident.uid), doc, false).await
                    {
                        Ok(()) => {
                            confetti2.set(true);
                            toasts2.success("تم إضافة الشماس بنجاح ✨");
                            name.set(String::new());
                            username.set(String::new());
                            password.set(String::new());
                            own_phone.set(String::new());
                            parent_phone.set(String::new());
                            grade.set(String::new());
                            modal.set(false);
                        }
                        Err(e) => toasts2.error(format!("تعذّر إنشاء حساب الشماس: {}", e.arabic())),
                    }
                }
                Err(e) => {
                    toasts.error(format!("تعذّر إنشاء حساب الشماس: {}", e.arabic()));
                }
            }
            creating.set(false);
        });
    };

    view! {
        <div class="ast-ctl">
            <input class="input" type="text" placeholder="بحث في شمامسة الخورس بالاسم…"
                prop:value=move || search.get()
                on:input=move |ev| search.set(event_target_value(&ev))/>
            <button type="button" class="btn btn-primary" on:click=move |_| modal.set(true)>
                <Icon name=IconName::Plus size=14/>
                "إضافة شماس جديد"
            </button>
        </div>
        {move || {
            if !state.loaded.get() {
                return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
            }
            let list = filtered();
            let xps = xp_map();
            if list.is_empty() {
                return view! {
                    <div class="dd-card">
                        <EmptyState icon=IconName::Users
                            hint="لا يوجد شمامسة مسجلون في هذا الخورس حالياً — اضغط على «إضافة شماس جديد» للبدء."/>
                    </div>
                }.into_any();
            }
            let (quick_points, router) = (quick_points.clone(), router.clone());
            list.into_iter().map(move |deacon| {
                let (quick_points, router) = (quick_points.clone(), router.clone());
                let uid = deacon.id.clone().unwrap_or_default();
                let name = deacon.full_name.clone().unwrap_or_default();
                let username = deacon.username.clone().unwrap_or_default();
                let photo = deacon.photo_url.clone().unwrap_or_default();
                let grade = deacon.grade.clone().unwrap_or_default();
                let xp = xps.get(&uid).copied().unwrap_or(0);
                let lvl = stmary_core::gamification::compute_level(xp);
                let paid = state.subs.get().iter().any(|s| {
                    s.deacon_id.as_deref() == Some(uid.as_str()) && s.paid.unwrap_or(false)
                });
                let deacon2 = deacon.clone();
                view! {
                    <div class="dd-card ch-deacon reveal">
                        <Avatar name=name.clone() photo=photo.clone() size=AvatarSize::Md/>
                        <div class="ast-deacon-main">
                            <p class="ast-deacon-name">{name.clone()}</p>
                            <span class="adm-muted ltr-token" dir="ltr">"@"{username.clone()}</span>
                            <div class="subs-chips">
                                <span class="chip" style=format!("color: {}", lvl.level.color)>
                                    {format!("Lv.{} • {}", lvl.level.level, lvl.level.title)}
                                </span>
                                {(!grade.is_empty()).then(|| view! { <span class="chip">{grade.clone()}</span> })}
                                <span class=if paid { "chip gold" } else { "chip" }>
                                    {if paid { "مسدد" } else { "غير مسدد" }}
                                </span>
                            </div>
                        </div>
                        <div class="adm-actions">
                            <button type="button" class="btn btn-soft" title="مكافأة +50 نقطة"
                                on:click=move |_| quick_points(deacon2.clone())>
                                <Icon name=IconName::Star size=14/>"+50"
                            </button>
                            <button type="button" class="adm-icon-btn"
                                title="عرض الملف"
                                on:click=move |_| router.navigate(&format!("/profile?userId={uid}"))>
                                <Icon name=IconName::Eye size=14/>
                            </button>
                        </div>
                    </div>
                }
            }).collect_view().into_any()
        }}
        // create-deacon modal
        <Modal open=modal title="إضافة شماس جديد">
            <div class="adm-two">
                <input class="input" placeholder="الاسم الكامل *" prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <input class="input" placeholder="اسم المستخدم (إنجليزي) *" prop:value=move || username.get()
                    on:input=move |ev| username.set(event_target_value(&ev))/>
                <input class="input" placeholder="كلمة المرور *" prop:value=move || password.get()
                    on:input=move |ev| password.set(event_target_value(&ev))/>
                <input class="input" placeholder="هاتف الشماس" prop:value=move || own_phone.get()
                    on:input=move |ev| own_phone.set(event_target_value(&ev))/>
                <input class="input" placeholder="هاتف الوالد" prop:value=move || parent_phone.get()
                    on:input=move |ev| parent_phone.set(event_target_value(&ev))/>
                <input class="input" placeholder="الصف الدراسي" prop:value=move || grade.get()
                    on:input=move |ev| grade.set(event_target_value(&ev))/>
            </div>
            <button type="button" class="btn btn-primary"
                disabled=move || creating.get()
                on:click=create_deacon>
                {move || if creating.get() { "جاري الإنشاء…" } else { "إنشاء الشماس" }}
            </button>
        </Modal>
    }
}
