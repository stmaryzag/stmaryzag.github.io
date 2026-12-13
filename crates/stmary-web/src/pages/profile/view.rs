//! Staff view-others (`/profile?userId=` — live parity from the newer
//! `Profile.tsx`): a read-only header (avatar, fullName, @username, role +
//! khorus chips) + the read-only contact card (`ownPhone` / `address` with
//! "غير مسجل" fallbacks), plus the credentials card (reveal / copy the
//! temp password — AdminDashboard parity, per the module doc). One-shot
//! `getDoc` fetch; load + not-found + error states in Arabic.

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::{group_color, group_name, role_label_ar, spawn_copy_toast};
use crate::interop;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

#[component]
pub fn ViewProfile(uid: String, groups: GroupStore) -> impl IntoView {
    let toasts: Toasts = expect_context();
    let viewed: RwSignal<Option<User>> = RwSignal::new(None);
    let loading: RwSignal<bool> = RwSignal::new(true);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let revealed: RwSignal<bool> = RwSignal::new(false);

    // One-shot fetch (live useEffect → getDoc).
    {
        let viewed_s = viewed;
        let loading_s = loading;
        let error_s = error;
        let uid2 = uid;
        leptos::task::spawn_local(async move {
            match interop::get_doc(&format!("users/{uid2}")).await {
                Ok(Some(entry)) => match serde_json::from_value::<User>(entry.data) {
                    Ok(mut u) => {
                        u.id = Some(entry.id);
                        viewed_s.set(Some(u));
                    }
                    Err(_) => error_s.set(Some(
                        "تعذر تحميل بيانات هذا المستخدم. حاول مرة أخرى.".into(),
                    )),
                },
                Ok(None) => error_s.set(Some("لم يتم العثور على بيانات هذا المستخدم.".into())),
                Err(_) => error_s.set(Some(
                    "تعذر تحميل بيانات هذا المستخدم. حاول مرة أخرى.".into(),
                )),
            }
            loading_s.set(false);
        });
    }

    view! {
        <div class="prof-page">
            {move || {
                if loading.get() {
                    return view! {
                        <div class="pd-loading">
                            <Skeleton kind=SkeletonKind::Card/>
                            <p class="att-sub">"جاري تحميل بيانات المستخدم…"</p>
                        </div>
                    }.into_any();
                }
                if let Some(e) = error.get() {
                    return view! {
                        <div class="notif-error" role="alert">
                            <Icon name=IconName::AlertTriangle size=16/>
                            {e}
                        </div>
                        <EmptyState icon=IconName::User hint="تعذر عرض بيانات هذا المستخدم."/>
                    }.into_any();
                }
                let Some(u) = viewed.get() else {
                    return view! {
                        <EmptyState icon=IconName::User hint="لا توجد بيانات لعرضها."/>
                    }.into_any();
                };
                let name = u.full_name.clone().unwrap_or_else(|| "مستخدم".into());
                let username = u.username.clone().unwrap_or_default();
                let group = groups.find(u.group_id.as_deref().unwrap_or_default());
                view! {
                    <div class="card prof-header">
                        <Avatar name=name.clone() photo=u.photo_url.clone().unwrap_or_default()
                            color=group_color(group.as_ref()) size=AvatarSize::Lg/>
                        <h2 class="prof-name">{name}</h2>
                        <p class="att-sub ltr-token" dir="ltr">{format!("@{username}")}</p>
                        <div class="hero-chips">
                            <Badge tone=BadgeTone::Info>{role_label_ar(u.role)}</Badge>
                            {group_name(group.as_ref()).map(|g| view! {
                                <Badge tone=BadgeTone::Neutral dot=false>{g}</Badge>
                            })}
                        </div>
                        <p class="prof-readonly-note att-sub">"عرض قراءة فقط لبيانات هذا المستخدم"</p>
                    </div>
                    // ---- read-only contact card (live parity) ----
                    <div class="card">
                        <div class="dd-card-head">
                            <h3>"بيانات التواصل"</h3>
                            <Icon name=IconName::Phone size=18/>
                        </div>
                        <div class="prof-contact-row">
                            <Icon name=IconName::Phone size=16/>
                            <span class="ltr-token" dir="ltr">
                                {u.own_phone.clone().filter(|p| !p.trim().is_empty()).unwrap_or_else(|| "غير مسجل".into())}
                            </span>
                        </div>
                        <div class="prof-contact-row">
                            <Icon name=IconName::MapPin size=16/>
                            <span>{u.address.clone().filter(|a| !a.trim().is_empty()).unwrap_or_else(|| "غير مسجل".into())}</span>
                        </div>
                    </div>
                    // ---- credentials card (reveal / copy tempPassword) ----
                    {u.temp_password.clone().filter(|p| !p.trim().is_empty()).map(|pw| {
                        let pw2 = pw.clone();
                        let toasts2 = toasts;
                        view! {
                            <div class="card">
                                <div class="dd-card-head">
                                    <h3>"كلمة المرور المؤقتة"</h3>
                                    <Icon name=IconName::Shield size=18/>
                                </div>
                                <div class="prof-cred">
                                    <span class="prof-cred-value ltr-token">
                                        {move || if revealed.get() { pw.clone() } else { "••••••".into() }}
                                    </span>
                                    <Button variant=ButtonVariant::Ghost
                                        on_click=Box::new(move |_| revealed.update(|r| *r = !*r))>
                                        {move || if revealed.get() { "إخفاء" } else { "إظهار" }}
                                    </Button>
                                    <Button variant=ButtonVariant::Soft
                                        on_click=Box::new(move |_| spawn_copy_toast(toasts2, pw2.clone()))>
                                        <Icon name=IconName::Clipboard size=16/>
                                        "نسخ"
                                    </Button>
                                </div>
                            </div>
                        }
                    })}
                }.into_any()
            }}
        </div>
    }
}
