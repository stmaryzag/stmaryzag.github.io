//! The taker's active-question screen (split from `taker.rs`): top bar with
//! the per-question/total timer, the QuizStepper progress dots, the current
//! question card (image, audio_identify player, true/false big buttons,
//! choice list, text answer) and the prev/next/submit navigation with the
//! submit confirmation.

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmissionAnswer};

use crate::ui::icon::{Icon, IconName};
use crate::ui::quiz_stepper::QuizStepper;

use super::super::{fmt_mmss, q_audio_url, q_image_url, q_options, q_prompt};

/// The current question screen.
#[component]
pub(super) fn TakerQuestion(
    quiz: Quiz,
    current: RwSignal<usize>,
    answers: RwSignal<std::collections::HashMap<String, QuizSubmissionAnswer>>,
    seconds_left: RwSignal<Option<i64>>,
    timer_label: RwSignal<String>,
    #[prop(default = false)] submitting: bool,
    confirm_open: RwSignal<bool>,
) -> impl IntoView {
    let questions = quiz.questions.clone().unwrap_or_default();
    let total = questions.len().max(1);
    let quiz_title = quiz.title.clone().unwrap_or_default();

    // The count of answered questions (stepper dots + label).
    let answered: RwSignal<usize> = RwSignal::new(0);
    Effect::new(move |_| {
        let n = answers
            .get()
            .values()
            .filter(|a| {
                !a.selected_option_ids.clone().unwrap_or_default().is_empty()
                    || !a.text_answer.clone().unwrap_or_default().is_empty()
            })
            .count();
        answered.set(n);
    });

    // Answer handlers (single family replaces, multiple toggles).
    let select_option = move |(q_kind, q_id, opt_id): (&'static str, String, String)| {
        let answers = answers;
        move |_: leptos::ev::MouseEvent| {
            answers.update(|map| {
                let mut a = map.get(&q_id).cloned().unwrap_or_default();
                a.question_id = Some(q_id.clone());
                let single = matches!(q_kind, "single_choice" | "true_false" | "audio_identify");
                if single {
                    a.selected_option_ids = Some(vec![opt_id.clone()]);
                } else {
                    let mut sel = a.selected_option_ids.clone().unwrap_or_default();
                    if sel.contains(&opt_id) {
                        sel.retain(|x| x != &opt_id);
                    } else {
                        sel.push(opt_id.clone());
                    }
                    a.selected_option_ids = Some(sel);
                }
                map.insert(q_id.clone(), a);
            });
        }
    };
    let set_text = move |q_id: String| {
        let answers = answers;
        move |ev: leptos::ev::Event| {
            let v = event_target_value(&ev);
            answers.update(|map| {
                let mut a = map.get(&q_id).cloned().unwrap_or_default();
                a.question_id = Some(q_id.clone());
                a.text_answer = Some(v);
                map.insert(q_id.clone(), a);
            });
        }
    };

    // Navigation.
    let go_prev = move |_: leptos::ev::MouseEvent| {
        let c = current.get_untracked();
        current.set(c.saturating_sub(1));
    };
    let go_next = move |_: leptos::ev::MouseEvent| {
        let c = current.get_untracked();
        current.set((c + 1).min(total - 1));
    };

    view! {
        // top bar: title + timer chip
        <div class="dd-card reveal qt-topbar">
            <div class="qt-title-block">
                <h1 class="qt-title">{quiz_title}</h1>
                <span class="text-dim fs-12">
                    {move || format!("السؤال {} من {}", current.get() + 1, total)}
                </span>
            </div>
            {move || {
                seconds_left.get().map(|s| {
                    let danger = s <= 10;
                    view! {
                        <div class=if danger { "qt-timer danger" } else { "qt-timer" } dir="ltr">
                            <Icon name=IconName::Clock size=16/>
                            <span class="ltr-token">{fmt_mmss(s)}</span>
                            {(!timer_label.get().is_empty()).then(|| {
                                view! { <span class="qt-timer-label">{timer_label.get()}</span> }
                            })}
                        </div>
                    }
                })
            }}
        </div>
        <QuizStepper total=total answered=answered/>
        // the active question card
        {move || {
            let idx = current.get().min(total - 1);
            let q = questions[idx].clone();
            let kind = q.kind();
            let q_id = q.question_id().unwrap_or_default().to_string();
            let prompt = q_prompt(&q);
            let image = q_image_url(&q);
            let audio = q_audio_url(&q);
            let opts = q_options(&q);
            let points = q.points();
            let selected: Vec<String> = answers
                .get()
                .get(&q_id)
                .and_then(|a| a.selected_option_ids.clone())
                .unwrap_or_default();
            let text_val = answers
                .get()
                .get(&q_id)
                .and_then(|a| a.text_answer.clone())
                .unwrap_or_default();
            view! {
                <div class="dd-card reveal qt-question">
                    <h2 class="qt-prompt">
                        <span class="qt-prompt-num ltr-token">{format!("{}.", idx + 1)}</span>
                        {prompt}
                    </h2>
                    // optional image
                    {(!image.is_empty()).then(|| {
                        view! { <img class="qt-image" src=image alt="صورة السؤال"/> }
                    })}
                    // audio player (audio_identify)
                    {(kind == "audio_identify" && !audio.is_empty()).then(|| {
                        view! {
                            <div class="qt-audio">
                                <Icon name=IconName::Music size=16/>
                                <span class="qt-audio-hint">"استمع للمقطع الصوتي"</span>
                            </div>
                            <crate::ui::audio_player::AudioPlayer src=audio
                                title="مقطع اللحن"/>
                        }
                    })}
                    // true/false big buttons
                    {(kind == "true_false").then({
                        let opts_tf = opts.clone();
                        let sel_tf = selected.clone();
                        let q_id_tf = q_id.clone();
                        move || {
                        view! {
                            <div class="qt-tf-grid">
                                {opts_tf.into_iter().map(|opt| {
                                    let opt_id = opt.id.clone().unwrap_or_default();
                                    let opt_text = opt.text.clone().unwrap_or_default();
                                    let is_true = opt_id == "opt_true";
                                    let chosen = sel_tf.contains(&opt_id);
                                    view! {
                                        <button type="button"
                                            class=match (chosen, is_true) {
                                                (true, true) => "qt-tf-btn chosen true",
                                                (true, false) => "qt-tf-btn chosen false",
                                                _ => "qt-tf-btn",
                                            }
                                            on:click=select_option((kind, q_id_tf.clone(), opt_id.clone()))>
                                            {if is_true {
                                                view! { <Icon name=IconName::Check size=26/> }
                                            } else {
                                                view! { <Icon name=IconName::X size=26/> }
                                            }}
                                            <span>{opt_text}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }
                    }})}
                    // choice options (single/multiple/audio_identify)
                    {(kind != "true_false" && kind != "text_short" && !opts.is_empty()).then({
                        let opts_ch = opts.clone();
                        let sel_ch = selected.clone();
                        let q_id_ch = q_id.clone();
                        let multi = kind == "multiple_choice";
                        move || {
                        view! {
                            <div class="qt-options">
                                {opts_ch.into_iter().map(|opt| {
                                    let opt_id = opt.id.clone().unwrap_or_default();
                                    let opt_text = opt.text.clone().unwrap_or_default();
                                    let chosen = sel_ch.contains(&opt_id);
                                    view! {
                                        <button type="button"
                                            class=if chosen { "qt-option chosen" } else { "qt-option" }
                                            on:click=select_option((kind, q_id_ch.clone(), opt_id.clone()))>
                                            <span>{opt_text}</span>
                                            <span class=if multi { "qt-check box" } else { "qt-check" }>
                                                {chosen.then(|| view! { <Icon name=IconName::Check size=13/> })}
                                            </span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }
                    }})}
                    // text answer
                    {(kind == "text_short").then({
                        let text_val = text_val.clone();
                        let q_id_txt = q_id.clone();
                        move || {
                        view! {
                            <input class="input qt-text-input" placeholder="اكتب إجابتك هنا..."
                                prop:value=text_val
                                on:input=set_text(q_id_txt)/>
                        }
                    }})}
                    <span class="text-dim fs-12">{format!("{points} درجة لهذا السؤال")}</span>
                </div>
            }
        }}
        // navigation
        <div class="qt-nav">
            <button type="button" class="btn btn-ghost"
                disabled=move || current.get() == 0
                on:click=go_prev>
                "السابق"
            </button>
            {move || {
                if current.get() == total - 1 {
                    view! {
                        <button type="button" class="btn btn-primary" disabled=submitting
                            on:click=move |_: leptos::ev::MouseEvent| confirm_open.set(true)>
                            <Icon name=IconName::Check size=16/>
                            "تسليم الاختبار"
                        </button>
                    }.into_any()
                } else {
                    view! {
                        <button type="button" class="btn btn-primary" on:click=go_next>
                            "التالي"
                            <Icon name=IconName::ChevronLeft size=16/>
                        </button>
                    }.into_any()
                }
            }}
        </div>
    }
}
