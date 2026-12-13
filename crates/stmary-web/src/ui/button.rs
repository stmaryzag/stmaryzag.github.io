//! Button — variants primary (gradient)/soft/ghost/danger/icon + click ripple
//! (plan §8.2). Full state matrix CSS lands with B2 components.css.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Event handler prop type (component props carry plain boxed closures).
pub type ClickFn = Box<dyn Fn(leptos::ev::MouseEvent)>;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Soft,
    Ghost,
    Danger,
    Icon,
}

fn variant_class(v: ButtonVariant) -> &'static str {
    match v {
        ButtonVariant::Primary => "btn-primary",
        ButtonVariant::Soft => "btn-soft",
        ButtonVariant::Ghost => "btn-ghost",
        ButtonVariant::Danger => "btn-danger",
        ButtonVariant::Icon => "btn-icon",
    }
}

/// Ripple position/size (px) relative to the button's corner.
fn ripple_at(ev: &leptos::ev::MouseEvent) -> (i32, i32, i32) {
    let target = ev
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
    match target {
        Some(el) => {
            let rect = el.get_bounding_client_rect();
            let x = ev.client_x() as f64 - rect.left();
            let y = ev.client_y() as f64 - rect.top();
            let w = rect.width();
            let h = rect.height();
            let size = (x.max(w - x).max(y.max(h - y)) * 2.0).max(24.0) as i32;
            (x as i32, y as i32, size)
        }
        None => (0, 0, 32),
    }
}

#[component]
pub fn Button(
    #[prop(default = ButtonVariant::Primary)] variant: ButtonVariant,
    #[prop(optional)] on_click: Option<ClickFn>,
    #[prop(optional)] disabled: bool,
    #[prop(optional, into)] class: Option<String>,
    #[prop(optional, into)] aria_label: Option<String>,
    children: Children,
) -> impl IntoView {
    let (ripple, set_ripple) = signal(None::<(i32, i32, i32)>);
    let handler = on_click;
    view! {
        <button
            type="button"
            class=move || {
                format!("btn {} {}", variant_class(variant), class.clone().unwrap_or_default())
            }
            disabled=disabled
            aria-label=aria_label
            on:click=move |ev: leptos::ev::MouseEvent| {
                let (x, y, s) = ripple_at(&ev);
                set_ripple.set(Some((x, y, s)));
                let clear = set_ripple;
                gloo_timers::callback::Timeout::new(620, move || {
                    clear.set(None);
                })
                .forget();
                if let Some(h) = &handler {
                    h(ev);
                }
            }
        >
            {move || {
                ripple.get().map(|(x, y, s)| {
                    view! {
                        <span
                            class="btn-ripple"
                            style=format!("left:{x}px;top:{y}px;width:{s}px;height:{s}px")
                        />
                    }
                })
            }}
            {children()}
        </button>
    }
}
