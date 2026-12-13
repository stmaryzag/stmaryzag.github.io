//! `/quizzes/create` (+ the live edit deep-link `?edit=<id>`) — QuizBuilder
//! parity (plan §7): the quiz settings form (group/subject, window dates,
//! timeLimit/passing/pointsReward, the four toggles) + the 5-type question
//! editor cards. Create = `addDoc` with the auto `totalPoints`, `active:true`
//! and `createdBy/Name/At`; edit = load + base-field `updateDoc` +
//! `updatedAt`. Question model in `questions.rs`, card in `editor.rs`, the
//! settings card in `settings.rs`.

mod editor;
mod questions;
mod settings;

use leptos::prelude::*;

use stmary_core::model::study::StudySubject;

use crate::interop;
use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::icon::{Icon, IconName};

use questions::{QDraft, QKind, QSignals};
use settings::subject_key;

// ---------------------------------------------------------------------------
// The live builder defaults (QuizBuilder state init).
// ---------------------------------------------------------------------------

const DEFAULT_TIME_LIMIT: i64 = 15;
const DEFAULT_PASSING: i64 = 60;
const DEFAULT_REWARD: i64 = 50;

/// All builder state in one Copy bundle (signals are Copy).
#[derive(Clone, Copy)]
struct BuilderState {
    title: RwSignal<String>,
    description: RwSignal<String>,
    instructions: RwSignal<String>,
    group: RwSignal<String>,
    subject: RwSignal<String>,
    start: RwSignal<String>,
    end: RwSignal<String>,
    time_limit: RwSignal<i64>,
    passing: RwSignal<i64>,
    reward: RwSignal<i64>,
    shuffle: RwSignal<bool>,
    show_results: RwSignal<bool>,
    show_correct: RwSignal<bool>,
    allow_retake: RwSignal<bool>,
    list: RwSignal<Vec<QSignals>>,
    edit_id: RwSignal<String>,
    busy: RwSignal<bool>,
    loaded: RwSignal<bool>,
}

impl BuilderState {
    fn new() -> Self {
        BuilderState {
            title: RwSignal::new(String::new()),
            description: RwSignal::new(String::new()),
            instructions: RwSignal::new(String::new()),
            group: RwSignal::new("all".into()),
            subject: RwSignal::new("hymns".into()),
            start: RwSignal::new(String::new()),
            end: RwSignal::new(String::new()),
            time_limit: RwSignal::new(DEFAULT_TIME_LIMIT),
            passing: RwSignal::new(DEFAULT_PASSING),
            reward: RwSignal::new(DEFAULT_REWARD),
            shuffle: RwSignal::new(true),
            show_results: RwSignal::new(true),
            show_correct: RwSignal::new(true),
            allow_retake: RwSignal::new(false),
            list: RwSignal::new(vec![QSignals::from(&QDraft::blank(QKind::Single))]),
            edit_id: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
            loaded: RwSignal::new(false),
        }
    }

    /// Snapshot of the question drafts (validation/save).
    fn drafts(&self) -> Vec<QDraft> {
        self.list
            .get_untracked()
            .iter()
            .map(|q| q.draft())
            .collect()
    }
}

// ---------------------------------------------------------------------------
// The save write path (create addDoc / edit updateDoc — live field set).
// ---------------------------------------------------------------------------

async fn save_quiz(
    st: BuilderState,
    auth: AuthStore,
    toasts: Toasts,
    router: RouterCtx,
    confetti: RwSignal<bool>,
) {
    if st.busy.get_untracked() {
        return;
    }
    let drafts = st.drafts();
    let title = st.title.get_untracked().trim().to_string();
    if let Err(msg) = questions::validate(&drafts, &title) {
        toasts.error(msg);
        return;
    }
    let user = auth.user.get_untracked();
    let creator_id = user
        .as_ref()
        .and_then(|u| u.id.clone())
        .unwrap_or_else(|| "unknown".into());
    let creator_name = user
        .and_then(|u| {
            u.full_name
                .clone()
                .filter(|n| !n.is_empty())
                .or_else(|| u.username.clone())
        })
        .unwrap_or_else(|| "الخادم المسؤول".into());
    let total = questions::total_points(&drafts);
    let subject = st.subject.get_untracked();
    let mut doc = serde_json::json!({
        "title": title,
        "description": st.description.get_untracked().trim(),
        "instructions": st.instructions.get_untracked().trim(),
        "groupId": st.group.get_untracked(),
        "subject": subject,
        "startDate": st.start.get_untracked().trim(),
        "endDate": st.end.get_untracked().trim(),
        "timeLimitMinutes": st.time_limit.get_untracked(),
        "passingPercentage": st.passing.get_untracked(),
        "pointsReward": st.reward.get_untracked(),
        "shuffleQuestions": st.shuffle.get_untracked(),
        "showResultsImmediately": st.show_results.get_untracked(),
        "showCorrectAnswers": st.show_correct.get_untracked(),
        "allowRetake": st.allow_retake.get_untracked(),
        "questions": drafts.iter().map(|d| d.to_value()).collect::<Vec<_>>(),
        "totalPoints": total,
        "active": true,
    });
    let edit_id = st.edit_id.get_untracked();
    st.busy.set(true);
    let result = if edit_id.is_empty() {
        if let Some(map) = doc.as_object_mut() {
            map.insert("createdBy".into(), serde_json::json!(creator_id));
            map.insert("createdByName".into(), serde_json::json!(creator_name));
            map.insert("createdAt".into(), serde_json::json!(interop::now_iso()));
        }
        interop::add_doc("quizzes", doc).await.map(|_| ())
    } else {
        if let Some(map) = doc.as_object_mut() {
            map.insert("updatedAt".into(), serde_json::json!(interop::now_iso()));
        }
        interop::update_fields(&format!("quizzes/{edit_id}"), doc).await
    };
    match result {
        Ok(()) => {
            toasts.success(if edit_id.is_empty() {
                "تم إنشاء الاختبار ونشره للشمامسة بنجاح ✨"
            } else {
                "تم حفظ تعديلات الاختبار بنجاح ✨"
            });
            if edit_id.is_empty() {
                confetti.set(true); // live fireConfetti(30) on create
            }
            let router2 = router.clone();
            gloo_timers::callback::Timeout::new(900, move || router2.navigate("/quizzes")).forget();
        }
        Err(e) => toasts.error(format!("حدث خطأ أثناء حفظ الاختبار: {}", e.arabic())),
    }
    st.busy.set(false);
}

/// Loads the edited quiz into the form (edit deep-link).
async fn load_for_edit(st: BuilderState, edit_id: String, toasts: Toasts) {
    match interop::get_doc(&format!("quizzes/{edit_id}")).await {
        Ok(Some(entry)) => {
            let mut data = entry.data.clone();
            if let Some(map) = data.as_object_mut() {
                map.insert("id".into(), serde_json::json!(entry.id));
            }
            if let Ok(quiz) = serde_json::from_value::<stmary_core::model::quiz::Quiz>(data) {
                st.title.set(quiz.title.clone().unwrap_or_default());
                st.description
                    .set(quiz.description.clone().unwrap_or_default());
                st.instructions
                    .set(quiz.instructions.clone().unwrap_or_default());
                st.group
                    .set(quiz.group_id.clone().unwrap_or_else(|| "all".into()));
                st.subject
                    .set(subject_key(quiz.subject.unwrap_or(StudySubject::Hymns)));
                st.start.set(quiz.start_date.clone().unwrap_or_default());
                st.end.set(quiz.end_date.clone().unwrap_or_default());
                st.time_limit
                    .set(quiz.time_limit_minutes.unwrap_or(DEFAULT_TIME_LIMIT));
                st.passing
                    .set(quiz.passing_percentage.unwrap_or(DEFAULT_PASSING));
                st.reward.set(quiz.points_reward.unwrap_or(DEFAULT_REWARD));
                st.shuffle.set(quiz.shuffle_questions != Some(false));
                st.show_results
                    .set(quiz.show_results_immediately != Some(false));
                st.show_correct
                    .set(quiz.show_correct_answers != Some(false));
                st.allow_retake.set(quiz.allow_retake == Some(true));
                st.list.set(
                    quiz.questions
                        .unwrap_or_default()
                        .iter()
                        .map(|q| QSignals::from(&QDraft::from_question(q)))
                        .collect(),
                );
            }
        }
        Ok(None) => toasts.error("هذا الاختبار غير موجود أو تم حذفه."),
        Err(e) => toasts.error(format!("تعذّر تحميل الاختبار: {}", e.arabic())),
    }
    st.loaded.set(true);
}

#[component]
pub fn QuizBuilderPage(edit: Option<String>) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let router: RouterCtx = expect_context();
    let st = BuilderState::new();
    let confetti: RwSignal<bool> = RwSignal::new(false);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);

    // Edit deep-link: load once on mount.
    if let Some(id) = edit.clone() {
        st.edit_id.set(id.clone());
        let st2 = st;
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            load_for_edit(st2, id, toasts2).await;
        });
    } else {
        st.loaded.set(true);
    }

    // Structural question ops (add/remove/move — the only outer-list writes).
    let add_question = move |kind: QKind| {
        st.list
            .update(|l| l.push(QSignals::from(&QDraft::blank(kind))));
    };
    let remove_question = move |idx: usize| {
        st.list.update(|l| {
            if l.len() > 1 {
                l.remove(idx);
            } else {
                toasts.error("يجب أن يحتوي الاختبار على سؤال واحد على الأقل");
            }
        });
    };
    let move_question = move |(idx, dir): (usize, i32)| {
        st.list.update(|l| {
            let target = idx as i32 + dir;
            if target >= 0 && (target as usize) < l.len() {
                l.swap(idx, target as usize);
            }
        });
    };

    // Save (the button asks for confirmation first — live submit).
    let router_save = router.clone();
    let do_save = move || {
        let st2 = st;
        let auth2 = auth;
        let toasts2 = toasts;
        let router2 = router_save.clone();
        let conf2 = confetti;
        leptos::task::spawn_local(async move {
            save_quiz(st2, auth2, toasts2, router2, conf2).await;
        });
    };
    let on_confirm_save: ConfirmFn = std::sync::Arc::new(move |_| {
        do_save();
    });
    let ask_save = move |_: leptos::ev::SubmitEvent| {
        confirm_open.set(true);
    };

    view! {
        <form class="dd-page qb-page" on:submit=ask_save>
            // header
            <div class="dd-card reveal qm-header">
                <span class="quiz-subject-icon gold"><Icon name=IconName::Clipboard/></span>
                <div>
                    <h1 class="adm-title">
                        {move || if st.edit_id.get().is_empty() { "إنشاء اختبار جديد" } else { "تعديل الاختبار" }}
                    </h1>
                    <p class="adm-sub">"اختبارات تفاعلية بالألحان والطقس والكتاب المقدس مع مؤقت ومكافآت"</p>
                </div>
            </div>

            // settings card
            <settings::SettingsCard st=st groups=groups/>

            // questions
            <div class="dd-card reveal qb-questions">
                <div class="qb-q-head">
                    <h2 class="qb-section">"الأسئلة"</h2>
                    <span class="badge badge-warning">
                        {move || format!("{} درجة", st.list.get().iter().map(|q| q.points.get()).sum::<i64>())}
                    </span>
                </div>
                <div class="qb-add-row">
                    {QKind::ALL.iter().map(|k| {
                        let (label, _, hint) = k.meta();
                        view! {
                            <button type="button" class="qb-add-btn" title=hint
                                on:click=move |_| add_question(*k)>
                                {format!("+ {label}")}
                            </button>
                        }
                    }).collect_view()}
                </div>
                {move || {
                    st.list.get().into_iter().enumerate().map(|(i, qs)| {
                        view! {
                            <editor::QuestionCard qs=qs index=i
                                remove=Box::new(move || remove_question(i))
                                move_up=Box::new(move || move_question((i, -1)))
                                move_down=Box::new(move || move_question((i, 1)))
                                toasts=toasts/>
                        }
                    }).collect_view()
                }}
            </div>

            // save bar
            <div class="qb-save-bar">
                <Button variant=ButtonVariant::Ghost
                    on_click=Box::new({
                        let router2 = router.clone();
                        move |_: leptos::ev::MouseEvent| router2.navigate("/quizzes")
                    })>
                    "إلغاء"
                </Button>
                <button type="submit" class="btn btn-primary" disabled=move || st.busy.get()>
                    <Icon name=IconName::Check size=14/>
                    {move || if st.edit_id.get().is_empty() { "نشر الاختبار" } else { "حفظ التعديلات" }}
                </button>
            </div>
            <crate::ui::confetti::Confetti show=confetti count=30 seed=19/>
            <ConfirmDialog open=confirm_open
                message="هل تريد نشر الاختبار للشمامسة بهذه الإعدادات؟"
                on_confirm=on_confirm_save/>
        </form>
    }
    .into_any()
}
