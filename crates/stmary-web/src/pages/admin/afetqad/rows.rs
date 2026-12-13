//! Weekly-tab caller/task rows + the notes editor (split from `weekly.rs`,
//! plan §7 `/admin/afetqad`): one caller card with its 3 assigned targets
//! (call-done toggle, call notes, reward award/revert) and the call-notes
//! mini editor.

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::user::User;

use super::acts::afq_points;
use super::state::AfqState;
use super::weekly::TaskView;
use crate::store::group::GroupStore;
use crate::ui::icon::{Icon, IconName};

/// A per-assignment action callback prop (toggle/award/revert).
pub(crate) type TaskFn = Arc<dyn Fn(AfetqadAssignment) + Send + Sync>;

/// One caller card: identity header + the assigned target list.
// Prop-bag component (weekly controller wires every per-task handler).
#[allow(clippy::too_many_arguments)]
#[component]
pub(crate) fn CallerCard(
    caller: User,
    tasks: Vec<TaskView>,
    state: AfqState,
    groups: GroupStore,
    toggle: TaskFn,
    award: TaskFn,
    revert: TaskFn,
    notes_open: RwSignal<Option<String>>,
    notes_value: RwSignal<String>,
) -> impl IntoView {
    let is_absent = state
        .absent_ids
        .get()
        .contains(&caller.id.clone().unwrap_or_default());
    let done = tasks
        .iter()
        .filter(|t| t.assignment.status.as_deref() == Some("completed"))
        .count();
    let total = tasks.len();
    let has_photo = !caller.photo_url.clone().unwrap_or_default().is_empty();
    let caller_name = caller.full_name.clone().unwrap_or_default();
    let caller_phone = caller
        .own_phone
        .clone()
        .or(caller.parent_phone.clone())
        .unwrap_or_default();
    view! {
        <div class=format!("dd-card reveal afq-caller {}", if is_absent { "absent" } else { "" })>
            <div class="afq-caller-head">
                <div class="afq-caller-id">
                    {if has_photo {
                        view! { <img class="afq-avatar" src=caller.photo_url.clone().unwrap_or_default() alt=""/> }.into_any()
                    } else {
                        let initial = caller_name.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "ش".into());
                        view! { <span class="afq-avatar initials">{initial}</span> }.into_any()
                    }}
                    <div>
                        <div class="afq-caller-name-row">
                            <span class="afq-caller-name">{caller_name}</span>
                            {is_absent.then(|| view! { <span class="afq-badge rose">"غائب"</span> })}
                        </div>
                        {(!caller_phone.is_empty()).then(|| view! {
                            <span class="afq-phone ltr-token" dir="ltr">{caller_phone}</span>
                        })}
                    </div>
                </div>
                <span class=format!("afq-tasks-count {}", if done == total && total > 0 { "ok" } else { "wip" })>
                    {format!("{done} / {total} اتصالات")}
                </span>
            </div>
            <p class="afq-tasks-title">"الشمامسة المطلوب الافتقاد والاتصال بهم:"</p>
            {if tasks.is_empty() {
                view! { <p class="afq-no-tasks">"لم يتم التوزيع لهذا الشماس بعد"</p> }.into_any()
            } else {
                tasks.into_iter().enumerate().map(|(i, tv)| {
                    view! {
                        <TaskRow idx=i tv=tv groups=groups toggle=toggle.clone()
                            award=award.clone() revert=revert.clone()
                            notes_open=notes_open notes_value=notes_value/>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}

/// One assigned target row: name + phone link, call-done toggle, the reward
/// award/revert buttons and the notes button.
// Prop-bag component (per-row handler clones from the controller).
#[allow(clippy::too_many_arguments)]
#[component]
pub(crate) fn TaskRow(
    idx: usize,
    tv: TaskView,
    groups: GroupStore,
    toggle: TaskFn,
    award: TaskFn,
    revert: TaskFn,
    notes_open: RwSignal<Option<String>>,
    notes_value: RwSignal<String>,
) -> impl IntoView {
    let a = tv.assignment;
    let completed = a.status.as_deref() == Some("completed");
    let priority = a.priority.unwrap_or(false);
    let awarded = a.points_awarded.unwrap_or(false);
    let points = a.awarded_points.unwrap_or(0);
    let target_name = tv.target_name;
    let target_phone = tv.target_phone;
    let a_toggle = a.clone();
    let a_award = a.clone();
    let a_revert = a.clone();
    let a_notes = a.clone();
    let notes_saved = a.call_notes.clone().unwrap_or_default();
    let asg_id = a.id.clone().unwrap_or_default();
    view! {
        <div class=format!("afq-task {}", if completed { "done" } else { "" })>
            <div class="afq-task-main">
                <span class="afq-task-idx">{idx + 1}</span>
                <div>
                    <div class="afq-task-name-row">
                        <span class="afq-task-name">{target_name}</span>
                        {priority.then(|| view! { <span class="afq-badge rose">"غائب"</span> })}
                    </div>
                    {(!target_phone.is_empty()).then(|| view! {
                        <a class="afq-phone ltr-token" dir="ltr"
                            href=format!("tel:{target_phone}")>
                            {format!("📞 {target_phone}")}
                        </a>
                    })}
                    {(!notes_saved.is_empty()).then(|| view! {
                        <p class="afq-note">{format!("ملاحظة: {notes_saved}")}</p>
                    })}
                </div>
            </div>
            <div class="afq-task-actions">
                {completed.then(|| view! {
                    <span class=format!("afq-award {}", if awarded { "ok" } else { "wip" })>
                        {if awarded {
                            format!("🎉 حضر وأضيفت {points} نقطة")
                        } else {
                            "⏳ بانتظار حضور القداس".into()
                        }}
                    </span>
                })}
                {completed.then(move || {
                    if awarded {
                        view! {
                            <button type="button" class="btn btn-soft afq-mini"
                                on:click=move |_| revert(a_revert.clone())>
                                "إلغاء المكافأة"
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button type="button" class="btn btn-primary afq-mini"
                                on:click=move |_| award(a_award.clone())>
                                {format!("منح +{} نقطة", afq_points(&groups))}
                            </button>
                        }.into_any()
                    }
                })}
                <button type="button"
                    class=if completed { "btn btn-gold afq-mini" } else { "btn btn-soft afq-mini" }
                    on:click=move |_| toggle(a_toggle.clone())>
                    {if completed { "تم الاتصال ✓" } else { "تعيين كمنجز" }}
                </button>
                <button type="button" class="btn btn-soft afq-mini afq-note-btn"
                    on:click=move |_| {
                        notes_value.set(a_notes.call_notes.clone().unwrap_or_default());
                        notes_open.set(Some(asg_id.clone()));
                    }>
                    "ملاحظة"
                </button>
            </div>
        </div>
    }
}

/// The call-notes mini editor (opens when one row's «ملاحظة» is pressed).
#[component]
pub(crate) fn NotesEditor(
    save: Arc<dyn Fn() + Send + Sync>,
    notes_open: RwSignal<Option<String>>,
    notes_value: RwSignal<String>,
) -> impl IntoView {
    view! {
        <div class="dd-card afq-notes-card">
            <h3 class="adm-section-title">
                <Icon name=IconName::Clipboard size=14/>
                "ملاحظات الاتصال"
            </h3>
            <textarea class="input" rows="3" placeholder="ما تم في المكالمة…"
                prop:value=move || notes_value.get()
                on:input=move |ev| notes_value.set(event_target_value(&ev))/>
            <div class="afq-notes-actions">
                <button type="button" class="btn btn-primary"
                    on:click=move |_| save()>
                    "حفظ الملاحظة"
                </button>
                <button type="button" class="btn btn-soft"
                    on:click=move |_| {
                        notes_open.set(None);
                        notes_value.set(String::new());
                    }>
                    "إغلاق"
                </button>
            </div>
        </div>
    }
}
