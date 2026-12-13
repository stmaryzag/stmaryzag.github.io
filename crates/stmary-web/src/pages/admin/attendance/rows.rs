//! FastAttendance rows — the OPTIMISTIC one-tap toggle (plan §7): the visual
//! flips instantly (the optimistic layer in `state.rs`), a 300ms undo
//! snackbar can cancel the write before it dispatches, and a failed write
//! reverts the visual + shakes the row + fires the Arabic error toast. The
//! write itself rides the ONE attendance path (`acts::attendance`) with the
//! afteqad caller-reward semantics (ON ⇒ record+points+reward; OFF ⇒
//! delete+revert).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::{arm_undo_timer, cancel_undo_timer, FastState, OptToggle, PendingUndo};
use crate::pages::acts::attendance::{mark_attendance, unmark_attendance, AttendanceCtx};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::sparkline::Sparkline;

/// Builds the write context of one toggle (activity lookup + group settings).
pub(super) fn toggle_ctx(
    state: &FastState,
    groups: &GroupStore,
    deacon: &User,
    activity_id: &str,
    date: &str,
    staff_id: &str,
    staff_name: &str,
) -> AttendanceCtx {
    let act = state
        .activities
        .get()
        .into_iter()
        .find(|a| a.id.as_deref() == Some(activity_id));
    let gid = groups.active_group_id.get_untracked();
    let call_points = groups
        .find_untracked(&gid)
        .and_then(|g| g.settings)
        .and_then(|s| s.afteqad_call_points)
        .unwrap_or_default();
    AttendanceCtx {
        deacon_id: deacon.id.clone().unwrap_or_default(),
        deacon_name: deacon.full_name.clone().unwrap_or_default(),
        activity_id: activity_id.to_string(),
        activity_name: act
            .as_ref()
            .and_then(|a| a.name.clone())
            .unwrap_or_else(|| "نشاط".into()),
        default_points: act
            .as_ref()
            .and_then(|a| a.default_points)
            .unwrap_or_default(),
        date: date.to_string(),
        recorded_by: staff_id.to_string(),
        recorded_by_name: staff_name.to_string(),
        group_id: gid,
        call_points,
    }
}

/// The one-tap toggle: optimistic flip → 300ms undo window → async write.
#[allow(clippy::too_many_arguments)] // plain prop-bag helper, Leptos idiomatic
fn begin_toggle(
    state: &FastState,
    groups: &GroupStore,
    deacon: &User,
    activity_id: String,
    date: String,
    on: bool,
    staff_id: &str,
    staff_name: &str,
    toasts: &Toasts,
) {
    let ctx = toggle_ctx(
        state,
        groups,
        deacon,
        &activity_id,
        &date,
        staff_id,
        staff_name,
    );
    let points = ctx.default_points;
    let opt = OptToggle {
        deacon_id: ctx.deacon_id.clone(),
        activity_id,
        date,
        on,
    };
    let name = ctx.deacon_name.clone();
    let (state2, toasts2, name2) = (*state, *toasts, name.clone());
    state.optimistic.update(|l| {
        l.retain(|x| x.deacon_id != opt.deacon_id);
        l.push(opt.clone());
    });
    state.pending.set(Some(PendingUndo {
        deacon_id: opt.deacon_id.clone(),
        deacon_name: name,
        on,
    }));
    arm_undo_timer(move || {
        state2.pending.set(None);
        let (state3, toasts3) = (state2, toasts2);
        leptos::task::spawn_local(async move {
            let res = if on {
                mark_attendance(&ctx, false).await
            } else {
                unmark_attendance(&ctx).await.map(|_| 0)
            };
            match res {
                Ok(0) => {
                    state3.clear_optimistic(&opt);
                    toasts3.success(format!("تم إلغاء حضور {} وخصم النقاط", opt.deacon_id));
                }
                Ok(rewarded) => {
                    state3.clear_optimistic(&opt);
                    let reward_phrase = if rewarded > 0 {
                        format!(" ومكافأة {rewarded} خادم قاموا بافتقاده ✨")
                    } else {
                        String::new()
                    };
                    toasts3.success(format!(
                        "تم تسجيل حضور {name2} (+{points} نقطة){reward_phrase}"
                    ));
                }
                Err(e) => {
                    state3.clear_optimistic(&opt);
                    state3.shake_id.set(Some(opt.deacon_id.clone()));
                    toasts3.error(format!("حدث خطأ أثناء تعديل الحضور: {}", e.arabic()));
                    let sid = state3.shake_id;
                    let clear = opt.deacon_id.clone();
                    gloo_timers::callback::Timeout::new(500, move || {
                        if sid.get_untracked().as_deref() == Some(clear.as_str()) {
                            sid.set(None);
                        }
                    })
                    .forget();
                }
            }
        });
    });
}

/// Undo click (inside the 300ms window): cancel the timer + revert the visual.
fn undo_pending(state: &FastState, toasts: &Toasts) {
    cancel_undo_timer();
    if let Some(p) = state.pending.get() {
        state
            .optimistic
            .update(|l| l.retain(|x| x.deacon_id != p.deacon_id));
        state.pending.set(None);
        toasts.info(if p.on {
            format!("تم التراجع عن تسجيل حضور {}.", p.deacon_name)
        } else {
            format!("تم التراجع عن إلغاء حضور {}.", p.deacon_name)
        });
    }
}

/// The deacon rows (search + assistant filter + optimistic toggle + sparkline).
#[component]
pub fn DeaconRows(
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
    let visible = move || {
        let term = search.get().trim().to_lowercase();
        let asst = assistant_filter.get();
        state
            .deacons
            .get()
            .into_iter()
            .filter(|d| {
                asst.is_empty()
                    || asst == "all"
                    || d.assigned_assistant_id.as_deref() == Some(asst.as_str())
            })
            .filter(|d| {
                term.is_empty()
                    || d.full_name
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
                    || d.username
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
            })
            .collect::<Vec<User>>()
    };

    let rows_click: Arc<dyn Fn(User) + Send + Sync> = {
        let (state, groups, toasts, sid, sname) =
            (state, groups, toasts, staff_id.clone(), staff_name.clone());
        let act_sel = selected_activity;
        let date_s = date;
        Arc::new(move |deacon: User| {
            let act = act_sel.get();
            let d = date_s.get();
            if act.is_empty() {
                toasts.error("يرجى اختيار النشاط أولاً.");
                return;
            }
            let present = state
                .present_ids(&act, &d)
                .iter()
                .any(|i| i == deacon.id.as_deref().unwrap_or_default());
            begin_toggle(
                &state, &groups, &deacon, act, d, !present, &sid, &sname, &toasts,
            );
        })
    };

    view! {
        <div class="dd-card ast-list fa-grid">
            {move || {
                let list = visible();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users
                            hint="لا يوجد شمامسة مطابقون للفلاتر الحالية."/>
                    }.into_any();
                }
                let act = selected_activity.get();
                let d = date.get();
                let present = state.present_ids(&act, &d);
                let busy: Vec<String> = state
                    .optimistic
                    .get()
                    .into_iter()
                    .map(|b| b.deacon_id)
                    .collect();
                let rows_click = rows_click.clone();
                let state2 = state;
                list.into_iter().map(move |deacon| {
                    let rows_click = rows_click.clone();
                    let uid = deacon.id.clone().unwrap_or_default();
                    let name = deacon.full_name.clone().unwrap_or_default();
                    let uname = deacon.username.clone().unwrap_or_default();
                    let attended = present.contains(&uid);
                    let in_flight = busy.contains(&uid);
                    let shake = state2.shake_id.get().as_deref() == Some(uid.as_str());
                    let vals = state2.sparkline(&uid, &act, &d);
                    let deacon2 = deacon.clone();
                    view! {
                        <div class="ast-deacon" class:attended=attended class:shake=shake>
                            <button type="button" class="ast-toggle" class:on=attended
                                disabled=move || in_flight
                                title=if attended { "إلغاء الحضور وخصم النقاط" } else { "تسجيل الحضور" }
                                on:click=move |_| rows_click(deacon2.clone())>
                                <Icon name=if attended { IconName::Check } else { IconName::UserCheck } size=18/>
                            </button>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                <span class="adm-muted ltr-token" dir="ltr">"@"{uname.clone()}</span>
                            </div>
                            {attended.then(|| view! { <span class="chip gold">"حاضر ✓"</span> })}
                            <Sparkline values=vals/>
                        </div>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}

/// The 300ms undo snackbar (fixed bottom) — the live-style optimistic undo.
#[component]
pub fn UndoSnackbar(state: FastState, toasts: Toasts) -> impl IntoView {
    let undo: Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync> = {
        let (state, toasts) = (state, toasts);
        Arc::new(move |_| undo_pending(&state, &toasts))
    };
    view! {
        {move || state.pending.get().map(|p| {
            let label = if p.on {
                format!("تم تسجيل حضور {} (حظراً) — التراجع؟", p.deacon_name)
            } else {
                format!("تم إلغاء حضور {} (حظراً) — التراجع؟", p.deacon_name)
            };
            let undo2 = undo.clone();
            view! {
                <div class="fa-undo-snackbar" role="status">
                    <span class="fa-undo-text">{label}</span>
                    <button type="button" class="btn btn-soft"
                        on:click=move |ev| undo2(ev)>
                        <Icon name=IconName::RotateCcw size=14/>
                        "تراجع"
                    </button>
                </div>
            }
        })}
    }
}
