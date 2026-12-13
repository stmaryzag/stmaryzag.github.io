//! `/admin/hall-of-fame` — HallOfFame.tsx parity (plan §7): the monthly
//! top-3 declaration — month picker, «احسب وأعلن الفائزين» (points_log of the
//! ACTIVE khorus, group-membership-verified, written to
//! `monthly_winners/{gid}_{month}` with `declaredBy` = khorus name),
//! «تهنئة جماعية» (OneSignal push-only parity) and the read-only inter-group
//! mode (ALL monthly_winners without a groupId filter). Podium UI with
//! Medals + confetti on declare. Split: `state.rs` (listener),
//! `acts.rs` (compute + writes + push), `view.rs` (cards + blocks).

pub(crate) mod acts;
pub(crate) mod state;
pub(crate) mod view;

use std::sync::Arc;

use leptos::prelude::*;

use acts::{
    compute_top3, current_month_key, declare_winners, mass_congratulate, medal_emoji,
    previous_month_key,
};
use view::{doc_month, parse_top3, MonthBlock};

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confetti::Confetti;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::{forbidden_once, staff_user};
use state::HofState;

#[component]
pub fn HallOfFamePage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let state = HofState::start(&groups);

    let selected_month: RwSignal<String> = RwSignal::new(current_month_key());
    let computing: RwSignal<bool> = RwSignal::new(false);
    let sending: RwSignal<bool> = RwSignal::new(false);
    let confetti: RwSignal<bool> = RwSignal::new(false);
    let compute_open: RwSignal<bool> = RwSignal::new(false);
    let congrats_open: RwSignal<bool> = RwSignal::new(false);

    // Re-scope the listener on khorus switch / inter-group toggle.
    Effect::new(move |prev: Option<(String, bool)>| {
        let cur = (groups.active_group_id.get(), state.all_groups_mode.get());
        if prev.is_some() && prev != Some(cur.clone()) {
            state.rescope(&groups);
        }
        cur
    });

    // «احسب وأعلن الفائزين» — confirm → compute → declare (+ confetti).
    let on_compute: ConfirmFn = Arc::new(move |_ev| {
        if computing.get_untracked() {
            return;
        }
        let month = selected_month.get_untracked();
        if month.is_empty() {
            toasts.error("يرجى اختيار الشهر أولاً");
            return;
        }
        computing.set(true);
        let gid = groups.active_group_id.get_untracked();
        let gname = groups
            .find_untracked(&gid)
            .and_then(|g| g.name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| gid.clone());
        let (state2, toasts2, month2, gname2, gid2) =
            (state, toasts, month.clone(), gname.clone(), gid.clone());
        leptos::task::spawn_local(async move {
            match compute_top3(&gid2, &month2).await {
                Ok(top3) if top3.is_empty() => {
                    toasts2.error(format!("لا توجد نقاط مسجلة لشهر {month2} في هذا الخورس."))
                }
                Ok(top3) => {
                    let summary = top3
                        .iter()
                        .map(|w| format!("{} ({}ن)", w.deacon_name, w.total_points))
                        .collect::<Vec<_>>()
                        .join("، ");
                    match declare_winners(&gid2, &gname2, &month2, &top3).await {
                        Ok(()) => {
                            confetti.set(true);
                            toasts2.success(format!("🎉 تم إعلان فائزي شهر {month2}: {summary}"));
                        }
                        Err(e) => {
                            toasts2.error(format!("حدث خطأ أثناء كتابة الفائزين: {}", e.arabic()))
                        }
                    }
                }
                Err(e) => toasts2.error(format!("حدث خطأ أثناء حساب الفائزين: {}", e.arabic())),
            }
            let _ = state2;
            computing.set(false);
        });
    });

    // «تهنئة جماعية» — confirm → push to the subscribed segment (push-only).
    let on_congrats: ConfirmFn = Arc::new(move |_ev| {
        if sending.get_untracked() {
            return;
        }
        let latest = state.winners.get_untracked().first().cloned();
        let Some(latest) = latest else {
            toasts.error("لا يوجد فائزين معلنون لتهنئتهم بعد. احسب الفائزين أولاً.");
            return;
        };
        let month = doc_month(&latest);
        let winners = parse_top3(&latest);
        if winners.is_empty() {
            toasts.error("لا يوجد فائزين معلنون لتهنئتهم بعد. احسب الفائزين أولاً.");
            return;
        }
        sending.set(true);
        let names: Vec<String> = winners
            .iter()
            .enumerate()
            .map(|(i, w)| format!("{} {}", medal_emoji(i), w.name))
            .collect();
        let gid = groups.active_group_id.get_untracked();
        let (toasts2, month2, names2) = (toasts, month, names);
        leptos::task::spawn_local(async move {
            match mass_congratulate(&month2, &names2, &gid).await {
                Some(n) if n > 0 => toasts2.success(format!(
                    "تم إرسال التهنئة بنجاح لـ {n} جهاز! 🚀"
                )),
                Some(_) => toasts2.info(
                    "تم حفظ البيانات، لكن لا يوجد أجهزة مشتركة حالياً في OneSignal. تأكد من تفعيل الإشعارات على الأجهزة."
                        .to_string(),
                ),
                None => toasts2.error(
                    "فشل إرسال التهنئة — تحقق من حالة خدمة الإشعارات.".to_string(),
                ),
            }
            sending.set(false);
        });
    });

    // Inter-group view rows: winners grouped by monthKey (desc), each doc with
    // its khorus badge.
    let inter_rows = move || {
        let mut out: Vec<(String, Vec<serde_json::Value>)> = Vec::new();
        for doc in state.winners.get() {
            let key = doc_month(&doc);
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push(doc),
                None => out.push((key, vec![doc])),
            }
        }
        out
    };
    let group_name_of = move |doc: &serde_json::Value| {
        doc.get("groupId")
            .and_then(|v| v.as_str())
            .and_then(|gid| groups.find(gid))
            .and_then(|g| g.name)
            .unwrap_or_else(|| {
                doc.get("groupId")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            })
    };

    view! {
        <div class="dd-page hof-page">
            <Confetti show=confetti/>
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
            <div class="dd-card reveal pts-header hof-banner">
                <span class="req-header-icon gold"><Icon name=IconName::Trophy/></span>
                <div>
                    <h1 class="adm-title">"قاعة الشرف"</h1>
                    <p class="adm-sub">"أرشيف الشمامسة الفائزين بالمراكز الأولى شهرياً"</p>
                </div>
                <label class="hof-mode-toggle">
                    <Icon name=IconName::Layers size=14/>
                    <span>"كل الخوارس"</span>
                    <input type="checkbox"
                        prop:checked=move || state.all_groups_mode.get()
                        on:change=move |ev| state.all_groups_mode.set(event_target_checked(&ev))/>
                </label>
            </div>
            // control bar (hidden in inter-group mode)
            {move || {
                state.all_groups_mode.get().then(|| view! {
                    <div class="dd-card hof-controls">
                        <label class="req-label">
                            <span>"الشهر المراد إعلان الفائزين فيه"</span>
                            <input class="input ltr-token" type="month" dir="ltr"
                                prop:value=move || selected_month.get()
                                on:input=move |ev| selected_month.set(event_target_value(&ev))/>
                        </label>
                        <button type="button" class="btn btn-gold"
                            disabled=move || computing.get()
                            on:click=move |_| compute_open.set(true)>
                            <Icon name=IconName::Sparkles size=14/>
                            {move || if computing.get() { "جاري الحساب…" } else { "احسب وأعلن الفائزين (الخورس النشط)" }}
                        </button>
                        <button type="button" class="btn btn-primary"
                            disabled=move || sending.get() || state.winners.get().is_empty()
                            on:click=move |_| congrats_open.set(true)>
                            <Icon name=IconName::Bell size=14/>
                            {move || if sending.get() { "جاري الإرسال…" } else { "تهنئة جماعية" }}
                        </button>
                    </div>
                })
            }}
            // inter-group read-only view / active-group panels + archive
            {move || {
                if state.all_groups_mode.get() {
                    return view! {
                        <div class="dd-card hof-ro-note">
                            <Icon name=IconName::Users size=16/>
                            <span>"عرض القاعة المجمعة لكل الخوارس — للقراءة فقط. يمكن للمدير إعلان الفائزين من داخل كل خورس على حدة بعد إيقاف هذا الوضع."</span>
                        </div>
                        {move || {
                            let rows = inter_rows();
                            if rows.is_empty() {
                                return view! {
                                    <div class="dd-card">
                                        <EmptyState icon=IconName::Trophy
                                            hint="لا يوجد فائزين معلنون في أي خورس بعد."/>
                                    </div>
                                }.into_any();
                            }
                            rows.into_iter().map(|(month, docs)| {
                                view! {
                                    <div class="hof-inter-month">
                                        <span class="hof-inter-key">{format!("شهر {month}")}</span>
                                        {docs.into_iter().map(|doc| {
                                            let gname = group_name_of(&doc);
                                            view! { <MonthBlock doc=doc group_name=gname/> }
                                        }).collect_view()}
                                    </div>
                                }
                            }).collect_view().into_any()
                        }}
                    }.into_any();
                }
                // ---- active-group mode ----
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let month = selected_month.get();
                let prev = previous_month_key(&month)
                    .unwrap_or_default();
                let current = state.month_doc(&month);
                let previous = if prev.is_empty() {
                    None
                } else {
                    state.month_doc(&prev)
                };
                let archive: Vec<serde_json::Value> = state.winners.get();
                let has_archive = !archive.is_empty();
                let gname = groups
                    .find(&groups.active_group_id.get())
                    .and_then(|g| g.name)
                    .unwrap_or_default();
                view! {
                    <div class="hof-duo">
                        <div class="hof-duo-col">
                            <span class="hof-duo-title">{format!("الشهر المختار: {month}")}</span>
                            {current.map(|doc| view! { <MonthBlock doc=doc/> }.into_any()).unwrap_or_else(|| view! {
                                <p class="hof-empty dashed">
                                    {format!("لم يتم إعلان الفائزين لشهر {month} بعد. اضغط «احسب وأعلن الفائزين».")}
                                </p>
                            }.into_any())}
                        </div>
                        <div class="hof-duo-col">
                            <span class="hof-duo-title muted">{format!("الشهر السابق: {}", if prev.is_empty() { "—".to_string() } else { prev.clone() })}</span>
                            {previous.map(|doc| view! { <MonthBlock doc=doc/> }.into_any()).unwrap_or_else(|| view! {
                                <p class="hof-empty dashed">"لا يوجد فائزون معلنون لهذا الشهر."</p>
                            }.into_any())}
                        </div>
                    </div>
                    {has_archive.then(|| view! {
                        <span class="hof-archive-title">{format!("أرشيف الأشهر السابقة — {gname}")}</span>
                    })}
                    {has_archive.then(move || {
                        let archive2 = archive.clone();
                        view! {
                            <div class="hof-archive">
                                {archive2.into_iter().map(|doc| {
                                    view! { <MonthBlock doc=doc/> }
                                }).collect_view()}
                            </div>
                        }
                    })}
                    {(!has_archive).then(|| view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Trophy
                                hint="لم يتم إصدار أي نتائج شهرية بعد — اختر شهراً واضغط «احسب وأعلن الفائزين»."/>
                        </div>
                    })}
                }.into_any()
            }}
            <ConfirmDialog open=compute_open
                message="سيتم حساب أفضل 3 شمامسة للشهر المختار في الخورس النشط وإعلانهم (إعادة الإعلان تستبدل النتيجة). متابعة؟"
                danger=false
                on_confirm=on_compute/>
            <ConfirmDialog open=congrats_open
                message="سيتم إرسال إشعار تهنئة لكل الأجهزة المشتركة بمناسبة إعلان الفائزين. متابعة؟"
                danger=false
                on_confirm=on_congrats/>
        </div>
    }
    .into_any()
}
