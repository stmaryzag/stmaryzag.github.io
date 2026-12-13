//! Pure AdminDashboard derivations (no signals, no IO) — split out of
//! `state.rs` to respect the ≤400-non-test-line budget (same precedent as
//! stage A's `gamification/` split): the members-table `RoleFilter`, the
//! live role display order, the name/search helpers, the day-precision date
//! math and the live birthday split (today + same-month upcoming-7).

use stmary_core::model::user::User;
use stmary_core::roles::Role;
use stmary_core::timeutil::parse_date_days;

/// Role filter of the members table (live `<select>` values; default deacon).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RoleFilter {
    #[default]
    Deacon,
    All,
    Parent,
    Assistant,
    ChorusAdmin,
    Admin,
}

impl RoleFilter {
    /// Arabic label (live options verbatim, same order).
    pub fn label(self) -> &'static str {
        match self {
            RoleFilter::Deacon => "الشمامسة",
            RoleFilter::All => "كل الأدوار",
            RoleFilter::Parent => "أولياء الأمور",
            RoleFilter::Assistant => "الخدام",
            RoleFilter::ChorusAdmin => "أدمن الخورس",
            RoleFilter::Admin => "المدراء",
        }
    }

    /// All options in live `<select>` order (key, label).
    pub fn options() -> Vec<(String, String)> {
        [
            RoleFilter::Deacon,
            RoleFilter::All,
            RoleFilter::Parent,
            RoleFilter::Assistant,
            RoleFilter::ChorusAdmin,
            RoleFilter::Admin,
        ]
        .iter()
        .map(|f| (f.key().to_string(), f.label().to_string()))
        .collect()
    }

    pub fn key(self) -> &'static str {
        match self {
            RoleFilter::Deacon => "deacon",
            RoleFilter::All => "all",
            RoleFilter::Parent => "parent",
            RoleFilter::Assistant => "assistant",
            RoleFilter::ChorusAdmin => "chorus_admin",
            RoleFilter::Admin => "admin",
        }
    }

    pub fn from_key(key: &str) -> RoleFilter {
        match key {
            "all" => RoleFilter::All,
            "parent" => RoleFilter::Parent,
            "assistant" => RoleFilter::Assistant,
            "chorus_admin" => RoleFilter::ChorusAdmin,
            "admin" => RoleFilter::Admin,
            _ => RoleFilter::Deacon,
        }
    }

    pub(crate) fn matches(self, u: &User) -> bool {
        match self {
            RoleFilter::All => true,
            RoleFilter::Deacon => u.role == Some(Role::Deacon),
            RoleFilter::Parent => u.role == Some(Role::Parent),
            RoleFilter::Assistant => u.role == Some(Role::Assistant),
            RoleFilter::ChorusAdmin => u.role == Some(Role::ChorusAdmin),
            RoleFilter::Admin => u.role == Some(Role::Admin),
        }
    }
}

/// Live role display order: admin, assistant, chorus_admin, deacon, parent.
pub(crate) fn role_order(u: &User) -> u8 {
    match u.role {
        Some(Role::Admin) => 0,
        Some(Role::Assistant) => 1,
        Some(Role::ChorusAdmin) => 2,
        Some(Role::Deacon) => 3,
        Some(Role::Parent) => 4,
        None => 99,
    }
}

pub(crate) fn full_name(u: &User) -> String {
    u.full_name.clone().unwrap_or_default()
}

/// "YYYY-MM-DD[THH:mm:ssZ]"-ish → epoch ms (day precision; live uses full
/// timestamp precision but the 14-day window makes days equivalent).
pub(crate) fn date_ms(iso: Option<&str>) -> Option<i64> {
    parse_date_days(iso?.get(..10)?).map(|d| d * 86_400_000)
}

/// Day + month of a birth date (both live formats: YYYY-MM-DD / DD-MM-YYYY /
/// DD/MM/YYYY); `None` when unparseable.
pub fn birth_day_month(birth_date: Option<&str>) -> Option<(u32, u32)> {
    let clean = birth_date.map(str::trim).filter(|b| !b.is_empty())?;
    let sep = if clean.contains('/') { '/' } else { '-' };
    let parts: Vec<&str> = clean.split(sep).collect();
    if parts.len() != 3 {
        return None;
    }
    let (day, month) = if parts[0].len() == 4 {
        (parts[2], parts[1])
    } else {
        (parts[0], parts[1])
    };
    Some((day.parse().ok()?, month.parse().ok()?))
}

/// Live birthday split: today (day+month match) + upcoming (same month,
/// day > today, day ≤ today+7 — month rollover NOT handled, live parity).
pub fn split_birthdays(deacons: &[User], today: &str) -> (Vec<User>, Vec<User>) {
    let mut parts = today.split('-');
    let (ty, tm, td) = (parts.next(), parts.next(), parts.next());
    let _ = ty;
    let (Some(tm), Some(td)) = (tm, td) else {
        return (Vec::new(), Vec::new());
    };
    let (Ok(tm), Ok(td)) = (tm.parse::<u32>(), td.parse::<u32>()) else {
        return (Vec::new(), Vec::new());
    };
    let mut todays = Vec::new();
    let mut upcoming = Vec::new();
    for d in deacons {
        let Some((b_day, b_month)) = birth_day_month(d.birth_date.as_deref()) else {
            continue;
        };
        if b_day == td && b_month == tm {
            todays.push(d.clone());
        } else if b_month == tm && b_day > td && b_day <= td + 7 {
            upcoming.push(d.clone());
        }
    }
    (todays, upcoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deacon(birth: Option<&str>) -> User {
        User {
            id: Some("u".into()),
            role: Some(Role::Deacon),
            full_name: Some("شماس".into()),
            birth_date: birth.map(str::to_string),
            ..User::default()
        }
    }

    #[test]
    fn birth_day_month_both_live_formats() {
        assert_eq!(birth_day_month(Some("2010-05-04")), Some((4, 5)));
        assert_eq!(birth_day_month(Some("04-05-2010")), Some((4, 5)));
        assert_eq!(birth_day_month(Some("04/05/2010")), Some((4, 5)));
        assert_eq!(birth_day_month(Some("05-04")), None);
        assert_eq!(birth_day_month(Some("")), None);
        assert_eq!(birth_day_month(None), None);
    }

    #[test]
    fn split_birthdays_today_and_same_month_upcoming() {
        let deacons = vec![
            deacon(Some("2010-05-04")),
            deacon(Some("07-05-2011")),
            deacon(Some("20-05-2012")), // same month but > today+7
            deacon(Some("03-05-2013")), // before today — not upcoming
            deacon(Some("04-06-2014")), // next month — live quirk: excluded
            deacon(None),
        ];
        let (today, upcoming) = split_birthdays(&deacons, "2026-05-04");
        assert_eq!(today.len(), 1);
        assert_eq!(upcoming.len(), 1);
        assert_eq!(upcoming[0].birth_date.as_deref(), Some("07-05-2011"));
    }

    #[test]
    fn role_filter_keys_round_trip() {
        for f in [
            RoleFilter::Deacon,
            RoleFilter::All,
            RoleFilter::Parent,
            RoleFilter::Assistant,
            RoleFilter::ChorusAdmin,
            RoleFilter::Admin,
        ] {
            assert_eq!(RoleFilter::from_key(f.key()), f);
        }
        assert_eq!(RoleFilter::default(), RoleFilter::Deacon);
        // Unknown keys fall back to the default deacon filter.
        assert_eq!(RoleFilter::from_key("junk"), RoleFilter::Deacon);
    }

    #[test]
    fn role_order_matches_live_table_order() {
        let of = |role| {
            let u = User {
                role: Some(role),
                ..User::default()
            };
            role_order(&u)
        };
        assert_eq!(of(Role::Admin), 0);
        assert_eq!(of(Role::Assistant), 1);
        assert_eq!(of(Role::ChorusAdmin), 2);
        assert_eq!(of(Role::Deacon), 3);
        assert_eq!(of(Role::Parent), 4);
        assert_eq!(role_order(&User::default()), 99);
    }
}
