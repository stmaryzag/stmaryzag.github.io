//! NumberDisplay — Western digits + `tabular-nums` + thin thousands grouping
//! (`10,000`) in an isolated LTR token (plan §8.2 / §8.1 bidi rule).

use leptos::prelude::*;

/// Groups an integer with thin `,` separators — Western digits, isolated LTR
/// rendering (shared by StatCard/XPBar/LeaderboardRow/Table).
pub fn format_grouped(n: i64) -> String {
    let raw = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (i, ch) in raw.chars().enumerate() {
        let left = raw.len() - i;
        out.push(ch);
        if left > 1 && left % 3 == 1 {
            out.push(',');
        }
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// LTR-isolated numeric display (`dir="ltr"` + `unicode-bidi: isolate`).
#[component]
pub fn NumberDisplay(#[prop(into)] value: String) -> impl IntoView {
    view! { <span class="num-display ltr-token">{value}</span> }
}

#[cfg(test)]
mod tests {
    use super::format_grouped;

    #[test]
    fn thin_grouping() {
        assert_eq!(format_grouped(0), "0");
        assert_eq!(format_grouped(999), "999");
        assert_eq!(format_grouped(1_000), "1,000");
        assert_eq!(format_grouped(10_000), "10,000");
        assert_eq!(format_grouped(1_234_567), "1,234,567");
        assert_eq!(format_grouped(-4_500), "-4,500");
    }
}
