//! One question editor card (split from `builder.rs`): type select + move /
//! delete controls, timer/points inputs, prompt, image/audio URLs, the
//! options grid with correct-marking (radio for single-family, checkbox for
//! multiple), the text-short correct answer and the explanation field.
//! The card receives the question's own `QSignals` — typing only touches
//! those signals, never the outer list (no focus-loss re-render).

use leptos::prelude::*;

use stmary_core::model::quiz::QuizOption;

use crate::ui::icon::{Icon, IconName};

use super::super::new_id;
use super::questions::{QDraft, QKind, QSignals};

/// One question card.
#[component]
pub(super) fn QuestionCard(
    qs: QSignals,
    #[prop(default = 0)] index: usize,
    remove: Box<dyn Fn()>,
    move_up: Box<dyn Fn()>,
    move_down: Box<dyn Fn()>,
    toasts: crate::store::toasts::Toasts,
) -> impl IntoView {
    // --- header controls ---
    let base_id = qs.id.clone();
    let change_kind = move |ev: leptos::ev::Event| {
        let key = event_target_value(&ev);
        qs.kind.set(QKind::from_key(&key));
        // Live handleChangeType: blank of the new kind, common fields kept.
        let mut blank = QDraft::blank(QKind::from_key(&key));
        blank.id = base_id.clone();
        blank.prompt = qs.prompt.get_untracked();
        blank.points = qs.points.get_untracked();
        blank.timer = qs.timer.get_untracked();
        blank.explanation = qs.explanation.get_untracked();
        blank.image_url = qs.image_url.get_untracked();
        let next = QSignals::from(&blank);
        qs.options.set(next.options.get_untracked());
        qs.correct.set(next.correct.get_untracked());
        qs.correct_text.set(next.correct_text.get_untracked());
    };
    let set_prompt = move |ev: leptos::ev::Event| {
        qs.prompt.set(event_target_value(&ev));
    };
    let set_image = move |ev: leptos::ev::Event| {
        qs.image_url.set(event_target_value(&ev));
    };
    let set_audio = move |ev: leptos::ev::Event| {
        qs.audio_url.set(event_target_value(&ev));
    };
    let set_explanation = move |ev: leptos::ev::Event| {
        qs.explanation.set(event_target_value(&ev));
    };
    let set_timer = move |ev: leptos::ev::Event| {
        let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(0);
        qs.timer.set(v);
    };
    let set_points = move |ev: leptos::ev::Event| {
        let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(1);
        qs.points.set(v);
    };
    let set_correct_text = move |ev: leptos::ev::Event| {
        qs.correct_text.set(event_target_value(&ev));
    };

    // --- option mutations (free fns — every call a fresh handler, so the
    // reactive re-renders never move a shared closure out of their env) ---

    let qs_prompt = qs.clone();
    let qs_image = qs.clone();
    let qs_audio = qs.clone();
    let qs_text = qs.clone();
    let qs_expl = qs.clone();
    let qs_kind = qs.clone();
    let qs_hint = qs.clone();
    view! {
        <div class="dd-card reveal qb-question">
            // header: number + type select + timer/points + move/delete
            <div class="qb-q-head">
                <div class="flex gap-2 items-center">
                    <span class="qb-q-num">{index + 1}</span>
                    <select class="select qb-q-type" on:change=change_kind>
                        {QKind::ALL.iter().map(|k| {
                            let key = k.key();
                            let (label, _, _) = k.meta();
                            let qs_k = qs_kind.clone();
                            view! {
                                <option value=key selected=move || qs_k.kind.get() == *k>
                                    {label}
                                </option>
                            }
                        }).collect_view()}
                    </select>
                </div>
                <div class="flex gap-2 items-center">
                    <label class="qb-mini">
                        <span class="text-dim">"ث"</span>
                        <input class="qb-mini-input ltr-token" type="number" min="0"
                            title="مؤقت السؤال بالثواني (0 = بدون)"
                            prop:value=move || qs.timer.get().to_string()
                            on:input=set_timer/>
                    </label>
                    <label class="qb-mini">
                        <span class="text-dim">"درجة"</span>
                        <input class="qb-mini-input amber ltr-token" type="number" min="1"
                            prop:value=move || qs.points.get().to_string()
                            on:input=set_points/>
                    </label>
                    <button type="button" class="adm-icon-btn" title="تحريك لأعلى" disabled=index == 0
                        on:click=move |_| move_up()>
                        <span class="icon-flip"><Icon name=IconName::ChevronDown size=14/></span>
                    </button>
                    <button type="button" class="adm-icon-btn" title="تحريك لأسفل"
                        on:click=move |_| move_down()>
                        <Icon name=IconName::ChevronDown size=14/>
                    </button>
                    <button type="button" class="adm-icon-btn danger" title="حذف السؤال"
                        on:click=move |_| remove()>
                        <Icon name=IconName::Trash2 size=14/>
                    </button>
                </div>
            </div>
            // prompt
            <textarea class="input qb-prompt" rows="2" placeholder="نص السؤال..."
                prop:value=move || qs_prompt.prompt.get()
                on:input=set_prompt></textarea>
            // audio url (audio_identify only)
            {move || {
                let qs_inner = qs_audio.clone();
                (qs_audio.kind.get() == QKind::Audio).then(move || {
                    view! {
                        <div class="qb-audio-row">
                            <Icon name=IconName::Music size=16/>
                            <input class="input ltr-token" dir="ltr"
                                placeholder="رابط المقطع الصوتي (MP3 URL)"
                                prop:value=move || qs_inner.audio_url.get()
                                on:input=set_audio/>
                        </div>
                    }
                })
            }}
            // image url (all types)
            <div class="qb-image-row">
                <Icon name=IconName::Image size=14/>
                <input class="input ltr-token" dir="ltr" placeholder="رابط صورة للسؤال (اختياري)"
                    prop:value=move || qs_image.image_url.get()
                    on:input=set_image/>
            </div>
            // options grid (non text_short): text input + correct mark +
            // remove — radio semantics for the single family, checkbox for
            // multiple (live options editor).
            {move || {
                let kind = qs.kind.get();
                let qs_opts = qs.clone();
                let qs_add = qs.clone();
                (kind != QKind::Text).then(move || {
                    let single_family =
                        matches!(kind, QKind::Single | QKind::TrueFalse | QKind::Audio);
                    let label: &str = if single_family {
                        "الإجابة الصحيحة (اختر واحدة)"
                    } else {
                        "الإجابات الصحيحة (اختر كل الصحيح)"
                    };
                    view! {
                        <div class="qb-options">
                            <span class="text-dim fs-12">{label}</span>
                            {move || {
                                qs_opts.options.get().into_iter().map(|o| {
                                    let opt_id = o.id.clone().unwrap_or_default();
                                    let opt_text = o.text.clone().unwrap_or_default();
                                    let (qs_a, qs_b, qs_c) = (
                                        qs_opts.clone(),
                                        qs_opts.clone(),
                                        qs_opts.clone(),
                                    );
                                    let (id_a, id_b, id_c) = (
                                        opt_id.clone(),
                                        opt_id.clone(),
                                        opt_id.clone(),
                                    );
                                    view! {
                                        <div class="qb-option-row">
                                            <button type="button" class="qb-correct-btn"
                                                title="تحديد كإجابة صحيحة"
                                                aria-pressed=move || {
                                                    qs_a.correct.get().contains(&id_a).to_string()
                                                }
                                                on:click=toggle_correct_fn(qs_opts.clone(), opt_id.clone())>
                                                <span class=move || {
                                                    let on = qs_b.correct.get().contains(&id_b);
                                                    if on { "qb-mark on" } else if single_family { "qb-mark radio" } else { "qb-mark" }
                                                }>
                                                    {move || {
                                                        qs_c.correct.get().contains(&id_c).then(|| {
                                                            view! { <Icon name=IconName::Check size=12/> }
                                                        })
                                                    }}
                                                </span>
                                            </button>
                                            <input class="input qb-opt-text"
                                                placeholder="نص الخيار…"
                                                prop:value=opt_text.clone()
                                                on:input=set_option_text_fn(qs_opts.clone(), opt_id.clone())/>
                                            <button type="button" class="adm-icon-btn danger"
                                                title="حذف الخيار"
                                                on:click=remove_option_fn(qs_opts.clone(), opt_id.clone(), toasts)>
                                                <Icon name=IconName::X size=14/>
                                            </button>
                                        </div>
                                    }
                                }).collect_view()
                            }}
                            <button type="button" class="qb-add-option"
                                on:click=add_option_fn(qs_add.clone())>
                                <Icon name=IconName::Plus size=14/>
                                "إضافة خيار"
                            </button>
                        </div>
                    }
                })
            }}
            // text-short correct answer
            {move || {
                let qs_inner = qs_text.clone();
                (qs_text.kind.get() == QKind::Text).then(move || {
                    view! {
                        <div class="qb-text-answer">
                            <label class="req-label">
                                <span>"الإجابة النصية الصحيحة (مطابقة تامة)"</span>
                                <input class="input" placeholder="اكتب الإجابة الصحيحة..."
                                    prop:value=move || qs_inner.correct_text.get()
                                    on:input=set_correct_text/>
                            </label>
                        </div>
                    }
                })
            }}
            // explanation
            <label class="req-label">
                <span>"شرح الإجابة (يظهر بعد التسليم - اختياري)"</span>
                <input class="input" placeholder="تفسير أو شرح مختصر للإجابة الصحيحة..."
                    prop:value=move || qs_expl.explanation.get()
                    on:input=set_explanation/>
            </label>
            {move || {
                let (_, short, hint) = qs_hint.kind.get().meta();
                view! { <span class="text-dim fs-12">{format!("{short} — {hint}")}</span> }
            }}
        </div>
    }
}

/// Adds one option row (`خيار N` label, new id).
fn add_option_fn(qs: QSignals) -> impl Fn(leptos::ev::MouseEvent) + 'static {
    move |_| {
        let label = format!("خيار {}", qs.options.get_untracked().len() + 1);
        qs.options.update(|opts| {
            opts.push(QuizOption {
                id: Some(new_id("opt")),
                text: Some(label),
            });
        });
    }
}

/// Toggles `opt_id` in the correct set — radio for the single family,
/// checkbox for multiple (live handleToggleCorrect).
fn toggle_correct_fn(qs: QSignals, opt_id: String) -> impl Fn(leptos::ev::MouseEvent) + 'static {
    move |_| {
        qs.correct.update(|correct| {
            let single_family = matches!(
                qs.kind.get_untracked(),
                QKind::Single | QKind::TrueFalse | QKind::Audio
            );
            if single_family {
                *correct = vec![opt_id.clone()];
            } else if correct.contains(&opt_id) {
                correct.retain(|x| x != &opt_id);
            } else {
                correct.push(opt_id.clone());
            }
        });
    }
}

/// Removes one option (min 2 kept; correct falls back to the first).
fn remove_option_fn(
    qs: QSignals,
    opt_id: String,
    toasts: crate::store::toasts::Toasts,
) -> impl Fn(leptos::ev::MouseEvent) + 'static {
    move |_| {
        let mut opts = qs.options.get_untracked();
        if opts.len() <= 2 {
            toasts.error("يجب أن يتوفر خياران على الأقل");
            return;
        }
        opts.retain(|o| o.id.as_deref() != Some(opt_id.as_str()));
        let mut correct = qs.correct.get_untracked();
        correct.retain(|x| x != &opt_id);
        if correct.is_empty() {
            // Live keeps one correct: first remaining option.
            if let Some(id) = opts.first().and_then(|o| o.id.clone()) {
                correct = vec![id];
            }
        }
        qs.options.set(opts);
        qs.correct.set(correct);
    }
}

/// Sets one option's text (input identity not needed — id match only).
fn set_option_text_fn(qs: QSignals, opt_id: String) -> impl Fn(leptos::ev::Event) + 'static {
    move |ev| {
        let v = event_target_value(&ev);
        qs.options.update(|opts| {
            for o in opts {
                if o.id.as_deref() == Some(opt_id.as_str()) {
                    o.text = Some(v.clone());
                }
            }
        });
    }
}
