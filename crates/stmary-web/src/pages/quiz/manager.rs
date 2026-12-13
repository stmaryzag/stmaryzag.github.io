//! `/quizzes` — QuizManager parity (plan §7): the live list of quizzes with
//! the status window (متاح الآن / لم يبدأ بعد / انتهى / مغلق), filters
//! (khorus for staff + subject + search + sort), the staff summary cards,
//! the deacon's own-submission chip and the staff CRUD actions (results
//! link, edit → builder, toggle active, delete with confirm dialog).
//! The quiz card itself lives in `manager/card.rs`.

use std::cell::RefCell;
use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission};
use stmary_core::model::study::StudySubject;

use crate::interop::{self, DocEntry, SubGuard};
use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::error_state::ErrorState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::QuizStatus;
use card::{filtered, parse_quizzes, parse_subs, subject_badge, subject_key, ManagerCard};

mod card;

thread_local! {
    /// Page listeners (quizzes + my submissions) — one manager page is alive
    /// at a time; re-install swaps the set (Drop → unsub).
    static MANAGER_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

#[component]
pub fn QuizManagerPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let router: RouterCtx = expect_context();
    let user = auth.user.get_untracked();
    let is_staff = user
        .as_ref()
        .map(|u| crate::router::admin_access(Some(u)))
        .unwrap_or(false);
    let is_deacon = user
        .as_ref()
        .map(|u| u.role == Some(stmary_core::roles::Role::Deacon))
        .unwrap_or(false);
    let uid = user.as_ref().and_then(|u| u.id.clone()).unwrap_or_default();

    // Live defaults: staff browse "كل الخوارس", deacons their own khorus.
    let effective = groups.resolve_effective_group_id(user.as_ref());
    let selected_group: RwSignal<String> =
        RwSignal::new(if is_staff { "all".into() } else { effective });
    let selected_subject: RwSignal<String> = RwSignal::new("all".into());
    let search: RwSignal<String> = RwSignal::new(String::new());
    let sort_by: RwSignal<usize> = RwSignal::new(0); // 0 = الأحدث أولاً, 1 = قرب الانتهاء

    let quizzes: RwSignal<Vec<Quiz>> = RwSignal::new(Vec::new());
    let my_subs: RwSignal<Vec<QuizSubmission>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let load_error: RwSignal<Option<String>> = RwSignal::new(None);
    // Retry tick — reading it in the sub Effect re-subscribes on demand.
    let retry: RwSignal<u32> = RwSignal::new(0);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<Quiz>> = RwSignal::new(None);

    // Quizzes listener (whole collection, createdAt-desc server order) + my
    // submissions listener (deaconId == uid — the manager only shows MY
    // submission chips + summary, exactly like the live page). Subscription
    // errors surface the ErrorState card; retry bumps → re-subscribe.
    Effect::new(move |_| {
        if uid.is_empty() {
            return;
        }
        retry.get(); // dependency: retry bump → re-run → fresh listeners
        let q = quizzes;
        let ld = loaded;
        let err = load_error;
        let quizzes_guard = interop::subscribe_err(
            "quizzes",
            serde_json::json!({ "orderBy": ["createdAt", "desc"] }),
            move |docs: &[DocEntry]| {
                q.set(parse_quizzes(docs));
                ld.set(true);
                err.set(None);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في الاختبارات: {e}");
                err.set(Some(e.arabic()));
            },
        );
        let s = my_subs;
        let subs_guard = interop::subscribe_err(
            "quiz_submissions",
            serde_json::json!({ "wheres": [["deaconId", "==", uid]] }),
            move |docs: &[DocEntry]| {
                s.set(parse_subs(docs));
            },
            |e| leptos::logging::error!("فشل الاشتراك في التسليمات: {e}"),
        );
        MANAGER_GUARDS.with(|g| {
            *g.borrow_mut() = [quizzes_guard.ok(), subs_guard.ok()]
                .into_iter()
                .flatten()
                .collect();
        });
    });

    // Delete confirm handler (live window.confirm → ConfirmDialog, §2 #4).
    let on_delete: ConfirmFn = {
        Arc::new(move |_| {
            if let Some(quiz) = pending_del.get() {
                leptos::task::spawn_local(async move {
                    let id = quiz.id.clone().unwrap_or_default();
                    match interop::del_doc(&format!("quizzes/{id}")).await {
                        Ok(()) => toasts.success("تم حذف الاختبار بنجاح."),
                        Err(e) => toasts.error(format!("تعذّر حذف الاختبار: {}", e.arabic())),
                    }
                });
            }
            pending_del.set(None);
        })
    };

    view! {
        <div class="dd-page qm-page">
            // header
            <div class="dd-card reveal qm-header">
                <span class="quiz-subject-icon gold"><Icon name=IconName::Clipboard/></span>
                <div>
                    <h1 class="adm-title">"الاختبارات"</h1>
                    <p class="adm-sub">"اختبر معلوماتك في الألحان والطقس والكتاب المقدس"</p>
                </div>
                {is_staff.then(|| {
                    let router2 = router.clone();
                    view! {
                        <Button variant=ButtonVariant::Primary
                            on_click=Box::new(move |_| router2.navigate("/quizzes/create"))>
                            <Icon name=IconName::Plus size=14/>
                            "إنشاء اختبار جديد"
                        </Button>
                    }
                })}
            </div>
            // staff summary cards (live stats — computed over the quizzes +
            // MY submissions listener, the live quirk kept verbatim)
            {move || {
                let (show, total, active, subs, pass_rate) = {
                    let list = quizzes.get();
                    let s = my_subs.get();
                    let active = list
                        .iter()
                        .filter(|q| QuizStatus::of(q) == QuizStatus::Active)
                        .count();
                    let passes = s.iter().filter(|x| x.passed == Some(true)).count();
                    let rate = if s.is_empty() {
                        0
                    } else {
                        passes * 100 / s.len()
                    };
                    (is_staff && loaded.get(), list.len(), active, s.len(), rate)
                };
                show.then(|| {
                    view! {
                        <div class="qm-stats">
                            <div class="qm-stat"><span class="qm-stat-label">"إجمالي الاختبارات"</span><span class="qm-stat-value">{total}</span></div>
                            <div class="qm-stat"><span class="qm-stat-label">"نشطة الآن"</span><span class="qm-stat-value emerald">{active}</span></div>
                            <div class="qm-stat"><span class="qm-stat-label">"إجمالي التسليمات"</span><span class="qm-stat-value">{subs}</span></div>
                            <div class="qm-stat"><span class="qm-stat-label">"نسبة النجاح"</span><span class="qm-stat-value gold">{format!("{pass_rate}%")}</span></div>
                        </div>
                    }
                })
            }}
            // filters
            <div class="dd-card reveal qm-filters">
                {is_staff.then(move || {
                    let groups_sig = groups;
                    let sel = selected_group;
                    view! {
                        <select class="select" aria-label="الخورس"
                            on:change=move |ev| sel.set(event_target_value(&ev))>
                            <option value="all" selected=move || sel.get() == "all">"كل الخوارس"</option>
                            {groups_sig.groups.get().into_iter().map(|g| {
                                let id = g.id.clone().unwrap_or_default();
                                let sel2 = selected_group;
                                view! {
                                    <option value=id.clone() selected=move || sel2.get() == id>
                                        {g.name.clone().unwrap_or_default()}
                                    </option>
                                }
                            }).collect_view()}
                        </select>
                    }
                })}
                <select class="select" aria-label="المادة"
                    on:change=move |ev| selected_subject.set(event_target_value(&ev))>
                    <option value="all" selected=move || selected_subject.get() == "all">"كل المواد"</option>
                    {StudySubject::ALL.iter().map(|s| {
                        let key = subject_key(*s);
                        let (label, icon) = subject_badge(Some(*s));
                        let sel2 = selected_subject;
                        view! {
                            <option value=key.clone() selected=move || sel2.get() == key>
                                {format!("{icon} {label}")}
                            </option>
                        }
                    }).collect_view()}
                </select>
                <select class="select" aria-label="الترتيب" on:change=move |ev| {
                    sort_by.set(if event_target_value(&ev) == "end" { 1 } else { 0 });
                }>
                    <option value="created" selected=move || sort_by.get() == 0>"الأحدث أولاً"</option>
                    <option value="end" selected=move || sort_by.get() == 1>"قرب الانتهاء"</option>
                </select>
                <input class="input" placeholder="ابحث عن اختبار..."
                    prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev))/>
            </div>
            // list
            {move || {
                if let Some(msg) = load_error.get() {
                    let retry_click: crate::ui::button::ClickFn =
                        Box::new(move |_| retry.update(|r| *r += 1));
                    return view! {
                        <ErrorState message=msg.clone() on_retry=retry_click/>
                    }.into_any();
                }
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let list = filtered(
                    &quizzes.get(),
                    &selected_group.get(),
                    &selected_subject.get(),
                    &search.get(),
                    sort_by.get(),
                );
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Clipboard
                                hint="لا توجد اختبارات متاحة حالياً — يقوم الخدام بجدولة الامتحانات ومسابقات الألحان دورياً — عُد قريباً!"/>
                        </div>
                    }.into_any();
                }
                list.into_iter().enumerate().map(|(i, quiz)| {
                    view! {
                        <ManagerCard quiz=quiz index=i is_staff=is_staff is_deacon=is_deacon
                            my_subs=my_subs router=router.clone() groups=groups
                            toasts=toasts pending_del=pending_del confirm_open=confirm_open/>
                    }
                }).collect_view().into_any()
            }}
            <ConfirmDialog open=confirm_open
                message="هل أنت متأكد من حذف هذا الاختبار؟ سيتم مسح بياناته بالكامل."
                on_confirm=on_delete/>
        </div>
    }
    .into_any()
}
