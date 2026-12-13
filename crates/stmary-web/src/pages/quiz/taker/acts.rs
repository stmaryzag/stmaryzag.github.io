//! Taker actions (split from `taker.rs`): the submit write path (the live
//! handleSubmit — quiz_submissions `${quizId}_${deaconId}` + the quiz
//! points_log award + the award notification) and the start screen
//! (rules / timer / reward intro with the live verbatim labels).

use std::collections::HashMap;

use leptos::prelude::*;

use stmary_core::ids::quiz_submission_id;
use stmary_core::model::quiz::{Quiz, QuizSubmission, QuizSubmissionAnswer};

use crate::interop;
use crate::store::auth::AuthStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::super::evaluate_answer;

/// The submit write path (live handleSubmit).
pub(super) async fn submit_quiz(
    quiz: &Quiz,
    auth: &AuthStore,
    toasts: Toasts,
    answers: &HashMap<String, QuizSubmissionAnswer>,
) -> Result<QuizSubmission, interop::InteropError> {
    let user = auth.user.get_untracked();
    let deacon_id = user.as_ref().and_then(|u| u.id.clone()).unwrap_or_default();
    let deacon_name = user
        .as_ref()
        .and_then(|u| {
            u.full_name
                .clone()
                .filter(|n| !n.is_empty())
                .or_else(|| u.username.clone())
        })
        .unwrap_or_default();
    let deacon_group = user
        .as_ref()
        .and_then(|u| u.group_id.clone())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "all".into());

    // Evaluate every question (live scoring semantics via `evaluate_answer`).
    let mut earned = 0i64;
    let mut evaluated = serde_json::Map::new();
    for q in quiz.questions.clone().unwrap_or_default().iter() {
        let qid = q.question_id().unwrap_or_default().to_string();
        let ans = answers.get(&qid);
        let (is_correct, awarded) = evaluate_answer(q, ans);
        earned += awarded;
        evaluated.insert(
            qid.clone(),
            serde_json::json!({
                "questionId": qid,
                "selectedOptionIds": ans
                    .and_then(|a| a.selected_option_ids.clone())
                    .unwrap_or_default(),
                "textAnswer": ans.and_then(|a| a.text_answer.clone()).unwrap_or_default(),
                "isCorrect": is_correct,
                "awardedPoints": awarded,
            }),
        );
    }
    let total_points = quiz.total_points.unwrap_or(0).max(1);
    let percentage = (earned as f64 / total_points as f64 * 100.0).round() as i64;
    let passed = percentage >= quiz.passing_percentage.unwrap_or(60);
    let reward = quiz.points_reward.unwrap_or(0);
    let points_awarded = if passed && reward > 0 { reward } else { 0 };
    let group_id = quiz
        .group_id
        .clone()
        .filter(|g| !g.is_empty())
        .unwrap_or(deacon_group);
    let now = interop::now_iso();
    let month_key = now.get(0..7).unwrap_or("1970-01").to_string();
    // Deterministic id `${quizId}_${deaconId}` — the core §5.1 builder is the
    // single source for BOTH the doc path and the in-doc `id` field (live
    // QuizTaker writes the same string in both places).
    let quiz_id = quiz.id.clone().unwrap_or_default();
    let sub_id = quiz_submission_id(&quiz_id, &deacon_id);
    let submission = serde_json::json!({
        "id": sub_id.clone(),
        "quizId": quiz.id,
        "quizTitle": quiz.title,
        "deaconId": deacon_id,
        "deaconName": deacon_name,
        "groupId": group_id,
        "score": earned,
        "totalPoints": quiz.total_points.unwrap_or(0),
        "percentage": percentage,
        "passed": passed,
        "pointsAwarded": points_awarded,
        "submittedAt": now,
        "answers": evaluated,
    });
    interop::set_doc(
        &format!("quiz_submissions/{sub_id}"),
        submission.clone(),
        false,
    )
    .await?;

    // Points award + notification (pass only — live addDoc reward).
    if points_awarded > 0 {
        let reason = format!("اجتياز اختبار: {}", quiz.title.clone().unwrap_or_default());
        interop::add_doc(
            "points_log",
            serde_json::json!({
                "deaconId": deacon_id,
                "reason": reason,
                "points": points_awarded,
                "date": now,
                "addedBy": "system_quiz",
                "monthKey": month_key,
                "source": "quiz",
                "activityTypeId": "quiz",
                "groupId": group_id,
            }),
        )
        .await?;
        crate::pages::dashboard::notify::send_points_notification(
            &deacon_id,
            points_awarded,
            &format!("اجتياز اختبار: {}", quiz.title.clone().unwrap_or_default()),
            false,
        )
        .await;
    }
    let _ = toasts; // failure path surfaces via the returned error
    Ok(serde_json::from_value(submission).unwrap_or_default())
}

/// The start screen (rules / timer / reward intro — live verbatim labels).
pub(super) fn start_screen(
    quiz: &Quiz,
    existing: Option<QuizSubmission>,
    start: impl Fn(leptos::ev::MouseEvent) + 'static,
) -> impl IntoView {
    let (subject_label, subject_icon) = match quiz.subject {
        Some(stmary_core::model::study::StudySubject::Rituals) => ("الطقس", "🕯️"),
        Some(stmary_core::model::study::StudySubject::Coptic) => ("القبطية", "☩"),
        Some(stmary_core::model::study::StudySubject::Bible) => ("الكتاب المقدس", "📖"),
        Some(stmary_core::model::study::StudySubject::Creed) => ("العقيدة", "✝️"),
        Some(stmary_core::model::study::StudySubject::Patrology) => ("سير الآباء", "📜"),
        Some(stmary_core::model::study::StudySubject::Spiritual) => ("روحيات", "🕊️"),
        _ => ("الألحان", "🎵"),
    };
    let questions = quiz.questions.as_ref().map(|q| q.len()).unwrap_or(0);
    let reward = quiz.points_reward.unwrap_or(0);
    view! {
        <div class="dd-card reveal qt-start">
            <div class="qt-start-head">
                <span class="quiz-subject-icon gold">{subject_icon}</span>
                <div>
                    <h1 class="adm-title">{quiz.title.clone().unwrap_or_default()}</h1>
                    <span class="text-dim fs-12">{format!("اختبار في {subject_label}")}</span>
                </div>
            </div>
            {quiz.description.clone().filter(|d| !d.is_empty()).map(|d| {
                view! { <p class="qt-start-desc">{d}</p> }
            })}
            {quiz.instructions.clone().filter(|i| !i.is_empty()).map(|i| {
                view! {
                    <div class="qt-instructions">
                        <span class="qt-instructions-title">"تعليمات"</span>
                        <p>{i}</p>
                    </div>
                }
            })}
            // stats grid
            <div class="qt-start-stats">
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"عدد الأسئلة"</span>
                    <span class="qt-stat-value ltr-token">{questions}</span>
                </div>
                <div class="qt-stat-tile gold">
                    <span class="text-dim fs-12">"إجمالي الدرجات"</span>
                    <span class="qt-stat-value ltr-token">{quiz.total_points.unwrap_or(0)}</span>
                </div>
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"المدة"</span>
                    <span class="qt-stat-value">
                        {match quiz.time_limit_minutes {
                            Some(m) if m > 0 => format!("{m} دقيقة"),
                            _ => "بدون".into(),
                        }}
                    </span>
                </div>
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"نسبة النجاح"</span>
                    <span class="qt-stat-value ltr-token">
                        {format!("{}%", quiz.passing_percentage.unwrap_or(60))}
                    </span>
                </div>
            </div>
            {(reward > 0).then(|| {
                view! {
                    <div class="qt-reward-note">
                        <Icon name=IconName::Trophy size=16/>
                        <span>
                            "عند اجتياز الاختبار ستحصل على "
                            <b class="ltr-token">{format!("+{reward}")}</b>
                            " نقطة"
                        </span>
                    </div>
                }
            })}
            {existing.map(|sub| {
                view! {
                    <div class="qt-retake-note">
                        <Icon name=IconName::Check size=14/>
                        <span>
                            {format!(
                                "لديك محاولة سابقة بنسبة {}% — يمكنك إعادة المحاولة الآن.",
                                sub.percentage.unwrap_or(0)
                            )}
                        </span>
                    </div>
                }
            })}
            <button type="button" class="btn btn-primary qt-start-btn" on:click=start>
                <Icon name=IconName::Sparkles size=18/>
                "ابدأ الاختبار"
            </button>
        </div>
    }
}
