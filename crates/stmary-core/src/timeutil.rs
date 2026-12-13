//! Pure date/time utilities — tz-free civil-calendar math (no I/O, no clock).
//!
//! All functions operate on civil (proleptic Gregorian) dates as strings or
//! epoch milliseconds interpreted as **UTC** — the caller injects "now" (the
//! web shim converts Firestore Timestamps to ISO strings; JS `new Date(...)`
//! date-only strings also parse as UTC midnight, matching the live app).
//!
//! Key ports:
//! - `liturgical_week_key`: the Friday-based week key of the live
//!   `afetqadHelper.getLiturgicalWeekKey` (Friday → Thursday cycle).
//! - `iso_week_key`: "YYYY-Wnn" weekly dedupe key of the live
//!   `ManageNotifications.getWeekIdentifier` (ISO 8601).
//! - Coptic seasonal theming: best-effort fixed feasts + computed (Meeus
//!   Julian algorithm) Orthodox Easter for the movable seasons (§9.2 b).
//!
//! Algorithms: Howard Hinnant's `days_from_civil` / `civil_from_days`.

/// Arabic month names — the single shared source (re-exported by `strings`).
pub const MONTH_NAMES_AR: [&str; 12] = [
    "يناير",
    "فبراير",
    "مارس",
    "أبريل",
    "مايو",
    "يونيو",
    "يوليو",
    "أغسطس",
    "سبتمبر",
    "أكتوبر",
    "نوفمبر",
    "ديسمبر",
];

/// Arabic weekday names, index 0 = Sunday (matches `dayOfWeek` in Firestore).
pub const WEEKDAYS_AR: [&str; 7] = [
    "الأحد",
    "الإثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
    "السبت",
];

const MS_PER_DAY: i64 = 86_400_000;

/// Gregorian leap year (divisible by 4, except centuries unless by 400).
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days in a month; 0 for an invalid month. February respects leap years.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 for a civil date (Hinnant). Month must be 1..=12.
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y - i32::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as i64; // [0, 399]
    let mp = (i64::from(m) + 9) % 12; // March = 0
    let doy = (153 * mp + 2) / 5 + (i64::from(d) - 1);
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    i64::from(era) * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let y = y as i32 + i32::from(m <= 2);
    (y, m, d)
}

/// "YYYY-MM-DD" with zero padding; `None` for invalid components.
pub fn format_date(year: i32, month: u32, day: u32) -> Option<String> {
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// Parse a STRICT "YYYY-MM-DD" (zero-padded) into components; the padding
/// matters because doc ids are built byte-exactly from these dates.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let mut parts = s.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if s.len() != 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    format_date(y, m, d)?;
    Some((y, m, d))
}

/// Parse "YYYY-MM-DD" into days since epoch (UTC midnight), like JS
/// `new Date("YYYY-MM-DD").getTime() / 86400000`.
pub fn parse_date_days(s: &str) -> Option<i64> {
    parse_date(s).map(|(y, m, d)| days_from_civil(y, m, d))
}

/// Local "today" ("YYYY-MM-DD") from epoch ms — UTC-interpreted (tz-free).
pub fn date_from_epoch_ms(ms: i64) -> String {
    let (y, m, d) = civil_from_days(ms.div_euclid(MS_PER_DAY));
    format!("{y:04}-{m:02}-{d:02}")
}

/// monthKey ("YYYY-MM") from epoch ms.
pub fn month_key_from_epoch_ms(ms: i64) -> String {
    let (y, m, _) = civil_from_days(ms.div_euclid(MS_PER_DAY));
    format!("{y:04}-{m:02}")
}

/// ISO-Z datetime "YYYY-MM-DDTHH:mm:ssZ" from epoch ms (UTC, tz-free).
pub fn iso_z_from_epoch_ms(ms: i64) -> String {
    let days = ms.div_euclid(MS_PER_DAY);
    let rem = ms.rem_euclid(MS_PER_DAY);
    let (y, m, d) = civil_from_days(days);
    let h = rem / 3_600_000;
    let min = (rem % 3_600_000) / 60_000;
    let sec = (rem % 60_000) / 1000;
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{sec:02}Z")
}

/// monthKey ("YYYY-MM") of a "YYYY-MM-DD" date string.
pub fn month_key_from_date(date: &str) -> Option<String> {
    parse_date(date).map(|(y, m, _)| format!("{y:04}-{m:02}"))
}

/// Weekday of a date: 0 = Sunday … 6 = Saturday (JS `Date.getDay()`).
pub fn weekday(date: &str) -> Option<u32> {
    parse_date_days(date).map(|d| (d + 4).rem_euclid(7) as u32)
}

/// Liturgical week key (Friday → Thursday): the "YYYY-MM-DD" of the Friday
/// that starts the week — verbatim port of `afetqadHelper.getLiturgicalWeekKey`
/// (`daysSinceFriday = (day + 2) % 7`, subtract from the date).
pub fn liturgical_week_key(date: &str) -> Option<String> {
    let days = parse_date_days(date)?;
    let wd = (days + 4).rem_euclid(7); // 0 = Sunday
    let days_since_friday = (wd + 2) % 7;
    let (y, m, d) = civil_from_days(days - days_since_friday);
    format_date(y, m, d)
}

/// ISO week key "YYYY-Wnn" for recurring-notification dedupe — verbatim port
/// of `ManageNotifications.getWeekIdentifier` (ISO 8601: week 1 is the week
/// containing the year's first Thursday).
pub fn iso_week_key(date: &str) -> Option<String> {
    let days = parse_date_days(date)?;
    let wd = (days + 4).rem_euclid(7); // 0 = Sunday
    let day_num = if wd == 0 { 7 } else { wd }; // Monday = 1 … Sunday = 7 (JS `getUTCDay() || 7`)
    let thursday = days + 4 - day_num; // Thursday of this ISO week
    let (ty, _, _) = civil_from_days(thursday);
    let year_start = days_from_civil(ty, 1, 1);
    // weekNo = ceil(((thursday - yearStart) + 1) / 7) — JS parity (x >= 1 here).
    let x = thursday - year_start + 1;
    let week = (x + 6) / 7;
    Some(format!("{ty:04}-W{week:02}"))
}

/// date ± N days ("YYYY-MM-DD").
pub fn add_days(date: &str, n: i64) -> Option<String> {
    let days = parse_date_days(date)?;
    let (y, m, d) = civil_from_days(days + n);
    format_date(y, m, d)
}

/// Coptic seasonal theme for the aurora/icon/greeting (§9.2 b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    /// صوم الميلاد — fixed: Nov 25 → Jan 5 (best-effort Gregorian window).
    NativityFast,
    /// عيد الميلاد — fixed: Jan 7 (Coptic Christmas, Kiahk 29) ± window.
    Nativity,
    /// عيد البشارة — fixed: April 7 (29 Paremhat) ± window.
    Annunciation,
    /// الصوم الكبير — movable: 55 days before Pascha (best-effort window).
    GreatFast,
    /// القيامة (الخماسين المقدسة) — movable: Pascha Sunday + 49 days.
    Resurrection,
    /// Ordinary time (no seasonal tint).
    Ordinary,
}

impl Season {
    /// Arabic label (informational; the web stage maps the tint/icon/greeting).
    pub fn label_ar(self) -> &'static str {
        match self {
            Season::NativityFast => "صوم الميلاد",
            Season::Nativity => "عيد الميلاد",
            Season::Annunciation => "عيد البشارة",
            Season::GreatFast => "الصوم الكبير",
            Season::Resurrection => "القيامة المجيدة",
            Season::Ordinary => "غير موسمي",
        }
    }
}

/// Orthodox Easter (Pascha) in the GREGORIAN calendar — Meeus' Julian-calendar
/// algorithm plus the Julian→Gregorian shift. The +13-day shift is exact for
/// 1900–2099 (the detector's documented validity window; outside it the
/// best-effort theming still applies the current offset).
pub fn orthodox_easter_gregorian(year: i32) -> Option<(u32, u32)> {
    if !(1900..=2099).contains(&year) {
        return None;
    }
    let a = i64::from(year % 4);
    let b = i64::from(year % 7);
    let c = i64::from(year % 19);
    let d = (19 * c + 15) % 30;
    let e = (2 * a + 4 * b - d + 34).rem_euclid(7);
    let month = (d + e + 114) / 31; // Julian month (3 = March, 4 = April)
    let day = (d + e + 114) % 31 + 1; // Julian day
                                      // Julian → Gregorian: +13 days in 1900–2099.
    let days = days_from_civil(year, month as u32, day as u32) + 13;
    let (_, m, d) = civil_from_days(days);
    Some((m, d))
}

/// Detect the Coptic feast/fast season for a "YYYY-MM-DD" date.
///
/// Approach (best-effort, for seasonal THEMING only — never for scheduling):
/// - movable seasons computed from Orthodox Easter (Meeus, above):
///   Resurrection = Pascha..Pascha+49 (the Holy Fifty), GreatFast =
///   Pascha-55..Pascha-1 (Lent + Holy Week);
/// - fixed feasts use their common Gregorian dates (Nativity Jan 7, window
///   Jan 6–8; Annunciation Apr 7, window Apr 6–8; Nativity Fast Nov 25–Jan 5);
/// - priority: Resurrection > Annunciation > GreatFast > Nativity >
///   NativityFast > Ordinary (a fixed feast keeps its tint inside the fast).
pub fn coptic_season(date: &str) -> Season {
    let Some((y, m, d)) = parse_date(date) else {
        return Season::Ordinary;
    };
    if let Some((em, ed)) = orthodox_easter_gregorian(y) {
        let easter = days_from_civil(y, em, ed);
        let today = days_from_civil(y, m, d);
        // The Holy Fifty: Pascha Sunday + 49 days.
        if (0..=49).contains(&(today - easter)) {
            return Season::Resurrection;
        }
        // Fixed feasts of the Lord beat the fast tint.
        if matches!((m, d), (4, 6..=8) | (1, 6..=8)) {
            return match (m, d) {
                (4, _) => Season::Annunciation,
                _ => Season::Nativity,
            };
        }
        // GreatFast: 55 days before Pascha up to Pascha-1 (Lent + Holy Week).
        if (-55..=-1).contains(&(today - easter)) {
            return Season::GreatFast;
        }
    }
    // Nativity fast (fixed window).
    match (m, d) {
        (11, 25..=30) | (12, _) | (1, 1..=5) => Season::NativityFast,
        _ => Season::Ordinary,
    }
}

/// Relative Arabic time ("الآن" / "منذ N دقيقة" / "منذ N ساعة" / "منذ N يوم"),
/// verbatim port of the live `relativeTime` (AdminDashboard). Timestamps older
/// than a week render the caller-supplied formatted date (`fallback_date`),
/// wrapped in Unicode bidi isolates (LRI…PDI) so a bare date token never
/// scrambles the surrounding RTL sentence (plan §8.1 bidi rule).
pub fn relative_time_ar(elapsed_ms: i64, fallback_date: &str) -> String {
    let diff_min = elapsed_ms.div_euclid(60_000);
    if diff_min < 1 {
        return "الآن".to_string();
    }
    if diff_min < 60 {
        return format!("منذ {diff_min} دقيقة");
    }
    let diff_hr = diff_min / 60;
    if diff_hr < 24 {
        return format!("منذ {diff_hr} ساعة");
    }
    let diff_day = diff_hr / 24;
    if diff_day < 7 {
        return format!("منذ {diff_day} يوم");
    }
    let mut s = String::with_capacity(fallback_date.len() + 4);
    s.push('\u{2066}');
    s.push_str(fallback_date);
    s.push('\u{2069}');
    s
}

/// Arabic month name by 1-based month number.
pub fn month_name_ar(month: u32) -> Option<&'static str> {
    if !(1..=12).contains(&month) {
        return None;
    }
    MONTH_NAMES_AR.get(month as usize - 1).copied()
}

/// Arabic weekday name by JS weekday index (0 = Sunday).
pub fn weekday_name_ar(weekday: u32) -> Option<&'static str> {
    if weekday > 6 {
        return None;
    }
    WEEKDAYS_AR.get(weekday as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_years() {
        assert!(is_leap_year(2024));
        assert!(is_leap_year(2000));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2025, 12), 31);
        assert_eq!(days_in_month(2025, 13), 0);
    }

    #[test]
    fn civil_round_trip_and_anchors() {
        // 1970-01-01 is day 0 (Thursday).
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        // Round-trip across leap years and year boundaries.
        for days in [-800, -1, 0, 1, 59, 60, 365, 366, 10_000, 20_015, 25_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days, "round-trip {days}");
        }
        // Spot values: 2024-02-29 exists; 2023-02-29 must not.
        assert_eq!(days_from_civil(2024, 2, 29), 19_782);
        assert!(format_date(2023, 2, 29).is_none());
        assert!(format_date(2024, 2, 29).is_some());
        assert!(format_date(2025, 13, 1).is_none());
        assert_eq!(format_date(2026, 1, 5).as_deref(), Some("2026-01-05"));
    }

    #[test]
    fn parse_and_format() {
        assert_eq!(parse_date("2026-01-05"), Some((2026, 1, 5)));
        assert_eq!(parse_date("2026-1-5"), None);
        assert_eq!(parse_date("2026-02-30"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("not-a-date"), None);
        assert_eq!(parse_date_days("1970-01-01"), Some(0));
        assert_eq!(parse_date_days("bad"), None);
        assert_eq!(
            month_key_from_date("2026-01-05").as_deref(),
            Some("2026-01")
        );
        assert_eq!(month_key_from_date("bad"), None);
    }

    #[test]
    fn epoch_converters_utc_and_tz_free() {
        // 2026-01-01T00:00:00Z = 1767225600000 ms.
        assert_eq!(date_from_epoch_ms(1_767_225_600_000), "2026-01-01");
        assert_eq!(month_key_from_epoch_ms(1_767_225_600_000), "2026-01");
        assert_eq!(
            iso_z_from_epoch_ms(1_767_225_615_000),
            "2026-01-01T00:00:15Z"
        );
        assert_eq!(iso_z_from_epoch_ms(0), "1970-01-01T00:00:00Z");
        // End-of-day and cross-day remainders.
        assert_eq!(iso_z_from_epoch_ms(86_399_999), "1970-01-01T23:59:59Z");
        assert_eq!(date_from_epoch_ms(-1), "1969-12-31");
        assert_eq!(iso_z_from_epoch_ms(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn liturgical_week_key_friday_anchors() {
        // Friday itself.
        assert_eq!(
            liturgical_week_key("2026-01-02").as_deref(),
            Some("2026-01-02")
        );
        // Saturday → same Friday.
        assert_eq!(
            liturgical_week_key("2026-01-03").as_deref(),
            Some("2026-01-02")
        );
        // Sunday → same Friday.
        assert_eq!(
            liturgical_week_key("2026-01-04").as_deref(),
            Some("2026-01-02")
        );
        // Thursday (last day of the cycle) → same Friday.
        assert_eq!(
            liturgical_week_key("2026-01-08").as_deref(),
            Some("2026-01-02")
        );
        // Wednesday before → previous Friday.
        assert_eq!(
            liturgical_week_key("2025-12-31").as_deref(),
            Some("2025-12-26")
        );
        // Year boundary: Thursday Jan 1 2026 belongs to Friday 2025-12-26.
        assert_eq!(
            liturgical_week_key("2026-01-01").as_deref(),
            Some("2025-12-26")
        );
        assert_eq!(liturgical_week_key("nope"), None);
    }

    #[test]
    fn iso_week_key_anchors() {
        // Jan 1 2026 is a Thursday ⇒ week 1.
        assert_eq!(iso_week_key("2026-01-01").as_deref(), Some("2026-W01"));
        // Sunday Jan 5 2025 is still 2025-W01.
        assert_eq!(iso_week_key("2025-01-05").as_deref(), Some("2025-W01"));
        // Monday Dec 29 2025 belongs to 2026-W01 (ISO year boundary).
        assert_eq!(iso_week_key("2025-12-29").as_deref(), Some("2026-W01"));
        // Friday Jan 1 2027 falls in 2026-W53 (2026 has 53 ISO weeks).
        assert_eq!(iso_week_key("2027-01-01").as_deref(), Some("2026-W53"));
        // A mid-year date: 2026-06-15 (Monday) → 2026-W25.
        assert_eq!(iso_week_key("2026-06-15").as_deref(), Some("2026-W25"));
        assert_eq!(iso_week_key("bad"), None);
    }

    #[test]
    fn weekday_matches_js() {
        // 1970-01-01 was a Thursday (4); 2026-01-04 is a Sunday (0).
        assert_eq!(weekday("1970-01-01"), Some(4));
        assert_eq!(weekday("2026-01-04"), Some(0));
        assert_eq!(weekday("2026-01-02"), Some(5)); // Friday
        assert_eq!(weekday("2026-01-03"), Some(6)); // Saturday
        assert_eq!(weekday_name_ar(0), Some("الأحد"));
        assert_eq!(weekday_name_ar(5), Some("الجمعة"));
        assert_eq!(weekday_name_ar(7), None);
        assert_eq!(month_name_ar(1), Some("يناير"));
        assert_eq!(month_name_ar(12), Some("ديسمبر"));
        assert_eq!(month_name_ar(0), None);
        assert_eq!(month_name_ar(13), None);
    }

    #[test]
    fn add_days_year_boundaries() {
        assert_eq!(add_days("2026-12-31", 1).as_deref(), Some("2027-01-01"));
        assert_eq!(add_days("2024-02-28", 1).as_deref(), Some("2024-02-29"));
        assert_eq!(add_days("2023-02-28", 1).as_deref(), Some("2023-03-01"));
        assert_eq!(add_days("2026-01-01", -1).as_deref(), Some("2025-12-31"));
        assert_eq!(add_days("bad", 1), None);
    }

    #[test]
    fn orthodox_easter_known_dates() {
        // Verified against the Coptic calendar: 2025-04-20, 2026-04-12, 2024-05-05.
        assert_eq!(orthodox_easter_gregorian(2025), Some((4, 20)));
        assert_eq!(orthodox_easter_gregorian(2026), Some((4, 12)));
        assert_eq!(orthodox_easter_gregorian(2024), Some((5, 5)));
        assert_eq!(orthodox_easter_gregorian(1899), None);
        assert_eq!(orthodox_easter_gregorian(2100), None);
    }

    #[test]
    fn coptic_seasons() {
        // Resurrection: Easter Sunday 2025-04-20 and mid-Pentecost.
        assert_eq!(coptic_season("2025-04-20"), Season::Resurrection);
        assert_eq!(coptic_season("2025-05-15"), Season::Resurrection);
        // Last day of the Holy Fifty (2025-06-08) still Resurrection.
        assert_eq!(coptic_season("2025-06-08"), Season::Resurrection);
        // GreatFast: 55 days before Easter 2025-02-24 .. Easter-1 2025-04-19.
        assert_eq!(coptic_season("2025-03-10"), Season::GreatFast);
        assert_eq!(coptic_season("2025-04-19"), Season::GreatFast);
        assert_eq!(coptic_season("2025-02-24"), Season::GreatFast);
        // Annunciation window Apr 6..8 beats the fast tint.
        assert_eq!(coptic_season("2025-04-07"), Season::Annunciation);
        // Nativity fast + feast.
        assert_eq!(coptic_season("2025-12-15"), Season::NativityFast);
        assert_eq!(coptic_season("2026-01-01"), Season::NativityFast);
        assert_eq!(coptic_season("2026-01-07"), Season::Nativity);
        assert_eq!(coptic_season("2026-01-05"), Season::NativityFast);
        // Ordinary day.
        assert_eq!(coptic_season("2025-07-15"), Season::Ordinary);
        assert_eq!(coptic_season("bad-date"), Season::Ordinary);
        // Labels exist for every season.
        for s in [
            Season::NativityFast,
            Season::Nativity,
            Season::Annunciation,
            Season::GreatFast,
            Season::Resurrection,
            Season::Ordinary,
        ] {
            assert!(!s.label_ar().is_empty());
        }
    }

    #[test]
    fn relative_time_ar_verbatim() {
        assert_eq!(relative_time_ar(30_000, "2026-01-01"), "الآن");
        assert_eq!(relative_time_ar(5 * 60_000, "2026-01-01"), "منذ 5 دقيقة");
        assert_eq!(relative_time_ar(3 * 3_600_000, "2026-01-01"), "منذ 3 ساعة");
        assert_eq!(relative_time_ar(2 * 86_400_000, "2026-01-01"), "منذ 2 يوم");
        assert_eq!(
            relative_time_ar(10 * 86_400_000, "15/06"),
            "\u{2066}15/06\u{2069}"
        );
        // Negative (future) timestamps read as "الآن" like the JS Math.floor path.
        assert_eq!(relative_time_ar(-45_000, "x"), "الآن");
    }
}
