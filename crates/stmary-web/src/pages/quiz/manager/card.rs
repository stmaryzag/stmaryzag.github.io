//! QuizManager support (split from `manager.rs`): snapshot parsers, the
//! filter/sort pipeline and the quiz card (subject + status badges, stats
//! grid, date window, my-submission chip, staff CRUD actions and the
//! deacon take/results buttons).

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission};
use stmary_core::model::study::StudySubject;

use crate::interop::{self, DocEntry};
use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::icon::{Icon, IconName};

use super::super::{date_ar, QuizStatus};

/// QuizManager's own subject table (label + emoji, live verbatim — distinct
/// from the builder/taker labels).
pub(super) fn subject_badge(s: Option<StudySubject>) -> (&'static str, &'static str) {
    match s {
        Some(StudySubject::Hymns) => ("ألحان", "🎵"),
        Some(StudySubject::Rituals) => ("طقس", "🕯️"),
        Some(StudySubject::Coptic) => ("قبطي", "☩"),
        Some(StudySubject::Bible) => ("كتاب مقدس", "📖"),
        Some(StudySubject::Creed) => ("إيمان", "✝️"),
        Some(StudySubject::Patrology) => ("آبائيات", "📜"),
        Some(StudySubject::Spiritual) => ("روحيات", "🕊️"),
        _ => ("ألحان", "🎵"),
    }
}

/// Firestore subject key of a subject (the serde string).
pub(super) fn subject_key(s: StudySubject) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "hymns".into())
}

/// Parses quiz snapshots (doc id injected) + createdAt-desc sort.
pub(super) fn parse_quizzes(docs: &[DocEntry]) -> Vec<Quiz> {
    let mut list: Vec<Quiz> = docs
        .iter()
        .filter_map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            serde_json::from_value(v).ok()
        })
        .collect();
    list.sort_by_key(|q| std::cmp::Reverse(q.created_at.clone().unwrap_or_default()));
    list
}

/// Parses my-submission snapshots (doc id injected).
pub(super) fn parse_subs(docs: &[DocEntry]) -> Vec<QuizSubmission> {
    docs.iter()
        .filter_map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            serde_json::from_value(v).ok()
        })
        .collect()
}

/// The live filter pipeline: khorus (a specific group sees its own + 'all'),
/// subject, search over title+description; sort by end-date asc (missing
/// ends last) or created desc (defensive re-sort of the server order).
pub(super) fn filtered(
    quizzes: &[Quiz],
    group: &str,
    subject: &str,
    search: &str,
    sort_by: usize,
) -> Vec<Quiz> {
    filtered_with(
        quizzes,
        group,
        subject,
        search,
        sort_by,
        super::super::parse_time_ms,
    )
}

/// The same pipeline with an injected date parser (host-testable — the
/// production path uses the JS-clock parser).
fn filtered_with(
    quizzes: &[Quiz],
    group: &str,
    subject: &str,
    search: &str,
    sort_by: usize,
    parse: fn(Option<&str>) -> Option<f64>,
) -> Vec<Quiz> {
    let q = search.trim().to_lowercase();
    let mut list: Vec<Quiz> = quizzes
        .iter()
        .filter(|quiz| {
            if group != "all"
                && quiz.group_id.as_deref() != Some("all")
                && quiz.group_id.as_deref() != Some(group)
            {
                return false;
            }
            if subject != "all"
                && subject_key(quiz.subject.unwrap_or(StudySubject::Hymns)) != subject
            {
                return false;
            }
            if !q.is_empty() {
                let hay = format!(
                    "{} {}",
                    quiz.title.clone().unwrap_or_default(),
                    quiz.description.clone().unwrap_or_default()
                )
                .to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    if sort_by == 1 {
        list.sort_by(
            |a, b| match (parse(a.end_date.as_deref()), parse(b.end_date.as_deref())) {
                (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            },
        );
    } else {
        list.sort_by_key(|q| std::cmp::Reverse(q.created_at.clone().unwrap_or_default()));
    }
    list
}

/// One quiz card (manager list).
#[component]
pub(super) fn ManagerCard(
    quiz: Quiz,
    #[prop(default = 0)] index: usize,
    #[prop(default = false)] is_staff: bool,
    #[prop(default = false)] is_deacon: bool,
    my_subs: RwSignal<Vec<QuizSubmission>>,
    router: RouterCtx,
    groups: GroupStore,
    toasts: Toasts,
    pending_del: RwSignal<Option<Quiz>>,
    confirm_open: RwSignal<bool>,
) -> impl IntoView {
    let status = QuizStatus::of(&quiz);
    let (label, icon) = subject_badge(quiz.subject);
    let questions = quiz.questions.as_ref().map(|q| q.len()).unwrap_or(0);
    let total_points = quiz.total_points.unwrap_or(0);
    let quiz_id = quiz.id.clone().unwrap_or_default();
    let quiz_title = quiz.title.clone().unwrap_or_default();
    let my_sub = my_subs
        .get_untracked()
        .into_iter()
        .find(|s| s.quiz_id.as_deref() == Some(quiz_id.as_str()));

    // Deacon action availability (live canTake / canViewResults).
    let can_take =
        status == QuizStatus::Active && (my_sub.is_none() || quiz.allow_retake == Some(true));
    let can_view = my_sub.is_some();

    // Staff: toggle active + delete.
    let toggle = {
        let quiz = quiz.clone();
        move |_: leptos::ev::MouseEvent| {
            let id = quiz.id.clone().unwrap_or_default();
            let next = quiz.active != Some(false);
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                match interop::update_fields(
                    &format!("quizzes/{id}"),
                    serde_json::json!({ "active": next }),
                )
                .await
                {
                    Ok(()) => toasts2.success(if next {
                        "تم تفعيل الاختبار."
                    } else {
                        "تم تعطيل الاختبار."
                    }),
                    Err(e) => toasts2.error(format!("تعذّر تحديث حالة الاختبار: {}", e.arabic())),
                }
            });
        }
    };
    let ask_delete = {
        let quiz = quiz.clone();
        move |_: leptos::ev::MouseEvent| {
            pending_del.set(Some(quiz.clone()));
            confirm_open.set(true);
        }
    };

    // Navigation actions.
    let go_take = {
        let router = router.clone();
        let id = quiz_id.clone();
        move |_: leptos::ev::MouseEvent| router.navigate(&format!("/quizzes/{id}"))
    };
    let go_results = {
        let router = router.clone();
        let id = quiz_id.clone();
        move |_: leptos::ev::MouseEvent| router.navigate(&format!("/quizzes/{id}/results"))
    };
    let go_edit = {
        let router = router.clone();
        let id = quiz_id.clone();
        move |_: leptos::ev::MouseEvent| router.navigate(&format!("/quizzes/create?edit={id}"))
    };

    view! {
        <div class="dd-card reveal quiz-card qm-card" style=format!(
            "animation-delay: {}ms; --subject-color: {}",
            (index.min(9)) * 40,
            groups
                .find(quiz.group_id.as_deref().unwrap_or("all"))
                .map(|g| g.color.clone().unwrap_or_default())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "#8B5CF6".into()),
        )>
            <div class="quiz-head">
                <span class="quiz-subject-icon">{icon}</span>
                <div class="quiz-info">
                    <div class="quiz-chips">
                        <Badge tone=BadgeTone::Neutral dot=false>{label}</Badge>
                        <Badge tone=status.tone() dot=false>{status.label()}</Badge>
                    </div>
                    <span class="quiz-title">{quiz_title.clone()}</span>
                    {quiz.description.clone().filter(|d| !d.is_empty()).map(|d| {
                        view! { <span class="quiz-desc">{d}</span> }
                    })}
                    <div class="quiz-chips">
                        <Badge tone=BadgeTone::Info dot=false>{format!("{questions} أسئلة")}</Badge>
                        <Badge tone=BadgeTone::Warning dot=false>{format!("{total_points} نقطة")}</Badge>
                        {quiz.time_limit_minutes.filter(|m| *m > 0).map(|m| {
                            view! { <Badge tone=BadgeTone::Neutral dot=false>{format!("{m} دقيقة")}</Badge> }
                        })}
                        <Badge tone=BadgeTone::Success dot=false>
                            {format!("نجاح {}%", quiz.passing_percentage.unwrap_or(60))}
                        </Badge>
                    </div>
                    {(quiz.start_date.is_some() || quiz.end_date.is_some()).then(|| {
                        view! {
                            <div class="qm-dates">
                                {quiz.start_date.as_deref().filter(|s| !s.is_empty()).map(|s| {
                                    view! { <span>{format!("من {}", date_ar(s))}</span> }
                                })}
                                {quiz.end_date.as_deref().filter(|s| !s.is_empty()).map(|s| {
                                    view! { <span>{format!("حتى {}", date_ar(s))}</span> }
                                })}
                            </div>
                        }
                    })}
                    {is_staff.then(|| {
                        let name = match quiz.group_id.as_deref() {
                            Some("all") | None => "عام لكل الخوارس".to_string(),
                            Some(gid) => groups
                                .find(gid)
                                .and_then(|g| g.name.clone())
                                .filter(|n| !n.is_empty())
                                .unwrap_or_else(|| gid.to_string()),
                        };
                        view! { <span class="qm-group">"الخورس: " {name}</span> }
                    })}
                    {my_sub.map(|sub| view! { <MySubmissionChip sub=sub/> })}
                </div>
            </div>
            // actions row
            <div class="quiz-status">
                {if is_deacon {
                    deacon_actions(can_take, can_view, go_take, go_results).into_any()
                } else if is_staff {
                    staff_actions(go_results, go_edit, toggle, ask_delete, &quiz).into_any()
                } else {
                    view! { <span class="qm-group">{status.label()}</span> }.into_any()
                }}
            </div>
        </div>
    }
    .into_any()
}

/// The deacon card actions (ابدأ الاختبار / عرض النتائج).
fn deacon_actions(
    can_take: bool,
    can_view: bool,
    go_take: impl Fn(leptos::ev::MouseEvent) + 'static,
    go_results: impl Fn(leptos::ev::MouseEvent) + 'static,
) -> impl IntoView {
    view! {
        <div class="qm-actions">
            {can_take.then(|| view! {
                <Button variant=ButtonVariant::Primary on_click=Box::new(go_take)>
                    <Icon name=IconName::Play size=14/>
                    "ابدأ الاختبار"
                </Button>
            })}
            {can_view.then(|| view! {
                <Button variant=ButtonVariant::Soft on_click=Box::new(go_results)>
                    <Icon name=IconName::Eye size=14/>
                    "عرض النتائج"
                </Button>
            })}
        </div>
    }
    .into_any()
}

/// The staff card actions (النتائج / تعديل / تعطيل⇄تفعيل / حذف).
fn staff_actions(
    go_results: impl Fn(leptos::ev::MouseEvent) + 'static,
    go_edit: impl Fn(leptos::ev::MouseEvent) + 'static,
    toggle: impl Fn(leptos::ev::MouseEvent) + 'static,
    ask_delete: impl Fn(leptos::ev::MouseEvent) + 'static,
    quiz: &Quiz,
) -> impl IntoView {
    let active = quiz.active != Some(false);
    view! {
        <div class="qm-actions">
            <Button variant=ButtonVariant::Soft on_click=Box::new(go_results)>
                <Icon name=IconName::Eye size=14/>
                "النتائج"
            </Button>
            <Button variant=ButtonVariant::Soft on_click=Box::new(go_edit)>
                <Icon name=IconName::Pencil size=14/>
                "تعديل"
            </Button>
            <Button variant=ButtonVariant::Ghost on_click=Box::new(toggle)>
                {if active { "تعطيل" } else { "تفعيل" }}
            </Button>
            <Button variant=ButtonVariant::Danger on_click=Box::new(ask_delete)>
                <Icon name=IconName::Trash2 size=14/>
            </Button>
        </div>
    }
    .into_any()
}

/// The deacon's own-submission chip (اجتزت بنسبة X% / لم تجتز (X%)).
#[component]
fn MySubmissionChip(sub: QuizSubmission) -> impl IntoView {
    let passed = sub.passed == Some(true);
    let pct = sub.percentage.unwrap_or(0);
    view! {
        <span class=format!("badge {}", if passed { "badge-success" } else { "badge-danger" })>
            {if passed {
                format!("اجتزت بنسبة {pct}%")
            } else {
                format!("لم تجتز ({pct}%)")
            }}
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiz(group: &str, subject: &str, title: &str, created: &str, end: Option<&str>) -> Quiz {
        serde_json::from_value(serde_json::json!({
            "groupId": group,
            "subject": subject,
            "title": title,
            "createdAt": created,
            "endDate": end,
        }))
        .unwrap()
    }

    #[test]
    fn filter_pipeline_matches_live() {
        // A pure stand-in for the JS date parser: "YYYY-MM-DD…" → numeric
        // key (order-preserving — enough for sort semantics).
        let parse = |s: Option<&str>| {
            s.and_then(|x| x.get(..10))
                .map(|d| d.replace('-', "").parse::<f64>().unwrap_or(0.0))
        };
        let quizzes = vec![
            quiz("all", "hymns", "أ", "2026-01-02", None),
            quiz(
                "chorus_11",
                "bible",
                "ب",
                "2026-01-03",
                Some("2026-02-01T00:00"),
            ),
            quiz(
                "chorus_12",
                "hymns",
                "ج",
                "2026-01-01",
                Some("2026-01-05T00:00"),
            ),
        ];
        // Khorus filter: specific group sees own + 'all'.
        let out = filtered_with(&quizzes, "chorus_11", "all", "", 0, parse);
        assert_eq!(out.len(), 2);
        // Subject filter.
        let out = filtered_with(&quizzes, "all", "hymns", "", 0, parse);
        assert_eq!(out.len(), 2);
        // Search over title+description.
        let out = filtered_with(&quizzes, "all", "all", "ب", 0, parse);
        assert_eq!(out.len(), 1);
        // Sort قرب الانتهاء: with-ends first (earliest first), no-ends last.
        let out = filtered_with(&quizzes, "all", "all", "", 1, parse);
        assert_eq!(out.len(), 3);
        assert!(out[0].end_date.is_some());
        assert!(out[2].end_date.is_none());
        // Sort الأحدث أولاً.
        let out = filtered_with(&quizzes, "all", "all", "", 0, parse);
        assert_eq!(
            out[0].created_at.as_deref(),
            Some("2026-01-03"),
            "createdDesc re-sort"
        );
    }

    #[test]
    fn subject_key_serde_string() {
        assert_eq!(subject_key(StudySubject::Coptic), "coptic");
        assert_eq!(subject_key(StudySubject::Spiritual), "spiritual");
    }
}
