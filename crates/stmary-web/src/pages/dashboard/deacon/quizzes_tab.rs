//! "الاختبارات" tab — quizzes list (active + inside their start/end window,
//! visible to my khorus), my submissions summary and links to the quiz
//! routes (taker/results pages are stage E1 stubs for now).

use leptos::prelude::*;

use super::state::DeaconState;
use crate::router::RouterCtx;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;

#[component]
pub fn QuizzesTab(state: DeaconState) -> impl IntoView {
    let router: RouterCtx = expect_context();
    view! {
        <div class="dd-tab">
            {move || {
                let quizzes = state.visible_quizzes();
                let submissions = state.submissions.get();
                let passed = submissions.iter().filter(|s| s.passed == Some(true)).count();
                view! {
                    <div class="dd-card reveal quiz-summary">
                        <h3>"اختباراتي"</h3>
                        <div class="quiz-sum-chips">
                            <Badge tone=BadgeTone::Info>{format!("{} اختبار متاح", quizzes.len())}</Badge>
                            <Badge tone=BadgeTone::Success>{format!("اجتزت {passed}")}</Badge>
                            <Badge tone=BadgeTone::Warning>{format!("قدّمت {}", submissions.len())}</Badge>
                        </div>
                    </div>
                }
            }}
            {move || {
                let quizzes = state.visible_quizzes();
                if quizzes.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Clipboard
                            hint="لا توجد اختبارات متاحة حالياً — تابع صفحتك لاكتشاف الاختبارات الجديدة فور نشرها!"/>
                    }.into_any();
                }
                let submissions = state.submissions.get();
                view! {
                    <div class="quiz-list">
                        {quizzes.iter().enumerate().map(|(i, quiz)| {
                            let sub = submissions.iter().find(|s| s.quiz_id.as_deref() == quiz.id.as_deref());
                            let (name, icon, color) = quiz
                                .subject
                                .map(|s| s.info_ar())
                                .unwrap_or(("مواد أخرى", "📚", "#64748B"));
                            let questions = quiz.questions.as_ref().map(|q| q.len()).unwrap_or(0);
                            view! {
                                <div class="dd-card reveal quiz-card"
                                    style=format!(
                                        "animation-delay: {}ms; --subject-color: {color}",
                                        (i.min(9)) * 40,
                                    )>
                                    <div class="quiz-head">
                                        <span class="quiz-subject-icon">{icon}</span>
                                        <div class="quiz-info">
                                            <span class="quiz-title">{quiz.title.clone().unwrap_or_default()}</span>
                                            <span class="quiz-desc">{quiz.description.clone().unwrap_or_default()}</span>
                                            <div class="quiz-chips">
                                                <Badge tone=BadgeTone::Neutral>{name}</Badge>
                                                <Badge tone=BadgeTone::Info>{format!("{questions} سؤال")}</Badge>
                                                {quiz.time_limit_minutes.filter(|m| *m > 0).map(|m| {
                                                    view! { <Badge tone=BadgeTone::Warning>{format!("{m} دقيقة")}</Badge> }
                                                })}
                                                {quiz.points_reward.map(|p| {
                                                    view! { <Badge tone=BadgeTone::Success>{format!("+{p} XP")}</Badge> }
                                                })}
                                            </div>
                                        </div>
                                    </div>
                                    {match sub {
                                        Some(s) => {
                                            let passed = s.passed == Some(true);
                                            let pct = s.percentage.unwrap_or(0);
                                            let quiz_id = quiz.id.clone().unwrap_or_default();
                                            let router2 = router.clone();
                                            view! {
                                                <div class="quiz-status">
                                                    <span class=format!("badge {}", if passed { "badge-success" } else { "badge-danger" })>
                                                        {if passed { format!("اجتازت ({pct}%)") } else { format!("لم تجتز ({pct}%)") }}
                                                    </span>
                                                    <Button variant=ButtonVariant::Soft
                                                        on_click=Box::new(move |_| {
                                                            router2.navigate(&format!("/quizzes/{quiz_id}/results"))
                                                        })>
                                                        "عرض النتائج"
                                                    </Button>
                                                </div>
                                            }.into_any()
                                        }
                                        None => {
                                            let quiz_id = quiz.id.clone().unwrap_or_default();
                                            let router3 = router.clone();
                                            view! {
                                                <div class="quiz-status">
                                                    <Badge tone=BadgeTone::Warning>"لم تُختبَر"</Badge>
                                                    <Button variant=ButtonVariant::Primary
                                                        on_click=Box::new(move |_| {
                                                            router3.navigate(&format!("/quizzes/{quiz_id}"))
                                                        })>
                                                        "ابدأ الاختبار"
                                                    </Button>
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
