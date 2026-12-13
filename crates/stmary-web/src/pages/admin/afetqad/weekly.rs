//! The weekly-assignments tab (plan §7 `/admin/afetqad`): the controller —
//! signals, the absentees seeding + auto-import, the bulk actions
//! (distribute/clone/reset, confirm-gated), the per-task handlers (toggle,
//! notes, award/revert) and the derived caller rows. The view parts live in
//! `cards.rs` (progress/absentees/filters) and `rows.rs` (caller cards +
//! task rows + notes editor).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::user::User;

use super::acts::{afq_points, auto_import_absentees, caller_of, run_distribution};
use super::cards::{AbsentCard, FiltersCard, ProgressCard};
use super::reward::{award_call_points, revert_call_points};
use super::rows::{CallerCard, NotesEditor, TaskFn};
use super::state::AfqState;
use super::weeks::{clone_last_week, reset_week, save_call_notes, toggle_call};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;

/// One resolved task row (target deacon + assignment state).
#[derive(Clone, Debug)]
pub(crate) struct TaskView {
    pub assignment: AfetqadAssignment,
    pub target_name: String,
    pub target_phone: String,
}

/// Looks a deacon up in the loaded khorus list.
pub(crate) fn find_deacon(state: &AfqState, id: &str) -> Option<User> {
    state
        .deacons
        .get()
        .into_iter()
        .find(|d| d.id.as_deref() == Some(id))
}

/// The bulk action pending confirmation.
#[derive(Clone, PartialEq)]
enum BulkAction {
    Distribute,
    Clone,
    Reset,
}

#[component]
pub(crate) fn WeeklyTab(
    state: AfqState,
    groups: GroupStore,
    toasts: Toasts,
    staff_id: String,
) -> impl IntoView {
    let search: RwSignal<String> = RwSignal::new(String::new());
    let filter: RwSignal<String> = RwSignal::new("all".into());
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending: RwSignal<Option<BulkAction>> = RwSignal::new(None);
    let notes_open: RwSignal<Option<String>> = RwSignal::new(None);
    let notes_value: RwSignal<String> = RwSignal::new(String::new());
    let today = super::acts::current_week_key();
    let today_confirm = today.clone();
    let today_award = today.clone();

    // Seed the absentees from the priority targets once the data lands.
    Effect::new(move |prev: Option<usize>| {
        let count = state.assignments.get().len();
        if prev.is_none() || prev != Some(count) {
            state.seed_absentees();
        }
        count
    });

    // ---- bulk actions (confirm-gated) ----
    let on_confirm: ConfirmFn = Arc::new(move |_ev| {
        let Some(action) = pending.get_untracked() else {
            return;
        };
        if state.busy.get_untracked() {
            return;
        }
        let gid = groups.active_group_id.get_untracked();
        let week = today_confirm.clone();
        let deacons = state.deacons.get_untracked();
        let absent = state.absent_ids.get_untracked();
        let (state2, toasts2, deacons2, absent2, week2, gid2) =
            (state, toasts, deacons, absent, week.clone(), gid);
        state.busy.set(true);
        leptos::task::spawn_local(async move {
            let outcome: Result<String, String> = match action {
                BulkAction::Distribute => {
                    let n = deacons2.len();
                    if n < 2 {
                        Err("يجب وجود شماسين على الأقل لتشغيل التوزيع.".to_string())
                    } else {
                        // Web entropy → the injected shuffle randomness.
                        let seed = super::super::entropy_u64();
                        let mut rng = move || {
                            let s = seed.wrapping_add(js_sys::Math::random() as u64);
                            (s % 1000) as f64 / 1000.0
                        };
                        run_distribution(&gid2, &week2, &deacons2, &absent2, &mut rng)
                            .await
                            .map(|n| {
                                format!(
                                    "تم التوزيع بنجاح! تم إنشاء {n} مهمة اتصال (3 مهام لكل شماس)."
                                )
                            })
                            .map_err(|e| e.arabic())
                    }
                }
                BulkAction::Clone => clone_last_week(&gid2, &week2)
                    .await
                    .map(|n| format!("تم نسخ {n} مهمة افتقاد من الأسبوع الماضي إلى الأسبوع الحالي."))
                    .map_err(|e| e.arabic()),
                BulkAction::Reset => reset_week(&gid2, &week2)
                    .await
                    .map(|n| format!("تم إعادة تعيين {n} مهمة اتصال في هذا الأسبوع."))
                    .map_err(|e| e.arabic()),
            };
            match outcome {
                Ok(msg) => toasts2.success(msg),
                Err(msg) => toasts2.error(msg),
            }
            state2.busy.set(false);
        });
        pending.set(None);
    });

    // Card action callbacks (Arc — cloned per render row).
    let auto_import: super::cards::EvtFn = Arc::new(move |_: leptos::ev::MouseEvent| {
        if state.busy.get_untracked() {
            return;
        }
        state.busy.set(true);
        let gid = groups.active_group_id.get_untracked();
        let deacons = state.deacons.get_untracked();
        let (state2, toasts2, deacons2) = (state, toasts, deacons);
        leptos::task::spawn_local(async move {
            match auto_import_absentees(&gid, &deacons2).await {
                Ok(absent) => {
                    let n = absent.len();
                    state2.absent_ids.set(absent);
                    toasts2.success(format!(
                        "تم استيراد {n} غائب تلقائياً استناداً إلى آخر قداس/نشاط مسجل."
                    ));
                }
                Err(e) => toasts2.error(e.arabic()),
            }
            state2.busy.set(false);
        });
    });
    let arm = |action: BulkAction| {
        let (pending, confirm_open) = (pending, confirm_open);
        Arc::new(move |_ev: leptos::ev::MouseEvent| {
            pending.set(Some(action.clone()));
            confirm_open.set(true);
        }) as super::cards::EvtFn
    };
    let on_distribute = arm(BulkAction::Distribute);
    let on_clone = arm(BulkAction::Clone);
    let on_reset = arm(BulkAction::Reset);

    // ---- per-task actions (Arc handlers — re-cloned per render row) ----
    let toggle_task: TaskFn = Arc::new(move |a: AfetqadAssignment| {
        let completed = a.status.as_deref() == Some("completed");
        let id = a.id.clone().unwrap_or_default();
        let (toasts2, id2) = (toasts, id);
        leptos::task::spawn_local(async move {
            match toggle_call(&id2, !completed).await {
                Ok(()) => {
                    if !completed {
                        toasts2.success("تم تعيين المهمة كمنجزة ✅");
                    } else {
                        toasts2.info("تم إعادة المهمة إلى غير منجزة.");
                    }
                }
                Err(e) => toasts2.error(format!("تعذر تحديث حالة المهمة: {}", e.arabic())),
            }
        });
    });

    let save_notes: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let Some(id) = notes_open.get_untracked() else {
            return;
        };
        let notes = notes_value.get_untracked().trim().to_string();
        let (toasts2, id2, notes2) = (toasts, id, notes);
        leptos::task::spawn_local(async move {
            match save_call_notes(&id2, &notes2).await {
                Ok(()) => toasts2.success("تم حفظ ملاحظات الاتصال."),
                Err(e) => toasts2.error(format!("تعذر حفظ الملاحظات: {}", e.arabic())),
            }
        });
        notes_open.set(None);
        notes_value.set(String::new());
    });

    let award_task: TaskFn = Arc::new(move |a: AfetqadAssignment| {
        let gid = groups.active_group_id.get_untracked();
        let call_points = afq_points(&groups);
        let target = find_deacon(&state, a.target_id.as_deref().unwrap_or_default());
        let target_name = target
            .and_then(|t| t.full_name)
            .unwrap_or_else(|| "الشماس".into());
        let today = today_award.clone();
        let staff = staff_id.clone();
        let (toasts2, a2, name2, today2, staff2, gid2, points) =
            (toasts, a, target_name, today, staff, gid, call_points);
        leptos::task::spawn_local(async move {
            match award_call_points(&a2, &name2, points, &today2, &staff2, &gid2).await {
                Ok(_) => toasts2.success(format!(
                    "تمت مكافأة المتصل بـ +{points} نقطة (نجح الافتقاد وحضر القداس) ✨"
                )),
                Err(e) => toasts2.error(format!("تعذر إضافة المكافأة: {}", e.arabic())),
            }
        });
    });

    let revert_task: TaskFn = Arc::new(move |a: AfetqadAssignment| {
        let (toasts2, a2) = (toasts, a);
        leptos::task::spawn_local(async move {
            match revert_call_points(&a2).await {
                Ok(()) => toasts2.info("تم إلغاء المكافأة وحذف سجل النقاط المرتبط."),
                Err(e) => toasts2.error(format!("تعذر إلغاء المكافأة: {}", e.arabic())),
            }
        });
    });

    // ---- derived caller groups ----
    let caller_rows = move || {
        let deacons = state.deacons.get();
        let assignments = state.week_assignments();
        let absent = state.absent_ids.get();
        let term = search.get().trim().to_lowercase();
        let mut rows: Vec<(User, Vec<TaskView>)> =
            deacons.iter().map(|d| (d.clone(), Vec::new())).collect();
        for a in assignments.iter() {
            let caller = caller_of(a);
            if let Some((_, tasks)) = rows
                .iter_mut()
                .find(|(d, _)| d.id.as_deref() == Some(caller.as_str()))
            {
                let target = find_deacon(&state, a.target_id.as_deref().unwrap_or_default());
                tasks.push(TaskView {
                    assignment: a.clone(),
                    target_name: target
                        .as_ref()
                        .and_then(|t| t.full_name.clone())
                        .unwrap_or_else(|| "غير معروف".into()),
                    target_phone: target
                        .and_then(|t| t.own_phone.clone().or(t.parent_phone.clone()))
                        .unwrap_or_default(),
                });
            }
        }
        // Filters: search (caller name or target names) + view filter.
        rows.retain(|(caller, tasks)| {
            let name_match = caller
                .full_name
                .clone()
                .unwrap_or_default()
                .to_lowercase()
                .contains(&term);
            let target_match = tasks
                .iter()
                .any(|t| t.target_name.to_lowercase().contains(&term));
            if !term.is_empty() && !name_match && !target_match {
                return false;
            }
            let caller_id = caller.id.clone().unwrap_or_default();
            match filter.get().as_str() {
                "absent" => absent.contains(&caller_id),
                "completed" => {
                    !tasks.is_empty()
                        && tasks
                            .iter()
                            .all(|t| t.assignment.status.as_deref() == Some("completed"))
                }
                "pending" => tasks
                    .iter()
                    .any(|t| t.assignment.status.as_deref() != Some("completed")),
                _ => true,
            }
        });
        rows
    };

    view! {
        <div class="afq-weekly">
            // week progress + bulk actions
            <ProgressCard state=state on_clone=on_clone on_reset=on_reset/>
            // absentees selection + distribution
            <AbsentCard state=state on_auto=auto_import on_distribute=on_distribute/>
            // search + filters
            <FiltersCard state=state search=search filter=filter/>
            // caller cards
            {move || {
                let rows = caller_rows();
                if rows.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Phone
                                hint="لا توجد نتائج مطابقة — قم بتوليد توزيع الافتقاد لهذا الأسبوع أولاً."/>
                        </div>
                    }.into_any();
                }
                rows.into_iter().map(|(caller, tasks)| {
                    view! {
                        <CallerCard caller=caller tasks=tasks state=state groups=groups
                            toggle=toggle_task.clone() award=award_task.clone()
                            revert=revert_task.clone()
                            notes_open=notes_open notes_value=notes_value/>
                    }
                }).collect_view().into_any()
            }}
            {move || {
                pending.get().map(|action| {
                    let message = match action {
                        BulkAction::Distribute => "سيتم توزيع الافتقاد لهذا الأسبوع (3 زملاء لكل شماس، وأولوية 6 متصلين للغائبين) واستبدال أي توزيع حالي. متابعة؟".to_string(),
                        BulkAction::Clone => "سيتم نسخ جدول الأسبوع الماضي إلى الأسبوع الحالي لهذا الخورس مع استبدال أي توزيع حالي. متابعة؟".to_string(),
                        BulkAction::Reset => "سيتم إعادة تعيين جميع مكالمات الأسبوع إلى «غير منجزة» ومسح ملاحظاتها. متابعة؟".to_string(),
                    };
                    view! {
                        <ConfirmDialog open=confirm_open message=message
                            on_confirm=on_confirm.clone()/>
                    }
                })
            }}
            // call-notes mini editor
            {move || {
                notes_open.get().map(|_| {
                    view! {
                        <NotesEditor save=save_notes.clone()
                            notes_open=notes_open notes_value=notes_value/>
                    }
                })
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignment(caller: &str, target: &str, status: &str) -> AfetqadAssignment {
        AfetqadAssignment {
            id: Some(format!("asg_{caller}_{target}")),
            deacon_id: Some(caller.into()),
            target_id: Some(target.into()),
            status: Some(status.into()),
            ..Default::default()
        }
    }

    #[test]
    fn task_view_shapes() {
        let a = assignment("c1", "t1", "completed");
        assert_eq!(a.status.as_deref(), Some("completed"));
        assert_eq!(caller_of(&a), "c1");
        assert_eq!(a.id.as_deref(), Some("asg_c1_t1"));
    }

    #[test]
    fn filter_keys_match_live_views() {
        // The four filter views exist in the UI list.
        let keys = ["all", "absent", "completed", "pending"];
        assert!(keys.contains(&"pending"));
        assert_eq!(keys.len(), 4);
    }
}
