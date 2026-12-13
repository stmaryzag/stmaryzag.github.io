//! FastAttendance bulk bar — bulk mark/unmark of the FILTERED deacon set
//! (live `handleMarkAllVisible` / unmark parity: a confirm dialog — the kit
//! ConfirmDialog replaces window.confirm — then sequential one-path toggles).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::rows::toggle_ctx;
use super::state::FastState;
use crate::pages::acts::attendance::{mark_attendance, unmark_attendance};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::icon::{Icon, IconName};

/// The currently-visible target set of one bulk action (mark ⇒ the absent
/// among the filtered rows; unmark ⇒ the present).
type TargetsFn = Arc<dyn Fn(bool) -> Vec<User> + Send + Sync>;

#[component]
pub fn BulkBar(
    state: FastState,
    groups: GroupStore,
    toasts: Toasts,
    staff_id: String,
    staff_name: String,
    selected_activity: RwSignal<String>,
    date: RwSignal<String>,
    assistant_filter: RwSignal<String>,
    search: RwSignal<String>,
) -> impl IntoView {
    let bulk: RwSignal<bool> = RwSignal::new(false);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_mark: RwSignal<Option<bool>> = RwSignal::new(None);
    let pending_count: RwSignal<usize> = RwSignal::new(0);

    let targets: TargetsFn = Arc::new(move |mark: bool| {
        let term = search.get_untracked().trim().to_lowercase();
        let asst = assistant_filter.get_untracked();
        let act = selected_activity.get_untracked();
        let d = date.get_untracked();
        let present = state.present_ids(&act, &d);
        state
            .deacons
            .get_untracked()
            .into_iter()
            .filter(|u| {
                asst.is_empty()
                    || asst == "all"
                    || u.assigned_assistant_id.as_deref() == Some(asst.as_str())
            })
            .filter(|u| {
                term.is_empty()
                    || u.full_name
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
                    || u.username
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
            })
            .filter(|u| {
                let uid = u.id.clone().unwrap_or_default();
                if mark {
                    !present.contains(&uid)
                } else {
                    present.contains(&uid)
                }
            })
            .collect()
    });

    let run_bulk: Arc<dyn Fn(bool) + Send + Sync> = {
        let (toasts, targets) = (toasts, targets.clone());
        Arc::new(move |mark: bool| {
            if bulk.get() || selected_activity.get_untracked().is_empty() {
                if selected_activity.get_untracked().is_empty() {
                    toasts.error("يرجى اختيار النشاط أولاً.");
                }
                return;
            }
            let set = targets(mark);
            if set.is_empty() {
                toasts.info(if mark {
                    "جميع الشمامسة الظاهرين مسجل حضورهم بالفعل."
                } else {
                    "لا يوجد حضور لإلغائه ضمن الشمامسة الظاهرين."
                });
                return;
            }
            pending_count.set(set.len());
            pending_mark.set(Some(mark));
            confirm_open.set(true);
        })
    };

    let do_bulk: Arc<dyn Fn() + Send + Sync> = {
        let (state, groups, toasts, sid, sname, bulk, pending_mark, targets) = (
            state,
            groups,
            toasts,
            staff_id.clone(),
            staff_name.clone(),
            bulk,
            pending_mark,
            targets,
        );
        let act_sel = selected_activity;
        let date_s = date;
        Arc::new(move || {
            let Some(mark) = pending_mark.get() else {
                return;
            };
            pending_mark.set(None);
            let act = act_sel.get_untracked();
            let d = date_s.get_untracked();
            let list = targets(mark);
            let count = list.len();
            if count == 0 {
                return;
            }
            bulk.set(true);
            let (state2, toasts2, sid2, sname2) = (state, toasts, sid.clone(), sname.clone());
            leptos::task::spawn_local(async move {
                let mut ok = 0usize;
                for deacon in list.iter() {
                    let ctx = toggle_ctx(&state2, &groups, deacon, &act, &d, &sid2, &sname2);
                    let res = if mark {
                        mark_attendance(&ctx, true).await
                    } else {
                        unmark_attendance(&ctx).await.map(|_| 0)
                    };
                    if res.is_ok() {
                        ok += 1;
                    }
                }
                if ok == count {
                    toasts2.success(if mark {
                        format!("تم تسجيل الحضور الجماعي لـ {count} شماس 🎉")
                    } else {
                        format!("تم إلغاء حضور {count} شماس.")
                    });
                } else {
                    toasts2.error("حدث خطأ أثناء التسجيل الجماعي.");
                }
                bulk.set(false);
            });
        })
    };

    let on_confirm: ConfirmFn = Arc::new(move |_ev: leptos::ev::MouseEvent| {
        do_bulk();
    });

    let (mark_btn, unmark_btn) = {
        let (r1, r2) = (run_bulk.clone(), run_bulk.clone());
        let b1: Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync> = Arc::new(move |_| r1(true));
        let b2: Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync> = Arc::new(move |_| r2(false));
        (b1, b2)
    };
    view! {
        <div class="dd-card ast-bulk fa-bulk">
            <button type="button" class="btn btn-primary"
                disabled=move || bulk.get()
                on:click=move |ev| mark_btn(ev)>
                <Icon name=IconName::Check size=14/>
                "تحديد كل الظاهرين"
            </button>
            <button type="button" class="btn btn-danger"
                disabled=move || bulk.get()
                on:click=move |ev| unmark_btn(ev)>
                <Icon name=IconName::X size=14/>
                "إلغاء كل الظاهرين"
            </button>
            <span class="chip gold">
                {move || {
                    let act = selected_activity.get();
                    let d = date.get();
                    format!(
                        "الحاضرون: {} / {}",
                        state.present_ids(&act, &d).len(),
                        state.deacons.get().len()
                    )
                }}
            </span>
            // Bulk confirm (message tracks the pending action).
            {move || {
                let n = pending_count.get();
                let msg = if pending_mark.get() == Some(true) {
                    format!("هل تريد تسجيل حضور جماعي لـ {n} شماس بالنشاط والتاريخ المحددين؟")
                } else {
                    format!("هل تريد إلغاء حضور {n} شماس وخصم نقاطهم؟")
                };
                view! {
                    <ConfirmDialog
                        open=confirm_open
                        message=msg
                        on_confirm=on_confirm.clone()/>
                }
            }}
        </div>
    }
}
