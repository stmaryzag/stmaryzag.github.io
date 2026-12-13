//! AudioPlayer — HTML5 `<audio>` wrapper with Arabic labels, seek slider and
//! speed cycling (plan §8.2). The element handle is captured on
//! `loadedmetadata`; media events keep play state/time in sync.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[component]
pub fn AudioPlayer(
    #[prop(into)] src: String,
    #[prop(optional, into)] title: Option<String>,
) -> impl IntoView {
    let playing: RwSignal<bool> = RwSignal::new(false);
    let current: RwSignal<f64> = RwSignal::new(0.0);
    let duration: RwSignal<f64> = RwSignal::new(0.0);
    let rate: RwSignal<f64> = RwSignal::new(1.0);
    let el: RwSignal<Option<web_sys::HtmlMediaElement>> = RwSignal::new(None);
    let grab = |ev: &leptos::ev::Event| {
        ev.current_target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlMediaElement>().ok())
    };
    view! {
        <div class="audio-player">
            <audio
                class="audio-el"
                src=src
                preload="metadata"
                on:loadedmetadata=move |ev: leptos::ev::Event| {
                    if let Some(m) = grab(&ev) {
                        duration.set(m.duration());
                        el.set(Some(m));
                    }
                }
                on:timeupdate=move |ev: leptos::ev::Event| {
                    if let Some(m) = grab(&ev) {
                        current.set(m.current_time());
                    }
                }
                on:play=move |_| playing.set(true)
                on:pause=move |_| playing.set(false)
                on:ended=move |_| {
                    playing.set(false);
                    current.set(0.0);
                }
            >
                "متصفحك لا يدعم تشغيل الصوت."
            </audio>
            <button
                type="button"
                class="audio-btn"
                aria-label=move || if playing.get() { "إيقاف مؤقت" } else { "تشغيل" }
                on:click=move |_| {
                    if let Some(m) = el.get() {
                        if playing.get() {
                            let _ = m.pause();
                        } else {
                            let _ = m.play();
                        }
                    }
                }
            >
                {move || {
                    if playing.get() {
                        view! { <crate::ui::icon::Icon name=crate::ui::icon::IconName::Pause/> }
                    } else {
                        view! { <crate::ui::icon::Icon name=crate::ui::icon::IconName::Play/> }
                    }
                }}
            </button>
            <div class="audio-body">
                {title.map(|t| view! { <span class="audio-title">{t}</span> })}
                <input
                    type="range"
                    class="audio-seek ltr-token"
                    min="0"
                    max=move || duration.get().round().to_string()
                    step="0.1"
                    aria-label="التقدم"
                    prop:value=move || current.get().to_string()
                    on:input=move |ev| {
                        let v: f64 = event_target_value(&ev).parse().unwrap_or(0.0);
                        current.set(v);
                        if let Some(m) = el.get() {
                            m.set_current_time(v);
                        }
                    }
                />
                <span class="audio-time ltr-token">
                    {move || format!("{} / {}", fmt_time(current.get()), fmt_time(duration.get()))}
                </span>
            </div>
            <button
                type="button"
                class="audio-rate ltr-token"
                aria-label="سرعة التشغيل"
                on:click=move |_| {
                    let next = match rate.get() {
                        1.0 => 1.5,
                        1.5 => 2.0,
                        _ => 1.0,
                    };
                    rate.set(next);
                    if let Some(m) = el.get() {
                        m.set_playback_rate(next);
                    }
                }
            >
                {move || format!("×{}", rate.get())}
            </button>
        </div>
    }
}
