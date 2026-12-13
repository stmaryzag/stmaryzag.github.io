//! Sparkline — 4-week mini bar chart (plan §8.2; §9.2 hymn-mastery /
//! attendance tiles). Bars scale to the max value; an optional caption
//! carries the Arabic label.

use leptos::prelude::*;

const WEEKS: usize = 4;

#[component]
pub fn Sparkline(
    values: Vec<f64>,
    #[prop(optional, into)] caption: Option<String>,
) -> impl IntoView {
    let caption = caption.unwrap_or_else(|| "آخر 4 أسابيع".into());
    let max = values.iter().cloned().fold(0.0f64, f64::max).max(1.0);
    let vals: Vec<f64> = values
        .iter()
        .take(WEEKS)
        .cloned()
        .chain(std::iter::repeat_n(0.0, WEEKS.saturating_sub(values.len())))
        .collect();
    let title_attr = caption.clone();
    view! {
        <span class="sparkline" title=title_attr>
            <span class="spark-bars" aria-hidden="true">
                {vals
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let h = (v / max).clamp(0.04, 1.0);
                        view! {
                            <span
                                class="spark-bar"
                                style=format!("block-size: {:.0}%; --i: {i}", h * 100.0)
                            />
                        }
                    })
                    .collect::<Vec<_>>()}
            </span>
            <span class="spark-caption">{caption}</span>
        </span>
    }
}
