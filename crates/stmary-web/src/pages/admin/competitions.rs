//! `/admin/competitions` — ManageGroupCompetitions parity (plan §7): the
//! inter-khorus competition manager — create/edit form, per-competition cards
//! with the LIVE standings (computed from `points_log` in the date range,
//! khorus-colored score bars), «تحديث النتيجة» (persist participant docs),
//! «إنهاء وتثبيت الترتيب» (confirm dialog → `finalizedRankings` snapshot +
//! celebration toast) and delete. Split: `state.rs` (listeners),
//! `acts.rs` (computation + writes), `card.rs` (cards + standings),
//! `form.rs` (create/edit).

pub(crate) mod acts;
pub(crate) mod card;
pub(crate) mod form;
pub(crate) mod state;

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::competition::GroupCompetition;

use acts::{
    cats_map, compute_leaderboard, delete_competition, finalize_competition, persist_participants,
};
use card::{CardActions, CompetitionCard};
use form::CompetitionForm;
use state::CompState;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::{forbidden_once, staff_user};

/// A pending confirm-targeted card action (finalize / delete).
#[derive(Clone, PartialEq)]
struct PendingAction {
    id: String,
    name: String,
    action: &'static str,
}

#[component]
pub fn CompetitionsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let state = CompState::start();

    let form_open: RwSignal<bool> = RwSignal::new(false);
    let editing: RwSignal<Option<GroupCompetition>> = RwSignal::new(None);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending: RwSignal<Option<PendingAction>> = RwSignal::new(None);

    // Auto-load the live leaderboard of every active competition that has no
    // cached rows yet (live mount effect parity).
    Effect::new(move |_| {
        let comps = state.competitions.get();
        let cats = cats_map(&state.activities.get());
        let cached: Vec<String> = state
            .live_scores
            .get_untracked()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        for comp in comps.into_iter() {
            let Some(id) = comp.id.clone() else {
                continue;
            };
            if !comp.active.unwrap_or(false) || cached.contains(&id) {
                continue;
            }
            let comp = comp.clone();
            let cats = cats.clone();
            let (state2, groups2) = (state, groups);
            leptos::task::spawn_local(async move {
                match compute_leaderboard(&comp, &groups2, &cats).await {
                    Ok(rows) => state2.set_rows(&id, rows),
                    Err(e) => leptos::logging::error!("فشل احتساب الترتيب المباشر: {e}"),
                }
            });
        }
    });

    // The card actions dispatcher (refresh runs immediately; finalize/delete
    // arm the confirm dialog; edit opens the prefilled form).
    let action: CardActions = Arc::new(move |comp_id: &str, action: &'static str| {
        let Some(comp) = state
            .competitions
            .get_untracked()
            .into_iter()
            .find(|c| c.id.as_deref() == Some(comp_id))
        else {
            return;
        };
        let name = comp.name.clone().unwrap_or_default();
        match action {
            "refresh" => {
                state.busy.set(Some(format!("refresh_{comp_id}")));
                let comp = comp.clone();
                let cats = cats_map(&state.activities.get_untracked());
                let (state2, groups2, toasts2, id, name) =
                    (state, groups, toasts, comp_id.to_string(), name);
                leptos::task::spawn_local(async move {
                    match compute_leaderboard(&comp, &groups2, &cats).await {
                        Ok(rows) => {
                            state2.set_rows(&id, rows.clone());
                            match persist_participants(&id, &rows).await {
                                Ok(_) => toasts2
                                    .success(format!("تم تحديث نتائج مسابقة «{name}» بنجاح ✅")),
                                Err(e) => {
                                    toasts2.error(format!("فشل تحديث النتيجة: {}", e.arabic()))
                                }
                            }
                        }
                        Err(e) => toasts2.error(format!("فشل تحديث النتيجة: {}", e.arabic())),
                    }
                    state2.busy.set(None);
                });
            }
            "finalize" | "delete" => {
                pending.set(Some(PendingAction {
                    id: comp_id.to_string(),
                    name,
                    action,
                }));
                confirm_open.set(true);
            }
            "edit" => {
                editing.set(Some(comp));
                form_open.set(true);
            }
            _ => {}
        }
    });

    let on_confirm: ConfirmFn = Arc::new(move |_ev| {
        let Some(p) = pending.get_untracked() else {
            return;
        };
        let (state, groups, toasts) = (state, groups, toasts);
        let cats = cats_map(&state.activities.get_untracked());
        leptos::task::spawn_local(async move {
            if p.action == "finalize" {
                let Some(comp) = state
                    .competitions
                    .get_untracked()
                    .into_iter()
                    .find(|c| c.id.as_deref() == Some(p.id.as_str()))
                else {
                    return;
                };
                state.busy.set(Some(format!("finalize_{}", p.id)));
                match compute_leaderboard(&comp, &groups, &cats).await {
                    Ok(rows) => {
                        state.set_rows(&p.id, rows.clone());
                        match finalize_competition(&p.id, &rows).await {
                            Ok(()) => toasts.success(format!(
                                "🎉 تم إنهاء مسابقة «{}» وتثبيت الترتيب — مبروك للمتصدّرين!",
                                p.name
                            )),
                            Err(e) => toasts.error(format!("فشل إنهاء المسابقة: {}", e.arabic())),
                        }
                    }
                    Err(e) => toasts.error(format!("فشل احتساب الترتيب: {}", e.arabic())),
                }
                state.busy.set(None);
            } else if p.action == "delete" {
                state.busy.set(Some(format!("delete_{}", p.id)));
                match delete_competition(&p.id).await {
                    Ok(()) => {
                        state.drop_rows(&p.id);
                        toasts.info("تم حذف المسابقة.");
                    }
                    Err(e) => toasts.error(format!("فشل حذف المسابقة: {}", e.arabic())),
                }
                state.busy.set(None);
            }
        });
        pending.set(None);
    });

    view! {
        <div class="dd-page comp-adm-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // banner
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::Trophy/></span>
                <div>
                    <span class="comp-adm-tag">"مسابقات بين الخوارس • مستقلة عن ترتيب الخورس الواحد"</span>
                    <h1 class="adm-title">"إدارة المسابقات الجماعية (بين الخوارس)"</h1>
                    <p class="adm-sub">"مسابقة جانبية لا تتعارض مع ترتيب الشمامسة داخل كل خورس — يتم احتساب نقاط كل خورس منفصلة عن المسابقة الداخلية."</p>
                </div>
                <button type="button" class="btn btn-primary"
                    on:click=move |_| {
                        if form_open.get() {
                            editing.set(None);
                        }
                        form_open.set(!form_open.get_untracked());
                    }>
                    <Icon name=IconName::Plus size=14/>
                    {move || if form_open.get() { "إغلاق النموذج" } else { "إنشاء مسابقة جديدة" }}
                </button>
            </div>
            {move || {
                form_open.get().then(|| {
                    view! {
                        <CompetitionForm state=state groups=groups toasts=toasts
                            user_id=user.id.clone().unwrap_or_default()
                            open=form_open editing=editing/>
                    }
                })
            }}
            // list
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let comps = state.competitions.get();
                if comps.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Trophy
                                hint="لا توجد مسابقات جماعية بعد — اضغط «إنشاء مسابقة جديدة» لإضافة أول مسابقة بين الخوارس."/>
                        </div>
                    }.into_any();
                }
                let action = action.clone();
                comps.into_iter().map(move |comp| {
                    view! {
                        <CompetitionCard comp=comp state=state groups=groups action=action.clone()/>
                    }
                }).collect_view().into_any()
            }}
            // the pending-action confirm dialog (finalize / delete wording)
            {move || {
                pending.get().map(|p| {
                    let danger = p.action == "delete";
                    let message = if p.action == "finalize" {
                        format!(
                            "سيتم إنهاء مسابقة «{}» وتثبيت الترتيب النهائي. لا يمكن التراجع عن هذه العملية بسهولة. هل أنت متأكد؟",
                            p.name
                        )
                    } else {
                        format!("هل أنت متأكد من حذف مسابقة «{}»؟", p.name)
                    };
                    view! {
                        <ConfirmDialog open=confirm_open message=message danger=danger
                            on_confirm=on_confirm.clone()/>
                    }
                })
            }}
        </div>
    }
    .into_any()
}
