//! Notifications page helpers (pure display + write functions) — split from
//! `mod.rs` to keep every file ≤400 non-test lines.

use stmary_core::model::notification::InboxNotification;
use stmary_core::timeutil::{relative_time_ar, WEEKDAYS_AR};

use crate::interop::{self, DocEntry};

/// Color tags (APP_INVENTORY §4) → Arabic label + accent color.
pub const COLORS: [(&str, &str, &str); 4] = [
    ("blue", "أزرق", "#3B82F6"),
    ("green", "أخضر", "#34D399"),
    ("red", "أحمر", "#F87171"),
    ("yellow", "أصفر", "#F5C242"),
];

pub fn color_hex(tag: &str) -> &'static str {
    match tag {
        "green" => "#34D399",
        "red" => "#F87171",
        "yellow" => "#F5C242",
        _ => "#3B82F6",
    }
}

/// Full Arabic relative time (live `getRelativeTime` verbatim ladder).
pub fn relative_full(iso: &str, now_ms: i64) -> String {
    let Some(then) = chrono_like_ms(iso) else {
        return String::new();
    };
    let diff = now_ms - then;
    if diff < 0 {
        return "الآن".into();
    }
    relative_time_ar(diff, &short_date(iso))
}

/// "YYYY-MM-DDTHH:mm:ss" (ISO, "Z"-suffix truncated) → epoch ms, via the
/// core days-from-civil math (UTC — matches `Date.parse` for this shape).
fn chrono_like_ms(iso: &str) -> Option<i64> {
    let bytes = iso.as_bytes();
    if bytes.len() < 19 || bytes[4] != b'-' || bytes[10] != b'T' {
        return None;
    }
    let y: i64 = iso.get(0..4)?.parse().ok()?;
    let mo: i64 = iso.get(5..7)?.parse().ok()?;
    let d: i64 = iso.get(8..10)?.parse().ok()?;
    let h: i64 = iso.get(11..13)?.parse().ok()?;
    let mi: i64 = iso.get(14..16)?.parse().ok()?;
    let s: i64 = iso.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let days = stmary_core::timeutil::days_from_civil(y as i32, mo as u32, d as u32);
    Some((days * 86_400 + h * 3_600 + mi * 60 + s) * 1000)
}

fn short_date(iso: &str) -> String {
    iso.get(..10).unwrap_or("").to_string()
}

/// Arabic long date + short time ("4 يناير 2026 • 09:05", Western digits —
/// numeric day WITHOUT leading zero, live toLocaleDateString parity).
pub fn long_date_time(iso: &str) -> String {
    let (Some(y), Some(d), Some(t)) = (iso.get(0..4), iso.get(8..10), iso.get(11..16)) else {
        return String::new();
    };
    let day = d
        .parse::<u32>()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| d.to_string());
    let month = iso
        .get(5..7)
        .and_then(|s| s.parse::<u32>().ok())
        .and_then(stmary_core::timeutil::month_name_ar);
    match month {
        Some(m) => format!("{day} {m} {y} • {t}"),
        None => {
            let mm = iso.get(5..7).unwrap_or("");
            format!("{y}-{mm}-{d} {t}")
        }
    }
}

pub fn weekday_label(iso: &str) -> Option<&'static str> {
    iso.get(..10)
        .and_then(stmary_core::timeutil::weekday)
        .and_then(|w| WEEKDAYS_AR.get(w as usize).copied())
}

/// Parses snapshot docs (id injected) + createdAt-desc sort.
pub fn parse_inbox(docs: &[DocEntry]) -> Vec<InboxNotification> {
    let mut list: Vec<InboxNotification> = docs
        .iter()
        .filter_map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            serde_json::from_value(v).ok()
        })
        .collect();
    list.sort_by_key(|n| std::cmp::Reverse(n.created_at.clone().unwrap_or_default()));
    list
}

/// Marks one notification read (live `updateDoc({read:true})` semantics).
pub fn mark_read(id: &str) {
    let path = format!("notifications_inbox/{id}");
    leptos::task::spawn_local(async move {
        if let Err(e) = interop::update_fields(&path, serde_json::json!({ "read": true })).await {
            leptos::logging::error!("فشل تعليم الإشعار كمقروء: {e}");
        }
    });
}

/// Deletes one notification (live `deleteDoc`).
pub fn delete_single(id: &str) {
    let path = format!("notifications_inbox/{id}");
    leptos::task::spawn_local(async move {
        if let Err(e) = interop::del_doc(&path).await {
            leptos::logging::error!("فشل حذف الإشعار: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    #[test]
    fn relative_full_ladder() {
        // then=0, varying "now".
        assert_eq!(relative_full("1970-01-01T00:00:30Z", 60_000), "الآن"); // diff 30s
        assert_eq!(relative_full("1970-01-01T00:00:00Z", 90_000), "منذ 1 دقيقة");
        assert_eq!(
            relative_full("1970-01-01T00:00:00Z", 3 * 60 * MIN),
            "منذ 3 ساعة"
        );
        assert_eq!(
            relative_full("1970-01-01T00:00:00Z", 4 * 24 * 60 * MIN),
            "منذ 4 يوم"
        );
        // Week+ → the short-date fallback (wrapped in bidi isolates, §8.1).
        assert_eq!(
            relative_full("1970-01-01T00:00:00Z", 40 * 24 * 60 * MIN),
            "\u{2066}1970-01-01\u{2069}"
        );
        // Future timestamps render "الآن" (live parity).
        assert_eq!(relative_full("1970-01-02T00:00:00Z", 0), "الآن");
        // Unparseable → empty.
        assert_eq!(relative_full("junk", 0), "");
    }

    #[test]
    fn chrono_like_ms_matches_utc_epoch() {
        // 2026-01-01T00:00:00Z == 1767225600 seconds.
        assert_eq!(
            chrono_like_ms("2026-01-01T00:00:00"),
            Some(1_767_225_600_000)
        );
        // +4 days +9h.
        assert_eq!(
            chrono_like_ms("2026-01-05T09:00:00"),
            Some(1_767_225_600_000 + (4 * 86_400 + 32_400) * 1000)
        );
        assert_eq!(chrono_like_ms("bad"), None);
        assert_eq!(chrono_like_ms("2026-01-04"), None);
        // ISO-Z suffix form truncates the same as the shim's plain ISO output.
        assert_eq!(
            chrono_like_ms("2026-01-01T00:00:00Z"),
            chrono_like_ms("2026-01-01T00:00:00")
        );
    }

    #[test]
    fn long_date_and_weekday() {
        assert_eq!(
            long_date_time("2026-01-04T09:05:00Z"),
            "4 يناير 2026 • 09:05"
        );
        assert!(long_date_time("junk").is_empty());
        // 2026-01-04 is a Sunday.
        assert_eq!(weekday_label("2026-01-04T09:05:00Z"), Some("الأحد"));
    }

    #[test]
    fn color_hex_covers_all_tags() {
        assert_eq!(color_hex("blue"), "#3B82F6");
        assert_eq!(color_hex("green"), "#34D399");
        assert_eq!(color_hex("red"), "#F87171");
        assert_eq!(color_hex("yellow"), "#F5C242");
        assert_eq!(color_hex("unknown"), "#3B82F6");
    }
}
