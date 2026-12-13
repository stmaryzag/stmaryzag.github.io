//! QuizStepper — answered-dots progress rail (plan §8.2; quiz taker stage E1).
//! `answered` is the live count of answered questions out of `total`.

use leptos::prelude::*;

#[component]
pub fn QuizStepper(total: usize, answered: RwSignal<usize>) -> impl IntoView {
    view! {
        <div class="quiz-stepper" role="progressbar">
            <span class="stepper-dots" aria-hidden="true">
                {(0..total)
                    .map(|i| {
                        let answered2 = answered;
                        view! {
                            <span
                                class=move || {
                                    let a = answered2.get();
                                    if i < a {
                                        "step-dot answered"
                                    } else if i == a {
                                        "step-dot current"
                                    } else {
                                        "step-dot"
                                    }
                                }
                            />
                        }
                    })
                    .collect::<Vec<_>>()}
            </span>
            <span class="stepper-count ltr-token">
                {move || format!("{}/{}", answered.get(), total)}
            </span>
        </div>
    }
}
