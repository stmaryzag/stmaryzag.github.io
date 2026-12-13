//! Study material card (split from `study.rs`): subject/group badges, title,
//! description, target-stage chip, media markers, the inline shared-audio
//! block (play/pause + seek + download), the notes accordion, attachment and
//! video links, and the staff edit/delete actions.

use leptos::prelude::*;

use stmary_core::model::study::StudyMaterial;

use crate::store::group::GroupStore;
use crate::ui::icon::{Icon, IconName};

use super::audio::AudioBus;
use super::subject_meta;

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Label shown for the material's khorus badge.
fn group_label(groups: &GroupStore, gid: Option<&str>) -> String {
    match gid {
        None | Some("all") => "عام لكل الخوارس".to_string(),
        Some(g) => groups
            .find(g)
            .and_then(|x| x.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "خورس".to_string()),
    }
}

/// One material card.
#[component]
pub(crate) fn StudyCard(
    material: StudyMaterial,
    #[prop(default = 0)] index: usize,
    bus: AudioBus,
    groups: GroupStore,
    #[prop(default = false)] is_staff: bool,
    editing: RwSignal<Option<StudyMaterial>>,
    modal_open: RwSignal<bool>,
    pending_del: RwSignal<Option<StudyMaterial>>,
    confirm_open: RwSignal<bool>,
) -> impl IntoView {
    let id = material.id.clone().unwrap_or_default();
    let (name, icon) = material
        .subject
        .map(subject_meta)
        .unwrap_or(("مواد أخرى", "📚"));
    let label = group_label(&groups, material.group_id.as_deref());
    let audio_url = material.audio_url.clone().unwrap_or_default();
    let has_audio = !audio_url.is_empty();
    let expanded: RwSignal<bool> = RwSignal::new(false);

    // Staff edit/delete.
    let on_edit = {
        let material = material.clone();
        move |_: leptos::ev::MouseEvent| {
            editing.set(Some(material.clone()));
            modal_open.set(true);
        }
    };
    let on_delete = {
        let material = material.clone();
        let id2 = id.clone();
        move |_: leptos::ev::MouseEvent| {
            // Stop the shared player if THIS material is playing.
            if bus.item.get() == id2 {
                bus.stop();
            }
            pending_del.set(Some(material.clone()));
            confirm_open.set(true);
        }
    };

    // Shared-audio controls.
    let seek = move |ev: leptos::ev::Event| {
        let v: f64 = event_target_value(&ev).parse().unwrap_or(0.0);
        bus.seek(v);
    };

    view! {
        <article class="dd-card reveal study-card sty-card" style=format!(
            "animation-delay: {}ms",
            (index.min(9)) * 40
        )>
            // subject + khorus badges
            <div class="sty-badges">
                <span class="badge badge-neutral">{format!("{icon} {name}")}</span>
                <span class="badge badge-info">{label}</span>
            </div>
            <h3 class="sty-title">{material.title.clone().unwrap_or_default()}</h3>
            {material.description.clone().filter(|d| !d.is_empty()).map(|d| {
                view! { <p class="sty-desc">{d}</p> }
            })}
            // target stage chip
            {material.target_stage.clone().filter(|s| !s.is_empty()).map(|s| {
                view! { <span class="badge badge-warning">"✨ " {s}</span> }
            })}
            // media markers
            <div class="sty-media-marks">
                {has_audio.then(|| view! { <span title="تسجيل صوتي">"🎧"</span> })}
                {material.video_url.clone().filter(|v| !v.is_empty()).map(|_| {
                    view! { <span title="فيديو">"🎥"</span> }
                })}
                {material.attachment_url.clone().filter(|a| !a.is_empty()).map(|_| {
                    view! { <span title="ملف مرفق">"📄"</span> }
                })}
                {material.content.clone().filter(|c| !c.is_empty()).map(|_| {
                    view! { <span title="ملاحظات نصية">"📝"</span> }
                })}
            </div>
            // inline audio player (shared element)
            {has_audio.then(move || {
                let (id_a, id_b, id_c, id_d, id_e) = (
                    id.clone(),
                    id.clone(),
                    id.clone(),
                    id.clone(),
                    id.clone(),
                );
                let (url_a, url_b) = (audio_url.clone(), audio_url.clone());
                view! {
                    <div class="sty-audio">
                        <button type="button" class="sty-audio-btn"
                            aria-label=move || if bus.playing.get() { "إيقاف" } else { "تشغيل" }
                            on:click=move |_| {
                                let (id3, url) = (id_a.clone(), url_a.clone());
                                bus.toggle(&id3, &url);
                            }>
                            {move || {
                                let is_current = bus.item.get() == id_b;
                                if is_current && bus.playing.get() {
                                    view! { <Icon name=IconName::Pause size=18/> }
                                } else {
                                    view! { <Icon name=IconName::Play size=18/> }
                                }
                            }}
                        </button>
                        <div class="sty-audio-body">
                            <span class="sty-audio-title">
                                {move || if bus.item.get() == id_c { "جاري التشغيل" } else { "تسجيل صوتي" }}
                            </span>
                            <span class="sty-audio-time ltr-token">
                                {move || {
                                    if bus.item.get() == id_e {
                                        format!(
                                            "{} / {}",
                                            fmt_time(bus.progress.get()),
                                            fmt_time(bus.duration.get())
                                        )
                                    } else {
                                        "اضغط للتشغيل".to_string()
                                    }
                                }}
                            </span>
                        </div>
                        <a class="sty-audio-dl" href=url_b target="_blank" rel="noreferrer"
                            title="تحميل المقطع الصوتي" aria-label="تحميل المقطع الصوتي">
                            <Icon name=IconName::Download size=16/>
                        </a>
                        {move || {
                            (bus.item.get() == id_d).then(|| {
                                view! {
                                    <input type="range" class="sty-seek ltr-token"
                                        min="0"
                                        max=move || bus.duration.get().round().to_string()
                                        step="0.1"
                                        aria-label="شريط التقدم"
                                        prop:value=move || bus.progress.get().to_string()
                                        on:input=seek/>
                                }
                            })
                        }}
                    </div>
                }
            })}
            // notes accordion
            {material.content.clone().filter(|c| !c.is_empty()).map(|content| {
                view! {
                    <div class="sty-notes">
                        <button type="button" class="sty-notes-toggle"
                            on:click=move |_| expanded.set(!expanded.get())>
                            <span>"📖 عرض الملاحظات"</span>
                            <span class="text-dim">{move || if expanded.get() { "إخفاء" } else { "إظهار" }}</span>
                        </button>
                        {move || expanded.get().then(|| {
                            view! { <pre class="sty-notes-body">{content.clone()}</pre> }
                        })}
                    </div>
                }
            })}
            // attachment + video links
            <div class="sty-links">
                {material.attachment_url.clone().filter(|a| !a.is_empty()).map(|href| {
                    view! {
                        <a class="sty-link" href=href target="_blank" rel="noreferrer">
                            <Icon name=IconName::Download size=14/>
                            "تحميل الملف"
                        </a>
                    }
                })}
                {material.video_url.clone().filter(|v| !v.is_empty()).map(|href| {
                    view! {
                        <a class="sty-link video" href=href target="_blank" rel="noreferrer">
                            "🎥 مشاهدة الفيديو"
                            <Icon name=IconName::ExternalLink size=14/>
                        </a>
                    }
                })}
            </div>
            // footer: creator + staff actions
            <div class="sty-footer">
                <span class="text-dim">
                    {format!("بواسطة: {}", material.created_by_name.clone().unwrap_or_else(|| "الخادم".into()))}
                </span>
                {is_staff.then(|| {
                    view! {
                        <span class="sty-admin">
                            <button type="button" class="adm-icon-btn" title="تعديل"
                                on:click=on_edit>
                                <Icon name=IconName::Pencil size=14/>
                            </button>
                            <button type="button" class="adm-icon-btn danger" title="حذف"
                                on:click=on_delete>
                                <Icon name=IconName::Trash2 size=14/>
                            </button>
                        </span>
                    }
                })}
            </div>
        </article>
    }
    .into_any()
}
