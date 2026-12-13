//! `/quizzes/:quizId` — QuizTaker parity (plan §7): start screen (rules /
//! timer / reward), the one-question-per-screen flow with the QuizStepper
//! progress dots and the per-question timerSeconds, the submit write path
//! (quiz_submissions `${quizId}_${deaconId}` + the quiz points_log award +
//! the award notification) and the jump-to-results when already submitted
//! with `!allowRetake`. Timer expiry auto-submits. Question screen in
//! `taker/question.rs`, results screen in `taker/review.rs`, the submit
//! path + start screen in `taker/acts.rs`, the timer machinery in
//! `taker/state.rs`.

mod acts;
mod question;
mod review;
mod state;

use std::collections::HashMap;

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission, QuizSubmissionAnswer};

use crate::interop;
use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::toasts::Toasts;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::QuizStatus;
use state::{TickState, TAKER_TICK};

const PHASE_START: u8 = 0;
const PHASE_TAKING: u8 = 1;
const PHASE_RESULTS: u8 = 2;

// ---------------------------------------------------------------------------
// The page.
// ---------------------------------------------------------------------------

#[component]
pub fn QuizTakerPage(#[prop(into)] quiz_id: String) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let toasts: Toasts = expect_context();
    let router: RouterCtx = expect_context();

    let quiz: RwSignal<Option<Quiz>> = RwSignal::new(None);
    let existing: RwSignal<Option<QuizSubmission>> = RwSignal::new(None);
    let result: RwSignal<Option<QuizSubmission>> = RwSignal::new(None);
    let phase: RwSignal<u8> = RwSignal::new(PHASE_START);
    let current: RwSignal<usize> = RwSignal::new(0);
    let answers: RwSignal<HashMap<String, QuizSubmissionAnswer>> = RwSignal::new(HashMap::new());
    let submitting: RwSignal<bool> = RwSignal::new(false);
    let seconds_left: RwSignal<Option<i64>> = RwSignal::new(None);
    let timer_label: RwSignal<String> = RwSignal::new(String::new());
    let loading: RwSignal<bool> = RwSignal::new(true);
    let error: RwSignal<String> = RwSignal::new(String::new());
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let confetti: RwSignal<bool> = RwSignal::new(false);
    let busy_submit: RwSignal<bool> = RwSignal::new(false);

    // Load the quiz + any existing submission (one-shot).
    {
        let (quiz, existing, loading, error, phase) = (quiz, existing, loading, error, phase);
        let quiz_id = quiz_id.clone();
        leptos::task::spawn_local(async move {
            let uid = auth
                .user
                .get_untracked()
                .and_then(|u| u.id.clone())
                .unwrap_or_default();
            match interop::get_doc(&format!("quizzes/{quiz_id}")).await {
                Ok(Some(entry)) => {
                    let mut data = entry.data.clone();
                    if let Some(map) = data.as_object_mut() {
                        map.insert("id".into(), serde_json::json!(entry.id));
                    }
                    match serde_json::from_value::<Quiz>(data) {
                        Ok(q) => {
                            let mut found = None;
                            if !uid.is_empty() {
                                if let Ok(Some(sub)) = interop::get_doc(&format!(
                                    "quiz_submissions/{}_{}",
                                    quiz_id, uid
                                ))
                                .await
                                {
                                    found = serde_json::from_value::<QuizSubmission>(sub.data).ok();
                                }
                            }
                            // Already submitted & no retake → jump to results.
                            let jump = found.is_some() && q.allow_retake != Some(true);
                            existing.set(found);
                            quiz.set(Some(q));
                            if jump {
                                phase.set(PHASE_RESULTS);
                            }
                        }
                        Err(_) => error.set("تعذّر تحميل الاختبار: بيانات غير صالحة.".into()),
                    }
                }
                Ok(None) => error.set("هذا الاختبار غير موجود أو تم حذفه.".into()),
                Err(e) => error.set(format!("تعذّر تحميل الاختبار: {}", e.arabic())),
            }
            loading.set(false);
        });
    }

    let tick_state = TickState {
        phase,
        seconds_left,
        submitting,
        busy_submit,
        quiz,
        answers,
        auth,
        toasts,
        result,
        confetti,
    };

    // Timer (re-)arm: total timer wins, else the per-question timerSeconds.
    Effect::new(move |_| {
        let (p, idx) = (phase.get(), current.get());
        TAKER_TICK.with(|t| *t.borrow_mut() = None);
        if p != PHASE_TAKING {
            seconds_left.set(None);
            timer_label.set(String::new());
            return;
        }
        let Some(q) = quiz.get() else { return };
        let secs = if q.time_limit_minutes.unwrap_or(0) > 0 {
            timer_label.set("الوقت المتبقي للاختبار".into());
            Some(q.time_limit_minutes.unwrap_or(0) * 60)
        } else {
            let qs = q.questions.unwrap_or_default();
            let per_question = qs
                .get(idx)
                .map(|qq| qq.timer_seconds().unwrap_or(0))
                .filter(|s| *s > 0);
            if per_question.is_some() {
                timer_label.set("وقت هذا السؤال".into());
            }
            per_question
        };
        seconds_left.set(secs);
        if let Some(left) = secs {
            state::arm_tick(left, tick_state);
        }
    });

    // Manual submit (confirm first — live window.confirm, plan §2#4).
    let on_confirm: ConfirmFn = std::sync::Arc::new(move |_| {
        state::run_submit(tick_state);
    });
    let start_quiz = move |_: leptos::ev::MouseEvent| {
        answers.set(HashMap::new());
        current.set(0);
        phase.set(PHASE_TAKING);
    };
    fn back_to_quizzes(router: RouterCtx) -> impl Fn(leptos::ev::MouseEvent) + 'static {
        move |_: leptos::ev::MouseEvent| router.navigate("/quizzes")
    }

    view! {
        <div class="dd-page qt-page">
            {move || {
                if loading.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let Some(q) = quiz.get() else {
                    return view! {
                        <div class="dd-card reveal qt-error-card">
                            <Icon name=IconName::AlertTriangle size=36/>
                            <h2 class="qt-result-title">"تعذر تحميل الاختبار"</h2>
                            <p class="text-dim">{error.get()}</p>
                            <Button variant=ButtonVariant::Soft on_click=Box::new(back_to_quizzes(router.clone()))>
                                <Icon name=IconName::ChevronRight size=14/>
                                "العودة للاختبارات"
                            </Button>
                        </div>
                    }.into_any();
                };
                // Availability window (start/taking phases only).
                if phase.get() != PHASE_RESULTS {
                    let status = QuizStatus::of(&q);
                    if status != QuizStatus::Active {
                        let reason = match status {
                            QuizStatus::Inactive => {
                                "هذا الاختبار مغلق مؤقتاً من قبل الخادم.".to_string()
                            }
                            QuizStatus::Upcoming => format!(
                                "يبدأ هذا الاختبار في {}.",
                                super::date_ar(q.start_date.as_deref().unwrap_or(""))
                            ),
                            QuizStatus::Ended => format!(
                                "انتهى موعد تقديم هذا الاختبار في {}.",
                                super::date_ar(q.end_date.as_deref().unwrap_or(""))
                            ),
                            QuizStatus::Active => String::new(),
                        };
                        return view! {
                            <div class="dd-card reveal qt-error-card">
                                <Icon name=IconName::Clock size=36/>
                                <h2 class="qt-result-title">"الاختبار غير متاح الآن"</h2>
                                <p class="text-dim">{reason}</p>
                                <Button variant=ButtonVariant::Soft on_click=Box::new(back_to_quizzes(router.clone()))>
                                    <Icon name=IconName::ChevronRight size=14/>
                                    "العودة للاختبارات"
                                </Button>
                            </div>
                        }.into_any();
                    }
                }
                match phase.get() {
                    PHASE_RESULTS => {
                        let sub = result.get().or(existing.get()).unwrap_or_default();
                        view! {
                            <review::TakerResultsView quiz=q.clone() submission=sub/>
                            <div class="qt-center">
                                <Button variant=ButtonVariant::Soft on_click=Box::new(back_to_quizzes(router.clone()))>
                                    <Icon name=IconName::ChevronRight size=14/>
                                    "العودة للاختبارات"
                                </Button>
                            </div>
                        }.into_any()
                    }
                    PHASE_TAKING => {
                        view! {
                            <question::TakerQuestion quiz=q.clone() current=current
                                answers=answers seconds_left=seconds_left
                                timer_label=timer_label submitting=submitting.get_untracked()
                                confirm_open=confirm_open/>
                            <ConfirmDialog open=confirm_open
                                message="هل أنت متأكد من تسليم إجاباتك؟ لا يمكن التراجع بعد التسليم."
                                on_confirm=on_confirm.clone()/>
                        }.into_any()
                    }
                    // start screen
                    _ => acts::start_screen(&q, existing.get(), start_quiz).into_any(),
                }
            }}
            <crate::ui::confetti::Confetti show=confetti count=80 seed=29/>
        </div>
    }
}
