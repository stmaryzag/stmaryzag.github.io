//! "المواد الدراسية" tab — read-only study viewer (the full /study page is
//! stage E1): subject chips + the materials list for the selected subject +
//! audio player. `targetStage` renders as a stage chip.

use leptos::prelude::*;

use stmary_core::model::study::StudySubject;

use super::state::DeaconState;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::chip::Chip;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;

/// Arabic label for a stage value (per-item stage chip).
fn stage_label(stage: Option<&str>) -> Option<&'static str> {
    match stage {
        Some("beginner") => Some("مبتدئ"),
        Some("intermediate") => Some("متوسط"),
        Some("advanced") => Some("متقدم"),
        _ => None,
    }
}

#[component]
pub fn StudyTab(state: DeaconState) -> impl IntoView {
    // 0 = all subjects; 1..=7 = one subject (StudySubject::ALL index + 1).
    let selected: RwSignal<usize> = RwSignal::new(0);
    view! {
        <div class="dd-tab">
            <div class="dd-card reveal">
                <div class="month-chips">
                    <Chip label="كل المواد" selected=selected.get() == 0
                        on_click=Box::new(move |_| selected.set(0))/>
                    {StudySubject::ALL.iter().enumerate().map(|(i, subject)| {
                        let (name, icon, _color) = subject.info_ar();
                        let idx = i + 1;
                        view! {
                            <Chip label=format!("{icon} {name}")
                                selected=selected.get() == idx
                                on_click=Box::new(move |_| selected.set(idx))/>
                        }
                    }).collect_view()}
                </div>
            </div>
            {move || {
                let gid = state.group_id.get();
                let filter = selected.get();
                let all: Vec<_> = state
                    .materials
                    .get()
                    .into_iter()
                    .filter(|m| {
                        let group_ok = m
                            .group_id
                            .as_deref()
                            .is_some_and(|g| g == "all" || g == gid);
                        let subject_ok = filter == 0
                            || m.subject == Some(StudySubject::ALL[filter - 1]);
                        group_ok && subject_ok
                    })
                    .collect();
                if all.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::BookOpen
                            hint="لا توجد مواد دراسية متاحة — سيتم إضافة المواد والألحان قريباً."/>
                    }.into_any();
                }
                view! {
                    <div class="study-list">
                        {all.iter().enumerate().map(|(i, m)| {
                            let (_, icon, color) = m
                                .subject
                                .map(|s| s.info_ar())
                                .unwrap_or(("مواد أخرى", "📚", "#64748B"));
                            view! {
                                <div class="dd-card reveal study-card"
                                    style=format!("animation-delay: {}ms; --subject-color: {color}", (i.min(9)) * 40)>
                                    <div class="study-head">
                                        <span class="quiz-subject-icon">{icon}</span>
                                        <div class="quiz-info">
                                            <span class="quiz-title">{m.title.clone().unwrap_or_default()}</span>
                                            {m.description.clone().filter(|d| !d.is_empty()).map(|d| {
                                                view! { <span class="quiz-desc">{d}</span> }
                                            })}
                                            <div class="quiz-chips">
                                                {stage_label(m.target_stage.as_deref()).map(|s| {
                                                    view! { <Badge tone=BadgeTone::Neutral>{s}</Badge> }
                                                })}
                                                {m.audio_url.clone().filter(|u| !u.is_empty()).map(|_| {
                                                    view! { <Badge tone=BadgeTone::Success>"🎵 صوت"</Badge> }
                                                })}
                                                {m.video_url.clone().filter(|u| !u.is_empty()).map(|_| {
                                                    view! { <Badge tone=BadgeTone::Danger>"🎥 فيديو"</Badge> }
                                                })}
                                                {m.attachment_url.clone().filter(|u| !u.is_empty()).map(|_| {
                                                    view! { <Badge tone=BadgeTone::Info>"📄 مرفق"</Badge> }
                                                })}
                                                {m.content.clone().filter(|c| !c.is_empty()).map(|_| {
                                                    view! { <Badge tone=BadgeTone::Warning>"📝 نص"</Badge> }
                                                })}
                                            </div>
                                        </div>
                                    </div>
                                    {m.audio_url.clone().filter(|u| !u.is_empty()).map(|src| {
                                        view! {
                                            <crate::ui::audio_player::AudioPlayer
                                                src=src
                                                title=m.title.clone().unwrap_or_default()/>
                                        }
                                    })}
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
