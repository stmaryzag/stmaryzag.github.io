//! Taker timer machinery (split from `taker.rs`): the shared `TickState`
//! bundle, the 1-second tick chain (TAKER_TICK — Drop cancels, re-arm
//! swaps), the expiry auto-submit (forced — no confirm) and the manual
//! submit task. The submit write path itself lives in `acts.rs`.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;

use stmary_core::model::quiz::{Quiz, QuizSubmission, QuizSubmissionAnswer};

use crate::store::auth::AuthStore;
use crate::store::toasts::Toasts;

use super::acts::submit_quiz;
use super::{PHASE_RESULTS, PHASE_TAKING};

thread_local! {
    /// The active 1-second tick chain (Drop cancels; re-arm swaps it).
    pub(super) static TAKER_TICK: RefCell<Option<gloo_timers::callback::Timeout>> =
        const { RefCell::new(None) };
}

/// Everything the tick chain needs (signals are Copy).
#[derive(Clone, Copy)]
pub(super) struct TickState {
    pub(super) phase: RwSignal<u8>,
    pub(super) seconds_left: RwSignal<Option<i64>>,
    pub(super) submitting: RwSignal<bool>,
    pub(super) busy_submit: RwSignal<bool>,
    pub(super) quiz: RwSignal<Option<Quiz>>,
    pub(super) answers: RwSignal<HashMap<String, QuizSubmissionAnswer>>,
    pub(super) auth: AuthStore,
    pub(super) toasts: Toasts,
    pub(super) result: RwSignal<Option<QuizSubmission>>,
    pub(super) confetti: RwSignal<bool>,
}

/// One tick: decrement, auto-submit at zero, else schedule the next.
pub(super) fn arm_tick(left: i64, st: TickState) {
    let tick = gloo_timers::callback::Timeout::new(1000, move || {
        if st.phase.get() != PHASE_TAKING {
            return;
        }
        let next = left - 1;
        st.seconds_left.set(Some(next.max(0)));
        if next <= 0 {
            // Timer expiry auto-submits (forced — no confirm).
            if st.submitting.get() || st.busy_submit.get() {
                return;
            }
            st.busy_submit.set(true);
            let st2 = st;
            leptos::task::spawn_local(async move {
                if let Some(q) = st2.quiz.get_untracked() {
                    match submit_quiz(&q, &st2.auth, st2.toasts, &st2.answers.get_untracked()).await
                    {
                        Ok(sub) => {
                            st2.result.set(Some(sub.clone()));
                            if sub.passed == Some(true) {
                                st2.confetti.set(true);
                            }
                            st2.phase.set(PHASE_RESULTS);
                        }
                        Err(e) => st2
                            .toasts
                            .error(format!("حدث خطأ أثناء حفظ نتيجتك: {}", e.arabic())),
                    }
                }
                st2.busy_submit.set(false);
            });
            return;
        }
        arm_tick(next, st);
    });
    TAKER_TICK.with(|t| *t.borrow_mut() = Some(tick));
}

/// The shared submit task (manual + expiry paths).
pub(super) fn run_submit(st: TickState) {
    if st.submitting.get() || st.busy_submit.get() {
        return;
    }
    st.submitting.set(true);
    leptos::task::spawn_local(async move {
        if let Some(q) = st.quiz.get_untracked() {
            match submit_quiz(&q, &st.auth, st.toasts, &st.answers.get_untracked()).await {
                Ok(sub) => {
                    st.result.set(Some(sub.clone()));
                    if sub.passed == Some(true) {
                        st.confetti.set(true); // live fireConfetti(80)
                    }
                    st.phase.set(PHASE_RESULTS);
                }
                Err(e) => st
                    .toasts
                    .error(format!("حدث خطأ أثناء حفظ نتيجتك: {}", e.arabic())),
            }
        }
        st.submitting.set(false);
        st.busy_submit.set(false);
    });
}
