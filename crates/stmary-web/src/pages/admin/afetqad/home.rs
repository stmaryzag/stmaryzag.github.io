//! The home-visits tab (plan §7 `/admin/afetqad`): the new-visit form
//! (deacon select + visit date + notes → `home_visits` doc + the
//! `users.lastHomeVisitDate` write-back) and the visits archive list.

use leptos::prelude::*;

use super::reward::save_home_visit;
use super::state::AfqState;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};

#[component]
pub(crate) fn HomeTab(
    state: AfqState,
    groups: GroupStore,
    toasts: Toasts,
    staff_id: String,
) -> impl IntoView {
    let selected: RwSignal<String> = RwSignal::new(String::new());
    let visit_date: RwSignal<String> = RwSignal::new(String::new());
    let notes: RwSignal<String> = RwSignal::new(String::new());
    let saving: RwSignal<bool> = RwSignal::new(false);

    let deacon_opts = move || {
        state
            .deacons
            .get()
            .into_iter()
            .map(|d| {
                (
                    d.id.clone().unwrap_or_default(),
                    d.full_name.clone().unwrap_or_default(),
                )
            })
            .collect::<Vec<(String, String)>>()
    };

    let save = move |_: leptos::ev::MouseEvent| {
        let deacon_id = selected.get_untracked();
        let date = visit_date.get_untracked();
        let text = notes.get_untracked().trim().to_string();
        if deacon_id.is_empty() || date.is_empty() {
            toasts.error("يرجى اختيار الشماس وتاريخ الزيارة.");
            return;
        }
        if text.is_empty() {
            toasts.error("يرجى كتابة ملاحظات وتقرير الزيارة.");
            return;
        }
        if saving.get_untracked() {
            return;
        }
        let Some(deacon) = state
            .deacons
            .get_untracked()
            .into_iter()
            .find(|d| d.id.as_deref() == Some(deacon_id.as_str()))
        else {
            toasts.error("الشماس المختار غير موجود في هذا الخورس.");
            return;
        };
        saving.set(true);
        let gid = groups.active_group_id.get_untracked();
        let (state2, toasts2, deacon2, date2, text2, staff2, gid2) = (
            state,
            toasts,
            deacon,
            date.clone(),
            text,
            staff_id.clone(),
            gid,
        );
        leptos::task::spawn_local(async move {
            match save_home_visit(&deacon2, &date2, &text2, &staff2, &gid2).await {
                Ok(()) => toasts2.success("تم حفظ الزيارة المنزلية بنجاح."),
                Err(e) => toasts2.error(format!("تعذر حفظ الزيارة المنزلية: {}", e.arabic())),
            }
            let _ = state2;
            selected.set(String::new());
            visit_date.set(String::new());
            notes.set(String::new());
            saving.set(false);
        });
    };

    view! {
        <div class="afq-home">
            <div class="dd-card reveal afq-visit-form">
                <h3 class="adm-section-title">
                    <Icon name=IconName::Home size=16/>
                    "تسجيل زيارة منزلية جديدة"
                </h3>
                <label class="req-label">
                    <span>"الشماس المستهدف:"</span>
                    <select class="select"
                        on:change=move |ev| selected.set(event_target_value(&ev))>
                        <option value="" selected=move || selected.get().is_empty()>"-- اختر الشماس --"</option>
                        {move || {
                            let current = selected.get_untracked();
                            deacon_opts().into_iter().map(|(id, name)| {
                                let is_cur = id == current;
                                view! { <option value=id.clone() selected=is_cur>{name}</option> }
                            }).collect_view()
                        }}
                    </select>
                </label>
                <label class="req-label">
                    <span>"تاريخ الزيارة:"</span>
                    <input class="input" type="date"
                        prop:value=move || visit_date.get()
                        on:input=move |ev| visit_date.set(event_target_value(&ev))/>
                </label>
                <label class="req-label">
                    <span>"ملاحظات وتقرير الزيارة:"</span>
                    <textarea class="input" rows="3"
                        placeholder="اكتب ما تم في الزيارة وحالة الشماس والأسرة…"
                        prop:value=move || notes.get()
                        on:input=move |ev| notes.set(event_target_value(&ev))/>
                </label>
                <button type="button" class="btn btn-primary" disabled=move || saving.get()
                    on:click=save>
                    <Icon name=IconName::Home size=14/>
                    {move || if saving.get() { "جاري الحفظ…" } else { "حفظ الزيارة في الأرشيف" }}
                </button>
            </div>
            <div class="afq-visit-list">
                {move || {
                    let deacons = state.deacons.get();
                    let visits = state.home_visits.get();
                    if visits.is_empty() {
                        return view! {
                            <div class="dd-card">
                                <EmptyState icon=IconName::Home
                                    hint="لا توجد زيارات منزلية مسجلة بعد في هذا الخورس."/>
                            </div>
                        }.into_any();
                    }
                    visits.into_iter().map(|v| {
                        let deacon_id = v.get("deaconId").and_then(|x| x.as_str()).unwrap_or_default();
                        let name = deacons
                            .iter()
                            .find(|d| d.id.as_deref() == Some(deacon_id))
                            .and_then(|d| d.full_name.clone())
                            .or_else(|| {
                                v.get("deaconName")
                                    .and_then(|x| x.as_str())
                                    .map(str::to_string)
                            })
                            .unwrap_or_else(|| "غير معروف".into());
                        let date = v
                            .get("visitDate")
                            .and_then(|x| x.as_str())
                            .or_else(|| {
                                v.get("date")
                                    .and_then(|x| x.as_str())
                                    .and_then(|d| d.get(0..10))
                            })
                            .unwrap_or_default()
                            .to_string();
                        let text = v
                            .get("notes")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        view! {
                            <div class="dd-card reveal afq-visit-row">
                                <span class="afq-visit-icon"><Icon name=IconName::Home/></span>
                                <div class="afq-visit-body">
                                    <div class="afq-visit-head">
                                        <span class="afq-visit-name">{name}</span>
                                        <span class="afq-visit-date ltr-token" dir="ltr">{date}</span>
                                    </div>
                                    {(!text.is_empty()).then(|| view! {
                                        <p class="afq-visit-notes">{text}</p>
                                    })}
                                </div>
                            </div>
                        }
                    }).collect_view().into_any()
                }}
            </div>
        </div>
    }
}
