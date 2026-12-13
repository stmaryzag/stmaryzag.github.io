//! The study page's SINGLE shared `<audio>` element + its control bus
//! (StudyMaterials.tsx parity: only one material plays at a time — starting
//! another resets the previous one). The element is looked up by DOM id on
//! every control call, so no element-handle timing exists.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::store::toasts::Toasts;

/// The singleton audio element id (`study.rs` renders exactly one).
const AUDIO_ID: &str = "study-audio";

/// Shared player state — `item` is the playing material id ("" = none).
#[derive(Clone, Copy)]
pub(crate) struct AudioBus {
    pub item: RwSignal<String>,
    pub playing: RwSignal<bool>,
    pub progress: RwSignal<f64>,
    pub duration: RwSignal<f64>,
}

impl AudioBus {
    pub(crate) fn new() -> Self {
        Self {
            item: RwSignal::new(String::new()),
            playing: RwSignal::new(false),
            progress: RwSignal::new(0.0),
            duration: RwSignal::new(0.0),
        }
    }

    fn el() -> Option<web_sys::HtmlMediaElement> {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(AUDIO_ID))
            .and_then(|e| e.dyn_into::<web_sys::HtmlMediaElement>().ok())
    }

    /// Toggle play/pause for a material (live `handleToggleAudio`): same
    /// item → pause/play; different item → reset + load + autoplay.
    pub(crate) fn toggle(&self, id: &str, url: &str) {
        let Some(el) = AudioBus::el() else {
            return;
        };
        if url.trim().is_empty() {
            return;
        }
        if self.item.get() == id {
            if self.playing.get() {
                let _ = el.pause();
            } else {
                let _ = el.play();
            }
            return;
        }
        let _ = el.pause();
        el.set_current_time(0.0);
        el.set_src(url);
        self.progress.set(0.0);
        self.duration.set(0.0);
        self.item.set(id.to_string());
        self.playing.set(false);
        // Rejection (bad url) surfaces through the element's `error` event.
        let _ = el.play();
    }

    /// Seek slider handler.
    pub(crate) fn seek(&self, v: f64) {
        self.progress.set(v);
        if let Some(el) = AudioBus::el() {
            el.set_current_time(v);
        }
    }

    /// Stop playback (delete/leave flows).
    pub(crate) fn stop(&self) {
        if let Some(el) = AudioBus::el() {
            let _ = el.pause();
            el.set_current_time(0.0);
            el.set_src("");
        }
        self.playing.set(false);
        self.item.set(String::new());
        self.progress.set(0.0);
    }
}

impl Default for AudioBus {
    fn default() -> Self {
        AudioBus::new()
    }
}

/// The single `<audio>` element — its media events keep the bus signals in
/// sync; a load error resets the bus + fires the Arabic toast.
#[component]
pub(crate) fn AudioBusEl(bus: AudioBus, toasts: Toasts) -> impl IntoView {
    let grab = |ev: &leptos::ev::Event| {
        ev.current_target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlMediaElement>().ok())
    };
    view! {
        <audio
            id=AUDIO_ID
            preload="none"
            aria-hidden="true"
            on:loadedmetadata=move |ev: leptos::ev::Event| {
                if let Some(m) = grab(&ev) {
                    bus.duration.set(m.duration());
                }
            }
            on:timeupdate=move |ev: leptos::ev::Event| {
                if let Some(m) = grab(&ev) {
                    bus.progress.set(m.current_time());
                }
            }
            on:play=move |_| bus.playing.set(true)
            on:pause=move |_| bus.playing.set(false)
            on:ended=move |_| {
                bus.playing.set(false);
                bus.progress.set(0.0);
                bus.item.set(String::new());
            }
            on:error=move |_| {
                bus.playing.set(false);
                bus.item.set(String::new());
                toasts.error("تعذّر تشغيل المقطع الصوتي. تحقق من الرابط.");
            }
        >
            "متصفحك لا يدعم تشغيل الصوت."
        </audio>
    }
}
