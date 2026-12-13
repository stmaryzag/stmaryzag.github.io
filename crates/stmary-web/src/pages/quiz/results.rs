//! `/quizzes/:quizId/results` — QuizResults parity (plan §7): the deacon's
//! own view (banner, percentage ring, stat tiles, per-question breakdown
//! with pass/fail chips) and the staff-all view (summary, filters, the
//! sortable table + expandable rows, CSV export) — split into
//! `results/all.rs` when the single file would exceed the 400-line budget.

mod all;
mod all_stats;

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission, QuizSubmissionAnswer};

use crate::interop;
use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::progress_ring::ProgressRing;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::{q_correct_ids, q_correct_text, q_explanation, q_options, q_prompt};

fn parse_doc<T: serde::de::DeserializeOwned>(entry: &interop::DocEntry) -> Option<T> {
    let mut v = entry.data.clone();
    if let Some(map) = v.as_object_mut() {
        map.insert("id".into(), serde_json::json!(entry.id));
    }
    serde_json::from_value(v).ok()
}

#[component]
pub fn QuizResultsPage(#[prop(into)] quiz_id: String) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let router: RouterCtx = expect_context();

    let quiz: RwSignal<Option<Quiz>> = RwSignal::new(None);
    let my_sub: RwSignal<Option<QuizSubmission>> = RwSignal::new(None);
    let all_subs: RwSignal<Vec<QuizSubmission>> = RwSignal::new(Vec::new());
    let loading: RwSignal<bool> = RwSignal::new(true);
    let error: RwSignal<String> = RwSignal::new(String::new());
    let view_all: RwSignal<bool> = RwSignal::new(false); // staff toggle
    let confetti: RwSignal<bool> = RwSignal::new(false);

    let user = auth.user.get_untracked();
    let is_staff = user
        .as_ref()
        .map(|u| crate::router::admin_access(Some(u)))
        .unwrap_or(false);
    let uid = user.as_ref().and_then(|u| u.id.clone()).unwrap_or_default();

    // Load the quiz + my submission + (staff) every submission.
    {
        let (quiz, my_sub, all_subs, loading, error, confetti) =
            (quiz, my_sub, all_subs, loading, error, confetti);
        let quiz_id = quiz_id.clone();
        let uid = uid.clone();
        leptos::task::spawn_local(async move {
            match interop::get_doc(&format!("quizzes/{quiz_id}")).await {
                Ok(Some(entry)) => match parse_doc::<Quiz>(&entry) {
                    Some(q) => {
                        if !uid.is_empty() {
                            if let Ok(Some(sub)) =
                                interop::get_doc(&format!("quiz_submissions/{}_{}", quiz_id, uid))
                                    .await
                            {
                                if let Some(s) = parse_doc::<QuizSubmission>(&sub) {
                                    if s.passed == Some(true) {
                                        confetti.set(true); // live fireConfetti(60)
                                    }
                                    my_sub.set(Some(s));
                                }
                            }
                        }
                        if is_staff {
                            if let Ok(docs) = interop::get(
                                "quiz_submissions",
                                serde_json::json!({
                                    "wheres": [["quizId", "==", quiz_id]]
                                }),
                            )
                            .await
                            {
                                let mut list: Vec<QuizSubmission> =
                                    docs.iter().filter_map(parse_doc).collect();
                                list.sort_by(|a, b| {
                                    b.percentage.unwrap_or(0).cmp(&a.percentage.unwrap_or(0))
                                });
                                all_subs.set(list);
                            }
                        }
                        quiz.set(Some(q));
                    }
                    None => error.set("تعذّر تحميل نتائج الاختبار: بيانات غير صالحة.".into()),
                },
                Ok(None) => error.set("الاختبار غير موجود أو تم حذفه.".into()),
                Err(e) => error.set(format!("تعذّر تحميل نتائج الاختبار: {}", e.arabic())),
            }
            loading.set(false);
        });
    }

    view! {
        <div class="dd-page qr-page">
            {move || {
                if loading.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let Some(q) = quiz.get() else {
                    return view! {
                        <div class="dd-card reveal qt-error-card">
                            <Icon name=IconName::AlertTriangle size=36/>
                            <h2 class="qt-result-title">"تعذّر تحميل النتائج"</h2>
                            <p class="text-dim">{error.get()}</p>
                        </div>
                    }.into_any();
                };
                let va = view_all.get();
                let my = my_sub.get();
                let subs = all_subs.get();
                if is_staff && va {
                    view! {
                        <all::AllSubmissionsView quiz=q.clone() subs=all_subs groups=groups/>
                    }.into_any()
                } else if is_staff {
                    // Staff "mine" view + the mine/all toggle.
                    view! {
                        <div class="qr-staff">
                            {toggle_tabs(view_all, subs.len())}
                            {my.map(|sub| mine_view(&q, &sub, &subs, &uid).into_any())
                                .unwrap_or_else(|| empty_card(&q, &router, &quiz_id).into_any())}
                        </div>
                    }.into_any()
                } else if let Some(sub) = my {
                    mine_view(&q, &sub, &subs, &uid).into_any()
                } else {
                    empty_card(&q, &router, &quiz_id).into_any()
                }
            }}
            <crate::ui::confetti::Confetti show=confetti count=60 seed=31/>
        </div>
    }
}

/// The staff mine/all toggle (live view toggle).
fn toggle_tabs(view_all: RwSignal<bool>, count: usize) -> impl IntoView {
    view! {
        <div class="qr-view-toggle">
            <button type="button"
                class=move || if !view_all.get() { "qr-view-btn active" } else { "qr-view-btn" }
                on:click=move |_| view_all.set(false)>
                "نتيجتي"
            </button>
            <button type="button"
                class=move || if view_all.get() { "qr-view-btn active" } else { "qr-view-btn" }
                on:click=move |_| view_all.set(true)>
                {format!("كل النتائج ({count})")}
            </button>
        </div>
    }
}

/// The "not taken yet" empty card (take-now deep-link).
fn empty_card(quiz: &Quiz, router: &RouterCtx, quiz_id: &str) -> impl IntoView {
    view! {
        <div class="dd-card reveal qr-empty-card">
            <Icon name=IconName::FileQuestion size=40/>
            <p class="qr-empty-title">"لم تقم بأداء هذا الاختبار بعد"</p>
            <p class="text-dim">{quiz.title.clone().unwrap_or_default()}</p>
            <Button variant=ButtonVariant::Primary
                on_click=Box::new({
                    let router = router.clone();
                    let quiz_id = quiz_id.to_string();
                    move |_: leptos::ev::MouseEvent| router.navigate(&format!("/quizzes/{quiz_id}"))
                })>
                <Icon name=IconName::Sparkles size=16/>
                "ابدأ الاختبار الآن"
            </Button>
        </div>
    }
}

/// The deacon's own submission view (banner + ring + tiles + breakdown).
fn mine_view(
    quiz: &Quiz,
    sub: &QuizSubmission,
    all_subs: &[QuizSubmission],
    uid: &str,
) -> impl IntoView {
    let passed = sub.passed == Some(true);
    let pct: RwSignal<f64> = RwSignal::new(sub.percentage.unwrap_or(0) as f64);
    let questions = quiz.questions.clone().unwrap_or_default();
    let answers = sub.answers.clone().unwrap_or_default();
    // Rank (only the staff-loaded table has everyone's submissions).
    let rank = all_subs
        .iter()
        .position(|s| s.deacon_id.as_deref() == Some(uid))
        .map(|i| i + 1);
    // Total time spent (live sums answers' timeSpentSeconds).
    let total_seconds: i64 = answers
        .values()
        .filter_map(|v| serde_json::from_value::<QuizSubmissionAnswer>(v.clone()).ok())
        .map(|a| a.time_spent_seconds.unwrap_or(0))
        .sum();

    view! {
        // banner
        <div class=if passed { "dd-card reveal qt-result-banner pass" } else { "dd-card reveal qt-result-banner fail" }>
            <span class="qt-result-icon">
                {if passed {
                    view! { <Icon name=IconName::Trophy size=40/> }
                } else {
                    view! { <Icon name=IconName::X size=40/> }
                }}
            </span>
            <h1 class="qt-result-title">
                {if passed { "مبروك! لقد اجتزت الاختبار 🎉" } else { "لم تجتز الاختبار هذه المرة" }}
            </h1>
            <p class="text-dim">{quiz.title.clone().unwrap_or_default()}</p>
        </div>
        // ring + stat tiles
        <div class="dd-card reveal qt-result-stats">
            <ProgressRing percent=pct size=140 stroke=10
                color=if passed { "var(--emerald)".to_string() } else { "var(--rose)".to_string() }/>
            <div class="qt-stat-col">
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"درجتك"</span>
                    <span class="qt-stat-value ltr-token">
                        {format!("{} / {}", sub.score.unwrap_or(0), sub.total_points.unwrap_or(0))}
                    </span>
                </div>
                <div class="qt-stat-tile gold">
                    <span class="text-dim fs-12">"نقاط مكتسبة"</span>
                    <span class="qt-stat-value ltr-token">
                        {format!("+{}", sub.points_awarded.unwrap_or(0))}
                    </span>
                </div>
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"الوقت المستغرق"</span>
                    <span class="qt-stat-value">{format_duration(total_seconds)}</span>
                </div>
                <div class="qt-stat-tile">
                    <span class="text-dim fs-12">"ترتيبك"</span>
                    <span class="qt-stat-value ltr-token">
                        {rank.map(|r| format!("#{r}")).unwrap_or_else(|| "—".into())}
                    </span>
                </div>
            </div>
        </div>
        // per-question breakdown
        {(!questions.is_empty()).then(move || {
            let show_correct = quiz.show_correct_answers != Some(false);
            view! {
                <div class="dd-card reveal qt-review">
                    <h2 class="qt-review-title">
                        <Icon name=IconName::Chart size=16/>
                        "مراجعة الأسئلة"
                    </h2>
                    {questions.iter().enumerate().map(|(idx, q)| {
                        breakdown_row(idx, q, &answers, show_correct)
                    }).collect_view()}
                </div>
            }
        })}
    }
}

/// `m دقيقة s ثانية` (live formatDuration).
fn format_duration(sec: i64) -> String {
    let m = sec / 60;
    let s = sec % 60;
    if m > 0 {
        format!("{m} دقيقة {s} ثانية")
    } else {
        format!("{s} ثانية")
    }
}

/// One question breakdown row (your answer + the correct answer when wrong).
fn breakdown_row(
    idx: usize,
    q: &stmary_core::model::quiz::QuizQuestion,
    answers: &std::collections::HashMap<String, serde_json::Value>,
    show_correct: bool,
) -> impl IntoView {
    let ans: Option<QuizSubmissionAnswer> = q
        .question_id()
        .and_then(|id| answers.get(id))
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let is_correct = ans.as_ref().and_then(|a| a.is_correct) == Some(true);
    let awarded = ans.as_ref().and_then(|a| a.awarded_points).unwrap_or(0);
    let opts = q_options(q);
    let chosen = ans
        .as_ref()
        .map(|a| {
            let txt = a.text_answer.clone().unwrap_or_default();
            if !txt.is_empty() {
                return txt;
            }
            let joined: Vec<&str> = a
                .selected_option_ids
                .clone()
                .unwrap_or_default()
                .iter()
                .filter_map(|id| {
                    opts.iter()
                        .find(|o| o.id.as_deref() == Some(id.as_str()))
                        .and_then(|o| o.text.as_deref())
                })
                .collect();
            if joined.is_empty() {
                "—".to_string()
            } else {
                joined.join("، ")
            }
        })
        .unwrap_or_else(|| "—".into());
    let correct_ids = q_correct_ids(q);
    let correct = if q.kind() == "text_short" {
        q_correct_text(q)
    } else {
        let joined: Vec<&str> = correct_ids
            .iter()
            .filter_map(|id| {
                opts.iter()
                    .find(|o| o.id.as_deref() == Some(id.as_str()))
                    .and_then(|o| o.text.as_deref())
            })
            .collect();
        if joined.is_empty() {
            "—".to_string()
        } else {
            joined.join("، ")
        }
    };
    let explanation = q_explanation(q);
    let prompt = q_prompt(q);
    let points = q.points();
    view! {
        <div class=if is_correct { "qt-review-row ok" } else { "qt-review-row bad" }>
            <div class="qt-review-head">
                <span class="qt-review-prompt">
                    <span class="badge badge-neutral ltr-token">{format!("سؤال {}", idx + 1)}</span>
                    {prompt}
                </span>
                <span class="badge badge-warning ltr-token">
                    {format!("{awarded} / {points} نقطة")}
                </span>
            </div>
            <div class="qt-review-opts">
                <div class=if is_correct { "qt-review-opt chosen-ok" } else { "qt-review-opt chosen-wrong" }>
                    <span class="qt-review-tag">
                        {if is_correct { "✓ إجابتك" } else { "✗ إجابتك" }}
                    </span>
                    {chosen}
                </div>
                {(show_correct && !is_correct).then(|| {
                    view! {
                        <div class="qt-review-opt correct">
                            <span class="qt-review-tag ok">"الإجابة الصحيحة"</span>
                            {correct}
                        </div>
                    }
                })}
            </div>
            {(!explanation.is_empty()).then(|| {
                view! {
                    <p class="qt-review-expl">
                        <Icon name=IconName::FileQuestion size=13/>
                        {explanation}
                    </p>
                }
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use all_stats::{pipeline, SortKey};

    #[test]
    fn duration_format() {
        assert_eq!(format_duration(0), "0 ثانية");
        assert_eq!(format_duration(75), "1 دقيقة 15 ثانية");
        assert_eq!(format_duration(60), "1 دقيقة 0 ثانية");
    }

    fn bare_store() -> GroupStore {
        GroupStore {
            active_group_id: RwSignal::new("chorus_11".into()),
            groups: RwSignal::new(Vec::new()),
        }
    }

    #[test]
    fn pipeline_filters_and_sorts() {
        let groups = bare_store();
        let sub = |name: &str, gid: &str, pct: i64, when: &str| {
            serde_json::from_value(serde_json::json!({
                "deaconId": format!("u_{name}"),
                "deaconName": name,
                "groupId": gid,
                "percentage": pct,
                "score": pct,
                "submittedAt": when,
            }))
            .unwrap()
        };
        let subs = vec![
            sub("مينا", "chorus_11", 90, "2026-01-02T10:00:00Z"),
            sub("يوستينا", "chorus_12", 70, "2026-01-03T10:00:00Z"),
            sub("بيتر", "chorus_11", 50, "2026-01-01T10:00:00Z"),
        ];
        // Group filter.
        let out = pipeline(&subs, &groups, "chorus_11", "", SortKey::Percentage, false);
        assert_eq!(out.len(), 2);
        // Search filter.
        let out = pipeline(&subs, &groups, "all", "يوستينا", SortKey::Percentage, false);
        assert_eq!(out.len(), 1);
        // Percentage desc default.
        let out = pipeline(&subs, &groups, "all", "", SortKey::Percentage, false);
        assert_eq!(out[0].percentage, Some(90));
        // Name asc.
        let out = pipeline(&subs, &groups, "all", "", SortKey::Name, true);
        assert_eq!(out.len(), 3);
        // Submitted asc.
        let out = pipeline(&subs, &groups, "all", "", SortKey::Submitted, true);
        assert_eq!(out[0].submitted_at.as_deref(), Some("2026-01-01T10:00:00Z"));
    }
}
