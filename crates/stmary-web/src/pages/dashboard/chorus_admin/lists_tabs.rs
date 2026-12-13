//! Study + quizzes tabs — ChorusAdminDashboard list-link parity: study
//! material cards (subject chip + link to `/study`) and quiz cards (active
//! window, submission count, link to results). Both are read-only lists with
//! a navigation CTA (staff CRUD lives on the pages themselves).

use leptos::prelude::*;

use crate::router::RouterCtx;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};

use super::state::ChorusState;

#[component]
pub fn StudyTab(state: ChorusState) -> impl IntoView {
    let router: RouterCtx = expect_context();
    let _toasts: Toasts = expect_context();
    view! {
        <div class="dd-card reveal ast-ctl">
            <h3 class="adm-section-title">
                <Icon name=IconName::BookOpen size=16/>
                {move || format!("المواد الدراسية ({} عنصر)", state.materials.get().len())}
            </h3>
            <button type="button" class="btn btn-primary" on:click=move |_| router.navigate("/study")>
                <Icon name=IconName::BookOpen size=14/>
                "فتح صفحة المواد"
            </button>
        </div>
        <div class="dd-card ast-list">
            {move || {
                let list = state.materials.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::BookOpen hint="لا توجد مواد متاحة لهذا الخورس بعد."/>
                    }.into_any();
                }
                list.into_iter().map(|m| {
                    let title = m.title.clone().unwrap_or_default();
                    let subject = m
                        .subject
                        .map(|s| s.info_ar().0.to_string())
                        .unwrap_or_default();
                    let stage = m.target_stage.clone().unwrap_or_default();
                    view! {
                        <div class="ast-deacon">
                            <span class="ast-sub-avatar">{subject.clone()}</span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{title.clone()}</p>
                                {(!stage.is_empty()).then(|| view! {
                                    <span class="chip">{stage.clone()}</span>
                                })}
                            </div>
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
    }
}

#[component]
pub fn QuizzesTab(state: ChorusState) -> impl IntoView {
    let router: RouterCtx = expect_context();
    let router_hdr = router.clone();
    view! {
        <div class="dd-card reveal ast-ctl">
            <h3 class="adm-section-title">
                <Icon name=IconName::Clipboard size=16/>
                {move || {
                    format!(
                        "الاختبارات ({} اختبار • {} محاولة)",
                        state.quizzes.get().len(),
                        state.submissions.get().len()
                    )
                }}
            </h3>
            <button type="button" class="btn btn-primary" on:click=move |_| router_hdr.navigate("/quizzes")>
                <Icon name=IconName::Clipboard size=14/>
                "فتح مدير الاختبارات"
            </button>
        </div>
        <div class="dd-card ast-list">
            {move || {
                let list = state.quizzes.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Clipboard hint="لا توجد اختبارات لهذا الخورس بعد."/>
                    }.into_any();
                }
                let subs = state.submissions.get();
                let router = router.clone();
                list.into_iter().map(move |q| {
                    let router = router.clone();
                    let id = q.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let title = q.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let active = q.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
                    let count = subs.iter().filter(|s| s.quiz_id.as_deref() == Some(id.as_str())).count();
                    view! {
                        <div class="ast-deacon">
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{title.clone()}</p>
                                <span class="adm-muted">{format!("{} محاولة إجابة", count)}</span>
                            </div>
                            <span class=if active { "chip gold" } else { "chip" }>
                                {if active { "نشط" } else { "موقوف" }}
                            </span>
                            <button type="button" class="adm-icon-btn" title="النتائج"
                                on:click=move |_| router.navigate(&format!("/quizzes/{}/results", id))>
                                <Icon name=IconName::Chart size=14/>
                            </button>
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
    }
}
