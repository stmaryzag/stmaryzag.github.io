//! FileUpload — photo → compressed base64 (plan §8.2). Compression lives in
//! the sanctioned JS shim (`window.__FB.compressImage`: canvas, maxSide 280,
//! quality 0.75 → base64 JPEG data URL) — Rust only marshals the File and the
//! resulting string.

use std::sync::Arc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

fn shim_compress(file: &web_sys::File, max_side: u32, quality: f64) -> Option<js_sys::Promise> {
    let fb = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("__FB")).ok()?;
    let f = js_sys::Reflect::get(&fb, &JsValue::from_str("compressImage")).ok()?;
    let func = f.dyn_into::<js_sys::Function>().ok()?;
    func.call3(
        &fb,
        file,
        &JsValue::from_f64(max_side as f64),
        &JsValue::from_f64(quality),
    )
    .ok()?
    .dyn_into::<js_sys::Promise>()
    .ok()
}

/// Picks → compresses → base64 data URL (or an Arabic error message).
/// Public so bespoke avatar flows (profile page) can reuse the exact same
/// shim path (280×280 @0.75) without duplicating the interop.
pub fn compress_picked(
    file: web_sys::File,
    max_side: u32,
    quality: f64,
    done: impl Fn(Result<String, String>) + 'static,
) {
    match shim_compress(&file, max_side, quality) {
        Some(promise) => {
            leptos::task::spawn_local(async move {
                let out = wasm_bindgen_futures::JsFuture::from(promise)
                    .await
                    .ok()
                    .and_then(|v| v.as_string());
                match out {
                    Some(url) if !url.is_empty() => done(Ok(url)),
                    _ => done(Err("تعذّر ضغط الصورة — حاول مرة أخرى".into())),
                }
            });
        }
        None => done(Err("متصفحك لا يدعم ضغط الصور".into())),
    }
}

#[component]
pub fn FileUpload(
    #[prop(default = 280u32)] max_side: u32,
    #[prop(default = 0.75f64)] quality: f64,
    #[prop(optional, into)] label: Option<String>,
    #[prop(optional)] on_result: Option<Arc<dyn Fn(String) + Send + Sync>>,
) -> impl IntoView {
    let label = label.unwrap_or_else(|| "اختر صورة".into());
    let preview: RwSignal<Option<String>> = RwSignal::new(None);
    let toasts: Toasts = expect_context();
    view! {
        <div class="file-upload">
            <label class="upload-btn">
                <Icon name=IconName::Image size=18/>
                <span>{label.clone()}</span>
                <input
                    type="file"
                    class="upload-input"
                    accept="image/*"
                    aria-label=label
                    on:change=move |ev| {
                        let file = event_target::<web_sys::HtmlInputElement>(&ev)
                            .files()
                            .and_then(|list| list.item(0));
                        if let Some(file) = file {
                            let preview2 = preview;
                            let on_result2 = on_result.clone();
                            let toasts2 = toasts;
                            compress_picked(file, max_side, quality, move |res| match res {
                                Ok(url) => {
                                    preview2.set(Some(url.clone()));
                                    if let Some(cb) = &on_result2 {
                                        cb(url);
                                    }
                                }
                                Err(msg) => toasts2.error(msg),
                            });
                        }
                    }
                />
            </label>
            {move || {
                preview.get().map(|url| {
                    view! {
                        <span class="upload-preview">
                            <img src=url alt="معاينة الصورة"/>
                            <button
                                type="button"
                                class="upload-remove"
                                aria-label="إزالة الصورة"
                                on:click=move |_| preview.set(None)
                            >
                                "✕"
                            </button>
                        </span>
                    }
                })
            }}
        </div>
    }
}
