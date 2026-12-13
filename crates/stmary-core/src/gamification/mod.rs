//! Gamification engine — VERBATIM port of the live `src/lib/gamification.ts`
//! (RUST_REBUILD_PLAN §9.1: the LIVE catalog is sacred; values/titles/colors/
//! icons/perks/xpRewards/checkKey thresholds are byte-identical — see
//! [`catalog`]).
//!
//! Port notes (JS → Rust):
//! - `computeLevel` → [`compute_level`] (same scan, same clamping, f64 percent).
//! - `computeStreak` → [`compute_streak`] with the 14-day TOLERANCE and the
//!   ">14 days since last attendance ⇒ current = 0" reset; `now` is injected
//!   (epoch ms) to keep the function pure/tz-free (JS used `Date.now()`).
//! - `checkUnlockedBadges` → [`check_unlocked_badges`] with identical thresholds.
//! - `computeTotalXP`/`computeMonthPoints` sum POSITIVE points_log entries only.
//! - `fireConfetti`/`animateNumber` are DOM effects → they live in stmary-web
//!   (stage B2), NOT in this pure core.
//!
//! The legacy 5-tier ladder (`src/utils/levels.ts`) is deliberately NOT ported
//! (§9.1: legacy global `level_N` docs are never read).

pub mod catalog;

pub use catalog::{
    get_rank_info, rank_for_level, Badge, CheckKey, LevelProgression, Rank, RankInfo, BADGES,
    LEVEL_PROGRESSION,
};

use crate::model::PointLog;

const MS_PER_DAY: i64 = 86_400_000;
const TOLERANCE_DAYS: i64 = 14;

/// `computeLevel` port — full level state for a total XP value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComputedLevel {
    pub level: &'static LevelProgression,
    pub next_level: Option<&'static LevelProgression>,
    pub current_xp: i64,
    pub xp_into_level: i64,
    pub xp_for_next_level: i64,
    /// 0..=100 (100 at max level).
    pub progress_percent: f64,
    pub rank: Rank,
}

/// `computeLevel(totalXP)` verbatim scan: highest tier whose `minXp <= totalXP`.
pub fn compute_level(total_xp: i64) -> ComputedLevel {
    let mut current: &LevelProgression = &LEVEL_PROGRESSION[0];
    let mut next: Option<&LevelProgression> = None;
    for (i, tier) in LEVEL_PROGRESSION.iter().enumerate() {
        if total_xp >= tier.min_xp {
            current = tier;
            next = LEVEL_PROGRESSION.get(i + 1);
        } else {
            break;
        }
    }
    let xp_into_level = total_xp - current.min_xp;
    let xp_for_next_level = next.map_or(0, |n| n.min_xp - current.min_xp);
    let progress_percent = next.map_or(100.0, |_| {
        let span = xp_for_next_level.max(1) as f64;
        (xp_into_level as f64 / span * 100.0).min(100.0)
    });
    ComputedLevel {
        level: current,
        next_level: next,
        current_xp: total_xp,
        xp_into_level,
        xp_for_next_level,
        progress_percent,
        rank: rank_for_level(current.level),
    }
}

/// `computeStreak` port. `attendance_dates` are "YYYY-MM-DD" strings;
/// `now_epoch_ms` replaces JS `Date.now()` (keeps the fn pure/tz-free).
/// 14-day TOLERANCE, current-from-latest, longest run, stale-reset > 14 days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Streak {
    pub current: u32,
    pub longest: u32,
}

pub fn compute_streak(attendance_dates: &[&str], now_epoch_ms: i64) -> Streak {
    // Unparseable entries cannot be ordered; the JS NaN comparisons would
    // simply break runs — closest correct behavior is to drop them.
    let mut days: Vec<i64> = attendance_dates
        .iter()
        .filter_map(|d| crate::timeutil::parse_date_days(d))
        .collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() {
        return Streak {
            current: 0,
            longest: 0,
        };
    }

    // Current streak: walk backwards from the most recent attendance.
    let mut current: u32 = 1;
    for i in (1..days.len()).rev() {
        let diff_days = days[i] - days[i - 1];
        if diff_days <= TOLERANCE_DAYS {
            current += 1;
        } else {
            break;
        }
    }

    // Longest streak: forward scan of consecutive (<=14d) runs.
    let mut longest: u32 = 1;
    let mut run: u32 = 1;
    for i in 1..days.len() {
        let diff_days = days[i] - days[i - 1];
        if diff_days <= TOLERANCE_DAYS {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 1;
        }
    }

    // Reset: most recent attendance older than TOLERANCE ⇒ current = 0.
    let last_ms = days[days.len() - 1] * MS_PER_DAY;
    if now_epoch_ms - last_ms > TOLERANCE_DAYS * MS_PER_DAY {
        current = 0;
    }

    Streak {
        current,
        longest: longest.max(current),
    }
}

/// `computeTotalXP`: XP is the sum of POSITIVE points_log entries (§5.2 parity).
pub fn compute_total_xp(points_log: &[PointLog]) -> i64 {
    points_log
        .iter()
        .map(|l| l.points.unwrap_or(0))
        .filter(|p| *p > 0)
        .sum()
}

/// `computeMonthPoints`: positive points for one monthKey ("YYYY-MM").
pub fn compute_month_points(points_log: &[PointLog], month_key: &str) -> i64 {
    points_log
        .iter()
        .filter(|l| l.month_key.as_deref().unwrap_or("") == month_key)
        .map(|l| l.points.unwrap_or(0))
        .filter(|p| *p > 0)
        .sum()
}

/// `BadgeCheckContext` port — the deacon state needed by `checkUnlockedBadges`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BadgeCheckContext {
    pub total_xp: i64,
    pub attendance_count: u32,
    pub attendance_streak: u32,
    pub quiz_passed_count: u32,
    pub perfect_quiz_count: u32,
    pub subscription_months_paid: u32,
    pub top3_ranks: u32,
    pub afteqad_completed: u32,
    pub hymns_classes: u32,
    pub has_birthday_greeting: bool,
}

impl BadgeCheckContext {
    /// Does a single badge unlock under this context? (threshold parity).
    pub fn unlocks(&self, key: CheckKey) -> bool {
        match key {
            CheckKey::FirstAttendance => self.attendance_count >= 1,
            CheckKey::Streak7 => self.attendance_streak >= 7,
            CheckKey::Streak30 => self.attendance_streak >= 30,
            CheckKey::PerfectQuiz => self.perfect_quiz_count >= 1,
            CheckKey::QuizMaster => self.quiz_passed_count >= 5,
            CheckKey::Subscription3m => self.subscription_months_paid >= 3,
            CheckKey::Top3Month => self.top3_ranks >= 1,
            CheckKey::HelpOthers => self.afteqad_completed >= 5,
            CheckKey::HymnsMaster => self.hymns_classes >= 20,
            CheckKey::Level5 => self.total_xp >= 1000,
            CheckKey::Level10 => self.total_xp >= 5500,
            CheckKey::BirthdayGreeted => self.has_birthday_greeting,
        }
    }
}

/// `checkUnlockedBadges` port — every badge whose threshold is met, in
/// catalog order.
pub fn check_unlocked_badges(ctx: &BadgeCheckContext) -> Vec<&'static Badge> {
    BADGES.iter().filter(|b| ctx.unlocks(b.check_key)).collect()
}

/// Look a badge up by its id (e.g. stored in `users.badges[]`).
pub fn badge_by_id(id: &str) -> Option<&'static Badge> {
    BADGES.iter().find(|b| b.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pl(points: i64, month: &str) -> PointLog {
        PointLog {
            points: Some(points),
            month_key: Some(month.to_string()),
            ..PointLog::default()
        }
    }

    #[test]
    fn compute_level_boundaries() {
        // Threshold boundaries: at minXp you are IN that tier.
        let l0 = compute_level(0);
        assert_eq!(l0.level.level, 1);
        assert_eq!(l0.next_level.map(|n| n.level), Some(2));
        assert_eq!(l0.rank, Rank::Bronze);
        assert_eq!(l0.progress_percent, 0.0);

        let l1 = compute_level(99);
        assert_eq!(l1.level.level, 1);
        let l2 = compute_level(100);
        assert_eq!(l2.level.level, 2);
        assert_eq!(l2.xp_into_level, 0);
        assert_eq!(l2.xp_for_next_level, 200);
        assert_eq!(l2.progress_percent, 0.0);

        // Mid-tier progress percent.
        let l5 = compute_level(1100);
        assert_eq!(l5.level.level, 5);
        assert_eq!(l5.xp_into_level, 100);
        assert_eq!(l5.xp_for_next_level, 500);
        assert!((l5.progress_percent - 20.0).abs() < 1e-9);
        assert_eq!(l5.rank, Rank::Silver);

        // Ranks at level boundaries.
        assert_eq!(compute_level(600).rank, Rank::Silver);
        assert_eq!(compute_level(2200).rank, Rank::Gold);
        assert_eq!(compute_level(3000).rank, Rank::Platinum);
        assert_eq!(compute_level(5500).rank, Rank::Diamond);

        // Max level: no next, progress 100, rank diamond.
        let max = compute_level(10000);
        assert!(max.next_level.is_none());
        assert_eq!(max.level.level, 12);
        assert_eq!(max.xp_for_next_level, 0);
        assert_eq!(max.progress_percent, 100.0);
        let over = compute_level(999_999);
        assert_eq!(over.level.level, 12);
        assert_eq!(over.progress_percent, 100.0);
    }

    #[test]
    fn streak_consecutive_weekly() {
        // 8 weekly attendances ⇒ current 8, longest 8 (gaps of 7d ≤ 14).
        let refs: Vec<&str> = vec![
            "2025-11-01",
            "2025-11-08",
            "2025-11-15",
            "2025-11-22",
            "2025-11-29",
            "2025-12-06",
            "2025-12-13",
            "2025-12-20",
        ];
        let now = crate::timeutil::parse_date_days("2025-12-20").unwrap() * MS_PER_DAY;
        let s = compute_streak(&refs, now);
        assert_eq!(
            s,
            Streak {
                current: 8,
                longest: 8
            }
        );
    }

    #[test]
    fn streak_gap_over_tolerance_resets_current() {
        // Gap of 15 days between two attendances breaks both runs.
        let now = crate::timeutil::parse_date_days("2025-06-16").unwrap() * MS_PER_DAY;
        let s = compute_streak(&["2025-06-01", "2025-06-16"], now);
        assert_eq!(s.current, 1);
        assert_eq!(s.longest, 1);
        // Exactly 14 days: within tolerance (<=).
        let now14 = crate::timeutil::parse_date_days("2025-06-15").unwrap() * MS_PER_DAY;
        let s14 = compute_streak(&["2025-06-01", "2025-06-15"], now14);
        assert_eq!(s14.current, 2);
    }

    #[test]
    fn streak_stale_over_14_days_resets_to_zero() {
        // Last attendance 15 days before "now" ⇒ current 0 but longest kept.
        let now = crate::timeutil::parse_date_days("2025-06-23").unwrap() * MS_PER_DAY;
        let s = compute_streak(&["2025-06-01", "2025-06-08"], now);
        assert_eq!(s.current, 0);
        assert_eq!(s.longest, 2);
        // Empty input.
        assert_eq!(
            compute_streak(&[], now),
            Streak {
                current: 0,
                longest: 0
            }
        );
        // Single fresh attendance.
        let now2 = crate::timeutil::parse_date_days("2025-06-02").unwrap() * MS_PER_DAY;
        assert_eq!(
            compute_streak(&["2025-06-01"], now2),
            Streak {
                current: 1,
                longest: 1
            }
        );
    }

    #[test]
    fn xp_math_sums_only_positive_entries() {
        let log = [
            pl(100, "2025-01"),
            pl(-30, "2025-01"),
            pl(50, "2025-02"),
            pl(0, "2025-02"),
        ];
        assert_eq!(compute_total_xp(&log), 150);
        assert_eq!(compute_month_points(&log, "2025-01"), 100);
        assert_eq!(compute_month_points(&log, "2025-02"), 50);
        assert_eq!(compute_month_points(&log, "2025-03"), 0);
        assert_eq!(compute_total_xp(&[]), 0);
    }

    #[test]
    fn badge_thresholds_boundary() {
        let ctx = |t: i64| BadgeCheckContext {
            total_xp: t,
            ..Default::default()
        };
        assert!(!ctx(999).unlocks(CheckKey::Level5));
        assert!(ctx(1000).unlocks(CheckKey::Level5));
        assert!(!ctx(5499).unlocks(CheckKey::Level10));
        assert!(ctx(5500).unlocks(CheckKey::Level10));
        assert!(!BadgeCheckContext::default().unlocks(CheckKey::QuizMaster));
        assert!(BadgeCheckContext {
            quiz_passed_count: 5,
            ..Default::default()
        }
        .unlocks(CheckKey::QuizMaster));
        assert!(!BadgeCheckContext {
            quiz_passed_count: 4,
            ..Default::default()
        }
        .unlocks(CheckKey::QuizMaster));
        assert!(BadgeCheckContext {
            hymns_classes: 20,
            ..Default::default()
        }
        .unlocks(CheckKey::HymnsMaster));
        assert!(!BadgeCheckContext {
            hymns_classes: 19,
            ..Default::default()
        }
        .unlocks(CheckKey::HymnsMaster));
        assert!(BadgeCheckContext {
            afteqad_completed: 5,
            ..Default::default()
        }
        .unlocks(CheckKey::HelpOthers));
        assert!(BadgeCheckContext {
            subscription_months_paid: 3,
            ..Default::default()
        }
        .unlocks(CheckKey::Subscription3m));
        assert!(BadgeCheckContext {
            attendance_streak: 30,
            ..Default::default()
        }
        .unlocks(CheckKey::Streak30));
        assert!(BadgeCheckContext {
            attendance_count: 1,
            ..Default::default()
        }
        .unlocks(CheckKey::FirstAttendance));
        assert!(BadgeCheckContext {
            perfect_quiz_count: 1,
            ..Default::default()
        }
        .unlocks(CheckKey::PerfectQuiz));
        assert!(BadgeCheckContext {
            top3_ranks: 1,
            ..Default::default()
        }
        .unlocks(CheckKey::Top3Month));
        assert!(BadgeCheckContext {
            has_birthday_greeting: true,
            ..Default::default()
        }
        .unlocks(CheckKey::BirthdayGreeted));
    }

    #[test]
    fn check_unlocked_badges_full_context() {
        let ctx = BadgeCheckContext {
            total_xp: 5500,
            attendance_count: 3,
            attendance_streak: 30,
            quiz_passed_count: 5,
            perfect_quiz_count: 1,
            subscription_months_paid: 3,
            top3_ranks: 1,
            afteqad_completed: 5,
            hymns_classes: 20,
            has_birthday_greeting: true,
        };
        let ids: Vec<&str> = check_unlocked_badges(&ctx).iter().map(|b| b.id).collect();
        assert_eq!(
            ids,
            vec![
                "first_attendance",
                "streak_7",
                "streak_30",
                "perfect_quiz",
                "quiz_master",
                "subscription_3m",
                "top_3_month",
                "help_others",
                "hymns_master",
                "level_5",
                "level_10",
                "birthday_greeted",
            ]
        );
        // Empty context unlocks nothing.
        assert!(check_unlocked_badges(&BadgeCheckContext::default()).is_empty());
        // streak_7 exactly at 7 unlocks; streak_30 needs 30.
        let s7 = BadgeCheckContext {
            attendance_streak: 7,
            ..Default::default()
        };
        let ids7: Vec<&str> = check_unlocked_badges(&s7).iter().map(|b| b.id).collect();
        assert_eq!(ids7, vec!["streak_7"]);
        // Badge lookup by id (users.badges[]).
        assert_eq!(
            badge_by_id("streak_7").map(|b| b.name),
            Some("أسبوع الإلتزام")
        );
        assert_eq!(badge_by_id("nonexistent"), None);
    }
}
