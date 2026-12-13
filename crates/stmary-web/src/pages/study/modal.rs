//! Study create/edit modal (split from `study.rs`): live field set (subject,
//! title, description, content, audioUrl + inline preview, attachmentUrl,
//! videoUrl, targetStage) + the plan-mandated `order` field. Create writes
//! addDoc with createdBy/createdByName/createdAt; edit updates the base
//! fields + updatedAt (updateDoc semantics).

use leptos::prelude::*;

use stmary_core::model::study::{StudyMaterial, StudySubject};

use crate::interop;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::modal::Modal;

/// The draft the modal edits (empty defaults = create mode).
fn empty_draft() -> StudyMaterial {
    StudyMaterial {
        subject: Some(StudySubject::Hymns),
        group_id: Some("all".into()),
        ..StudyMaterial::default()
    }
}

fn subject_key(s: StudySubject) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "hymns".into())
}

fn subject_from_key(key: &str) -> StudySubject {
    serde_json::from_value(serde_json::Value::String(key.to_string()))
        .unwrap_or(StudySubject::Hymns)
}

/// The save write path (shared by the form submit and the save button —
/// all state handles are `Copy`, so one plain fn serves both closures).
fn do_save(
    busy: RwSignal<bool>,
    draft: RwSignal<StudyMaterial>,
    editing: RwSignal<Option<StudyMaterial>>,
    auth: crate::store::auth::AuthStore,
    toasts: Toasts,
    open: RwSignal<bool>,
) {
    if busy.get() {
        return;
    }
    let d = draft.get_untracked();
    if d.title.clone().unwrap_or_default().trim().is_empty() {
        toasts.error("الرجاء إدخال عنوان للمادة.");
        return;
    }
    let user = auth.user.get_untracked();
    let creator_id = user
        .as_ref()
        .and_then(|u| u.id.clone())
        .unwrap_or_else(|| "unknown".into());
    let creator_name = user
        .and_then(|u| {
            u.full_name
                .clone()
                .filter(|n| !n.is_empty())
                .or_else(|| u.username.clone())
        })
        .unwrap_or_else(|| "الخادم المسؤول".into());
    let is_edit = editing.get_untracked().is_some();
    let path_id = editing
        .get_untracked()
        .and_then(|m| m.id.clone())
        .unwrap_or_default();
    let mut doc = serde_json::json!({
        "title": d.title.clone().unwrap_or_default().trim(),
        "description": d.description.clone().unwrap_or_default().trim(),
        "subject": d.subject,
        "groupId": d.group_id.clone().unwrap_or_else(|| "all".into()),
        "audioUrl": d.audio_url.clone().unwrap_or_default().trim(),
        "attachmentUrl": d.attachment_url.clone().unwrap_or_default().trim(),
        "videoUrl": d.video_url.clone().unwrap_or_default().trim(),
        "content": d.content.clone().unwrap_or_default().trim(),
        "targetStage": d.target_stage.clone().unwrap_or_default().trim(),
        "order": d.order.unwrap_or(0),
    });
    busy.set(true);
    leptos::task::spawn_local(async move {
        let result = if is_edit {
            if let Some(map) = doc.as_object_mut() {
                map.insert("updatedAt".into(), serde_json::json!(interop::now_iso()));
            }
            interop::update_fields(&format!("study_materials/{path_id}"), doc).await
        } else {
            if let Some(map) = doc.as_object_mut() {
                map.insert("createdBy".into(), serde_json::json!(creator_id));
                map.insert("createdByName".into(), serde_json::json!(creator_name));
                map.insert("createdAt".into(), serde_json::json!(interop::now_iso()));
            }
            interop::add_doc("study_materials", doc).await.map(|_| ())
        };
        match result {
            Ok(()) => toasts.success(if is_edit {
                "تم تحديث المادة بنجاح ✨"
            } else {
                "تمت إضافة المادة بنجاح ✨"
            }),
            Err(e) => toasts.error(format!("حدث خطأ أثناء حفظ المادة: {}", e.arabic())),
        }
        busy.set(false);
        open.set(false);
    });
}

#[component]
pub(crate) fn StudyModal(
    open: RwSignal<bool>,
    editing: RwSignal<Option<StudyMaterial>>,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let draft: RwSignal<StudyMaterial> = RwSignal::new(empty_draft());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let preview: RwSignal<bool> = RwSignal::new(false);

    // Opening resets the draft from the editing item (or empty defaults).
    Effect::new(move |prev: Option<bool>| {
        let is_open = open.get();
        if is_open && prev != Some(true) {
            draft.set(editing.get().unwrap_or_else(empty_draft));
            preview.set(false);
        }
        is_open
    });

    // Field setters (draft updated in place — the edit-dialog pattern).
    let set_field = |f: fn(&mut StudyMaterial, String)| {
        move |ev: leptos::ev::Event| {
            let v = event_target_value(&ev);
            draft.update(|d| f(d, v));
        }
    };
    let set_title = set_field(|d, v| d.title = Some(v));
    let set_desc = set_field(|d, v| d.description = Some(v));
    let set_subject = move |ev: leptos::ev::Event| {
        let v = event_target_value(&ev);
        draft.update(|d| d.subject = Some(subject_from_key(&v)));
    };
    let set_group = set_field(|d, v| d.group_id = Some(v));
    let set_audio = set_field(|d, v| d.audio_url = Some(v));
    let set_attachment = set_field(|d, v| d.attachment_url = Some(v));
    let set_video = set_field(|d, v| d.video_url = Some(v));
    let set_stage = set_field(|d, v| d.target_stage = Some(v));
    let set_content = set_field(|d, v| d.content = Some(v));
    let set_order = move |ev: leptos::ev::Event| {
        let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(0);
        draft.update(|d| d.order = Some(v));
    };
    let toggle_preview = move |_: leptos::ev::MouseEvent| {
        if draft
            .get_untracked()
            .audio_url
            .clone()
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            toasts.error("أدخل رابط المقطع الصوتي أولاً للمعاينة.");
            return;
        }
        preview.set(!preview.get_untracked());
    };

    // Save: create (addDoc) or edit (updateDoc base fields + updatedAt).
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        do_save(busy, draft, editing, auth, toasts, open);
    };
    let click_save = move |_: leptos::ev::MouseEvent| {
        do_save(busy, draft, editing, auth, toasts, open);
    };

    let is_edit = move || editing.get().is_some();
    view! {
        <Modal open=open>
            <form class="modal-content" on:submit=submit>
                <h3 class="modal-title">
                    {move || if is_edit() { "تعديل المادة الدراسية" } else { "إضافة مادة دراسية جديدة" }}
                </h3>
                <label class="req-label">
                    <span>"عنوان المادة *"</span>
                    <input class="input" placeholder="مثال: لحن إبؤورو، مرد الإنجيل، طقس دورة البخور…"
                        prop:value=move || draft.get().title.clone().unwrap_or_default()
                        on:input=set_title/>
                </label>
                <div class="grid-2">
                    <label class="req-label">
                        <span>"التصنيف"</span>
                        <select class="select"
                            prop:value=move || {
                                subject_key(draft.get().subject.unwrap_or(StudySubject::Hymns))
                            }
                            on:change=set_subject>
                            {StudySubject::ALL.iter().map(|s| {
                                let (name, icon) = super::subject_meta(*s);
                                let key = subject_key(*s);
                                view! { <option value=key>{format!("{icon} {name}")}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="req-label">
                        <span>"الخورس المستهدف"</span>
                        <select class="select"
                            prop:value=move || draft.get().group_id.clone().unwrap_or_default()
                            on:change=set_group>
                            <option value="all">"عام لكل الخوارس"</option>
                            {groups.groups.get().into_iter().map(|g| {
                                let id = g.id.clone().unwrap_or_default();
                                view! { <option value=id>{g.name.clone().unwrap_or_default()}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                </div>
                <label class="req-label">
                    <span>"الوصف"</span>
                    <textarea class="input" rows="2" placeholder="وصف مختصر للمادة وملاحظات الحفظ…"
                        prop:value=move || draft.get().description.clone().unwrap_or_default()
                        on:input=set_desc></textarea>
                </label>
                <label class="req-label">
                    <span>"رابط التسجيل الصوتي (MP3)"</span>
                    <div class="flex gap-2">
                        <input class="input ltr-token" dir="ltr" placeholder="https://…/hymn.mp3"
                            prop:value=move || draft.get().audio_url.clone().unwrap_or_default()
                            on:input=set_audio/>
                        <button type="button" class="btn btn-soft" on:click=toggle_preview>
                            "معاينة"
                        </button>
                    </div>
                    {move || preview.get().then(|| {
                        let url = draft.get().audio_url.clone().unwrap_or_default();
                        view! { <audio class="sty-preview" controls src=url></audio> }
                    })}
                </label>
                <div class="grid-2">
                    <label class="req-label">
                        <span>"رابط الملف المرفق (PDF)"</span>
                        <input class="input ltr-token" dir="ltr" placeholder="https://…/notes.pdf"
                            prop:value=move || draft.get().attachment_url.clone().unwrap_or_default()
                            on:input=set_attachment/>
                    </label>
                    <label class="req-label">
                        <span>"رابط الفيديو (YouTube)"</span>
                        <input class="input ltr-token" dir="ltr" placeholder="https://youtube.com/…"
                            prop:value=move || draft.get().video_url.clone().unwrap_or_default()
                            on:input=set_video/>
                    </label>
                </div>
                <div class="grid-2">
                    <label class="req-label">
                        <span>"المرحلة المستهدفة (اختياري)"</span>
                        <input class="input" placeholder="مثال: مرحلة الابتدائي، أو همه معينة…"
                            prop:value=move || draft.get().target_stage.clone().unwrap_or_default()
                            on:input=set_stage/>
                    </label>
                    <label class="req-label">
                        <span>"الترتيب"</span>
                        <input class="input ltr-token" type="number" min="0"
                            prop:value=move || draft.get().order.unwrap_or(0).to_string()
                            on:input=set_order/>
                    </label>
                </div>
                <label class="req-label">
                    <span>"نص الملاحظات / كلمات اللحن / الهزات"</span>
                    <textarea class="input" rows="5"
                        placeholder="اكتب كلمات اللحن أو النص القبطي أو الهزات هنا ليقرأها الشماس مباشرة…"
                        prop:value=move || draft.get().content.clone().unwrap_or_default()
                        on:input=set_content></textarea>
                </label>
                <div class="confirm-actions">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>
                        "إلغاء"
                    </button>
                    <button type="button" class="btn btn-primary" disabled=move || busy.get()
                        on:click=click_save>
                        {move || if is_edit() { "حفظ التعديلات" } else { "نشر المادة" }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}
