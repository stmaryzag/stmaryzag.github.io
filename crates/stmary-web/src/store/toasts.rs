//! Toast store — queue max 3, dedupe, Arabic messages (plan §8.2 Toast).
//! Award toasts are sticky (no auto-dismiss).

use leptos::prelude::*;

const MAX_TOASTS: usize = 3;
const AUTO_DISMISS_MS: u32 = 3800;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Success,
    Error,
    Info,
    Award,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
    pub sticky: bool,
}

#[derive(Clone, Copy)]
pub struct Toasts {
    pub list: RwSignal<Vec<Toast>>,
    next_id: RwSignal<u64>,
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            list: RwSignal::new(Vec::new()),
            next_id: RwSignal::new(1),
        }
    }

    /// Pushes a toast (deduped by kind+message; capped at 3 — oldest
    /// non-sticky is evicted first).
    pub fn push(&self, kind: ToastKind, message: impl Into<String>) {
        let message = message.into();
        let sticky = kind == ToastKind::Award;
        let mut id = 0u64;
        self.list.update(|list| {
            // Dedupe: the same kind+message is already queued — skip it.
            if list.iter().any(|t| t.kind == kind && t.message == message) {
                return;
            }
            if list.len() >= MAX_TOASTS {
                if let Some(pos) = list.iter().position(|t| !t.sticky) {
                    list.remove(pos);
                }
            }
            id = self.next_id.get();
            self.next_id.update(|n| *n += 1);
            list.push(Toast {
                id,
                kind,
                message: message.clone(),
                sticky,
            });
        });
        if id != 0 && !sticky {
            let list = self.list;
            gloo_timers::callback::Timeout::new(AUTO_DISMISS_MS, move || {
                list.update(|l| l.retain(|t| t.id != id));
            })
            .forget();
        }
    }

    pub fn success(&self, message: impl Into<String>) {
        self.push(ToastKind::Success, message);
    }

    pub fn error(&self, message: impl Into<String>) {
        self.push(ToastKind::Error, message);
    }

    pub fn info(&self, message: impl Into<String>) {
        self.push(ToastKind::Info, message);
    }

    /// Sticky award toast (gold styling; dismissed manually).
    pub fn award(&self, message: impl Into<String>) {
        self.push(ToastKind::Award, message);
    }

    pub fn dismiss(&self, id: u64) {
        self.list.update(|l| l.retain(|t| t.id != id));
    }
}

impl Default for Toasts {
    fn default() -> Self {
        Self::new()
    }
}
