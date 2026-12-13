//! The taker's own results screen (split from `taker.rs`): the pass/fail
//! banner, the animated percentage ring + score/points tiles (only when
//! `showResultsImmediately`), and the per-question review with correct/incorrect
//! option marks (also needs `showCorrectAnswers`) — live verbatim strings.

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission, QuizSubmissionAnswer};

use crate::ui::icon::{Icon, IconName};
use crate::ui::motion::prefers_reduced_motion;
use crate::ui::progress_ring::ProgressRing;

use super::super::{q_correct_ids, q_correct_text, q_explanation, q_options, q_prompt};

const COUNT_STEP_MS: u32 = 40;

/// Self-terminating count-up tick (ease-out cubic — live animateNumber,
/// stat_card's loop adapted to f64).
fn count_step(displayed: RwSignal<f64>, to: f64, steps: u32, n: u32) {
    if n >= steps {
        displayed.set(to);
        return;
    }
    let eased = 1.0 - (1.0 - (n as f64 / steps as f64)).powi(3);
    displayed.set(to * eased);
    gloo_timers::callback::Timeout::new(COUNT_STEP_MS, move || {
        count_step(displayed, to, steps, n + 1);
    })
    .forget();
}

fn count_up(displayed: RwSignal<f64>, to: f64) {
    if prefers_reduced_motion() {
        displayed.set(to);
        return;
    }
    let steps = (900 / COUNT_STEP_MS).max(1);
    count_step(displayed, to, steps, 0);
}

/// The results screen (a just-submitted or pre-existing submission).
#[component]
pub(super) fn TakerResultsView(quiz: Quiz, submission: QuizSubmission) -> impl IntoView {
    let passed = submission.passed == Some(true);
    let show_immediate = quiz.show_results_immediately != Some(false);
    let show_answers = quiz.show_correct_answers != Some(false);
    let pct: RwSignal<f64> = RwSignal::new(0.0);
    let questions = quiz.questions.clone().unwrap_or_default();
    let answers = submission.answers.clone().unwrap_or_default();

    // Count-up percentage (live animateNumber parity).
    let target = submission.percentage.unwrap_or(0) as f64;
    count_up(pct, target);

    view! {
        // banner
        <div class=if passed { "dd-card reveal qt-result-banner pass" } else { "dd-card reveal qt-result-banner fail" }>
            <span class="qt-result-icon">
                {if passed {
                    view! { <Icon name=IconName::Trophy size=40/> }
                } else {
                    view! { <Icon name=IconName::AlertTriangle size=40/> }
                }}
            </span>
            <h1 class="qt-result-title">
                {if passed { "مبروك! اجتزت الاختبار بنجاح 🎉" } else { "لم تجتز الاختبار هذه المرة" }}
            </h1>
            <p class="text-dim">{quiz.title.clone().unwrap_or_default()}</p>
        </div>
        // percentage + stats (showResultsImmediately gate)
        {show_immediate.then(move || {
            let pct = pct;
            view! {
                <div class="dd-card reveal qt-result-stats">
                    <ProgressRing percent=pct size=140 stroke=10
                        color=if passed { "var(--emerald)".to_string() } else { "var(--rose)".to_string() }/>
                    <div class="qt-stat-col">
                        <div class="qt-stat-tile">
                            <span class="text-dim fs-12">"الدرجة"</span>
                            <span class="qt-stat-value ltr-token">
                                {format!("{} / {}", submission.score.unwrap_or(0), submission.total_points.unwrap_or(0))}
                            </span>
                        </div>
                        {(submission.points_awarded.unwrap_or(0) > 0).then(|| {
                            view! {
                                <div class="qt-stat-tile gold">
                                    <Icon name=IconName::Sparkles size=14/>
                                    <span class="qt-stat-value ltr-token">
                                        {format!("+{} نقطة", submission.points_awarded.unwrap_or(0))}
                                    </span>
                                </div>
                            }
                        })}
                        <div class=if passed { "qt-stat-tile pass" } else { "qt-stat-tile fail" }>
                            {if passed { "✅ ناجح" } else { "❌ يحتاج إعادة" }}
                        </div>
                    </div>
                </div>
            }
        })}
        {(!show_immediate).then(|| {
            view! {
                <div class="dd-card qt-later">
                    <Icon name=IconName::Clock size=16/>
                    "سيتم إعلان النتائج لاحقاً من قبل الخادم."
                </div>
            }
        })}
        // per-question review (needs both gates)
        {(show_immediate && show_answers).then(move || {
            let answers = answers;
            view! {
                <div class="dd-card reveal qt-review">
                    <h2 class="qt-review-title">
                        <Icon name=IconName::FileQuestion size=16/>
                        "مراجعة الإجابات والنموذج الصحيح"
                    </h2>
                    {questions.iter().enumerate().map(|(idx, q)| {
                        let ans: Option<QuizSubmissionAnswer> = q
                            .question_id()
                            .and_then(|id| answers.get(id))
                            .and_then(|v| serde_json::from_value(v.clone()).ok());
                        let is_correct = ans.as_ref().and_then(|a| a.is_correct) == Some(true);
                        let awarded = ans.as_ref().and_then(|a| a.awarded_points).unwrap_or(0);
                        let selected = ans
                            .as_ref()
                            .and_then(|a| a.selected_option_ids.clone())
                            .unwrap_or_default();
                        let chosen_text = ans
                            .as_ref()
                            .and_then(|a| a.text_answer.clone())
                            .unwrap_or_default();
                        let correct_ids = q_correct_ids(q);
                        let correct_text = q_correct_text(q);
                        let opts = q_options(q);
                        let explanation = q_explanation(q);
                        let prompt = q_prompt(q);
                        let points = q.points();
                        view! {
                            <div class=if is_correct { "qt-review-row ok" } else { "qt-review-row bad" }>
                                <div class="qt-review-head">
                                    <span class="qt-review-prompt">
                                        <span class="text-dim ltr-token">{format!("{}.", idx + 1)}</span>
                                        {prompt}
                                    </span>
                                    <span class="badge badge-warning ltr-token">
                                        {format!("{awarded} / {points}")}
                                    </span>
                                </div>
                                // options with the correct/chosen marks
                                {(!opts.is_empty()).then(move || {
                                    let opts2 = opts.clone();
                                    let sel2 = selected.clone();
                                    let cor2 = correct_ids.clone();
                                    view! {
                                        <div class="qt-review-opts">
                                            {opts2.into_iter().map(|opt| {
                                                let opt_id = opt.id.clone().unwrap_or_default();
                                                let opt_text = opt.text.clone().unwrap_or_default();
                                                let is_correct_opt = cor2.contains(&opt_id);
                                                let was_chosen = sel2.contains(&opt_id);
                                                let cls = if is_correct_opt {
                                                    "qt-review-opt correct"
                                                } else if was_chosen {
                                                    "qt-review-opt chosen-wrong"
                                                } else {
                                                    "qt-review-opt"
                                                };
                                                view! {
                                                    <div class=cls>
                                                        {is_correct_opt.then(|| view! {
                                                            <Icon name=IconName::Check size=13/>
                                                        })}
                                                        {(!is_correct_opt && was_chosen).then(|| view! {
                                                            <Icon name=IconName::X size=13/>
                                                        })}
                                                        <span>{opt_text}</span>
                                                        {is_correct_opt.then(|| view! {
                                                            <span class="qt-review-tag ok">"الإجابة الصحيحة"</span>
                                                        })}
                                                        {(!is_correct_opt && was_chosen).then(|| view! {
                                                            <span class="qt-review-tag bad">"إجابتك"</span>
                                                        })}
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </div>
                                    }
                                })}
                                // text answer rows
                                {(q.kind() == "text_short").then(move || {
                                    let chosen2 = chosen_text.clone();
                                    let correct2 = correct_text.clone();
                                    view! {
                                        <div class="qt-review-opts">
                                            <div class="qt-review-opt chosen-wrong">
                                                <span class="qt-review-tag bad">"إجابتك"</span>
                                                {if chosen2.is_empty() { "—".to_string() } else { chosen2 }}
                                            </div>
                                            <div class="qt-review-opt correct">
                                                <span class="qt-review-tag ok">"الإجابة الصحيحة"</span>
                                                {correct2}
                                            </div>
                                        </div>
                                    }
                                })}
                                // explanation
                                {(!explanation.is_empty()).then(move || {
                                    let expl = explanation.clone();
                                    view! {
                                        <p class="qt-review-expl">
                                            <Icon name=IconName::FileQuestion size=13/>
                                            {expl}
                                        </p>
                                    }
                                })}
                            </div>
                        }
                    }).collect_view()}
                </div>
            }
        })}
    }
}
