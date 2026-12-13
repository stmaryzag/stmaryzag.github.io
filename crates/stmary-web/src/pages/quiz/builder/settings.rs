//! The builder settings form (split from `builder.rs`): the quiz settings
//! card (title/description/instructions, group/subject selects, window
//! dates, timeLimit/passing/pointsReward, the four toggles) — live
//! QuizBuilder field set.

use leptos::prelude::*;

use stmary_core::model::study::StudySubject;

use crate::store::group::GroupStore;

use super::{BuilderState, DEFAULT_PASSING};

/// serde string of a subject (select option value).
pub(super) fn subject_key(s: StudySubject) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "hymns".into())
}

/// The quiz settings card (the live QuizBuilder settings form).
#[component]
pub(super) fn SettingsCard(st: BuilderState, groups: GroupStore) -> impl IntoView {
    view! {
        <div class="dd-card reveal qb-settings">
            <h2 class="qb-section">"إعدادات الاختبار"</h2>
            <label class="req-label">
                <span>"عنوان الاختبار *"</span>
                <input class="input" placeholder="مثال: اختبار لحن إبؤورو — الشهر الكبير"
                    prop:value=move || st.title.get()
                    on:input=move |ev| st.title.set(event_target_value(&ev))/>
            </label>
            <label class="req-label">
                <span>"وصف مختصر"</span>
                <textarea class="input" rows="2" placeholder="ما الذي يغطيه هذا الاختبار؟"
                    prop:value=move || st.description.get()
                    on:input=move |ev| st.description.set(event_target_value(&ev))></textarea>
            </label>
            <label class="req-label">
                <span>"تعليمات قبل البدء"</span>
                <textarea class="input" rows="2"
                    placeholder="تعليمات تظهر للشماس قبل بدء الاختبار (اختياري)…"
                    prop:value=move || st.instructions.get()
                    on:input=move |ev| st.instructions.set(event_target_value(&ev))></textarea>
            </label>
            <div class="grid-2">
                <label class="req-label">
                    <span>"الخورس المستهدف"</span>
                    <select class="select"
                        prop:value=move || st.group.get()
                        on:change=move |ev| st.group.set(event_target_value(&ev))>
                        <option value="all">"عام لكل الخوارس"</option>
                        {groups.groups.get().into_iter().map(|g| {
                            let id = g.id.clone().unwrap_or_default();
                            view! { <option value=id>{g.name.clone().unwrap_or_default()}</option> }
                        }).collect_view()}
                    </select>
                </label>
                <label class="req-label">
                    <span>"المادة"</span>
                    <select class="select"
                        prop:value=move || st.subject.get()
                        on:change=move |ev| st.subject.set(event_target_value(&ev))>
                        {StudySubject::ALL.iter().map(|s| {
                            let (name, icon) = crate::pages::study::subject_meta(*s);
                            let key = subject_key(*s);
                            view! { <option value=key>{format!("{icon} {name}")}</option> }
                        }).collect_view()}
                    </select>
                </label>
            </div>
            <div class="grid-2">
                <label class="req-label">
                    <span>"يبدأ من (اختياري)"</span>
                    <input class="input ltr-token" type="datetime-local"
                        prop:value=move || st.start.get()
                        on:input=move |ev| st.start.set(event_target_value(&ev))/>
                </label>
                <label class="req-label">
                    <span>"ينتهي في (اختياري)"</span>
                    <input class="input ltr-token" type="datetime-local"
                        prop:value=move || st.end.get()
                        on:input=move |ev| st.end.set(event_target_value(&ev))/>
                </label>
            </div>
            <div class="grid-3">
                <label class="req-label">
                    <span>"المدة (دقيقة)"</span>
                    <input class="input ltr-token" type="number" min="0"
                        prop:value=move || st.time_limit.get().to_string()
                        on:input=move |ev| {
                            let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(0);
                            st.time_limit.set(v);
                        }/>
                </label>
                <label class="req-label">
                    <span>"نسبة النجاح %"</span>
                    <input class="input ltr-token" type="number" min="1" max="100"
                        prop:value=move || st.passing.get().to_string()
                        on:input=move |ev| {
                            let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(DEFAULT_PASSING);
                            st.passing.set(v);
                        }/>
                </label>
                <label class="req-label">
                    <span>"نقاط المكافأة"</span>
                    <input class="input ltr-token" type="number" min="0"
                        prop:value=move || st.reward.get().to_string()
                        on:input=move |ev| {
                            let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(0);
                            st.reward.set(v);
                        }/>
                </label>
            </div>
            <div class="qb-toggles">
                <SwitchRow label="ترتيب عشوائي للأسئلة" checked=st.shuffle/>
                <SwitchRow label="إظهار النتيجة فوراً" checked=st.show_results/>
                <SwitchRow label="إظهار الإجابة الصحيحة" checked=st.show_correct/>
                <SwitchRow label="السماح بإعادة المحاولة" checked=st.allow_retake/>
            </div>
        </div>
    }
}

/// Pill switch row (the live Toggle).
#[component]
fn SwitchRow(label: &'static str, checked: RwSignal<bool>) -> impl IntoView {
    view! {
        <button type="button" class="qb-switch" role="switch"
            aria-checked=move || checked.get().to_string()
            on:click=move |_| checked.set(!checked.get_untracked())>
            <span class="qb-switch-label">{label}</span>
            <span class=move || if checked.get() { "qb-switch-track on" } else { "qb-switch-track" }>
                <span class="qb-switch-knob"/>
            </span>
        </button>
    }
}
