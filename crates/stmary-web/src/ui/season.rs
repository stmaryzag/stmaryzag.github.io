//! Seasonal Coptic theming helpers (plan §8.1 / §9.2 b): one shared seam
//! over `core::timeutil::coptic_season` feeding
//! - the `<body>` class `season-*` (App mount — tokens.css tint vars),
//! - the shell-header greeting chip (icon + Arabic label, tasteful),
//! - the deacon-hero chip (same table, different phrasing slot).
//!
//! Ordinary time maps to `None`/no class — no tint anywhere.

use stmary_core::timeutil::{coptic_season, Season};

/// Body class for the active season (`season-nativity` …; None ordinary).
pub fn body_class(today: &str) -> Option<&'static str> {
    Some(match coptic_season(today) {
        Season::NativityFast => "season-nativity-fast",
        Season::Nativity => "season-nativity",
        Season::Annunciation => "season-annunciation",
        Season::GreatFast => "season-great-fast",
        Season::Resurrection => "season-resurrection",
        Season::Ordinary => return None,
    })
}

/// Header greeting chip (icon, ceremonial label — plan's "عيد الميلاد
/// المجيد" phrasing); None in ordinary time.
pub fn greeting_chip(today: &str) -> Option<(&'static str, &'static str)> {
    match coptic_season(today) {
        Season::NativityFast => Some(("🕯", "صوم الميلاد المجيد")),
        Season::Nativity => Some(("🎄", "عيد الميلاد المجيد")),
        Season::Annunciation => Some(("🕊", "عيد البشارة المجيد")),
        Season::GreatFast => Some(("🧎", "الصوم الكبير المجيد")),
        Season::Resurrection => Some(("🌅", "القيامة المجيدة")),
        Season::Ordinary => None,
    }
}

/// Hero chip phrasing (deacon dashboard — shorter labels).
pub fn hero_chip(today: &str) -> Option<(&'static str, &'static str)> {
    match coptic_season(today) {
        Season::NativityFast => Some(("🕯", "صوم الميلاد")),
        Season::Nativity => Some(("🎄", "عيد الميلاد")),
        Season::Annunciation => Some(("🕊", "عيد البشارة")),
        Season::GreatFast => Some(("🧎", "الصوم الكبير")),
        Season::Resurrection => Some(("🌅", "القيامة المجيدة")),
        Season::Ordinary => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_and_chips_cover_every_season() {
        // Nativity feast window Jan 6–8 (2026-01-07), fast Dec 15, Easter
        // season 2025-04-20, Lent 2025-03-10, ordinary 2025-07-15.
        assert_eq!(body_class("2026-01-07"), Some("season-nativity"));
        assert_eq!(body_class("2025-12-15"), Some("season-nativity-fast"));
        assert_eq!(body_class("2025-04-20"), Some("season-resurrection"));
        assert_eq!(body_class("2025-03-10"), Some("season-great-fast"));
        assert_eq!(body_class("2025-07-15"), None);
        assert_eq!(
            greeting_chip("2026-01-07"),
            Some(("🎄", "عيد الميلاد المجيد"))
        );
        assert_eq!(hero_chip("2026-01-07"), Some(("🎄", "عيد الميلاد")));
        assert!(greeting_chip("2025-07-15").is_none());
        // Annunciation window Apr 6–8.
        assert_eq!(
            greeting_chip("2025-04-07"),
            Some(("🕊", "عيد البشارة المجيد"))
        );
        assert_eq!(hero_chip("2025-04-07"), Some(("🕊", "عيد البشارة")));
    }
}
