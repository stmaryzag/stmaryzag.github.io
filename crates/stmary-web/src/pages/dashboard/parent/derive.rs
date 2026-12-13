//! Derived-signal refresh + pure display computations for the parent
//! dashboard. ALL gamification math is `stmary-core` (`compute_total_xp`,
//! `compute_month_points`, `compute_streak`, `compute_level`,
//! `check_unlocked_badges`); this file only wires it to signals and adds
//! view-shaped helpers (Sunday-aligned 8-week attendance buckets + 4-week
//! rate, month leaderboard, per-tab feeds). Parent state is READ-ONLY.

use leptos::prelude::*;

use stmary_core::gamification::{
    check_unlocked_badges, compute_level, compute_month_points, compute_streak, compute_total_xp,
    BadgeCheckContext, ComputedLevel,
};
use stmary_core::model::activity::PointLog;
use stmary_core::timeutil::{add_days, parse_date_days, weekday};

use super::super::deacon::{birthday_is_today, now_epoch_ms};
use super::state::ParentState;

/// "YYYY-MM-DD" of an ISO datetime (or of an already-short date).
fn day_of(date: &str) -> &str {
    date.get(..10).unwrap_or(date)
}

/// One leaderboard row (view-shaped) — child highlight flag included.
#[derive(Clone)]
pub struct ParentLeaderRow {
    pub id: String,
    pub name: String,
    pub photo: Option<String>,
    pub points: i64,
    pub is_child: bool,
}

/// One Sunday-aligned week bucket for the attendance chart.
#[derive(Clone)]
pub struct WeekBucket {
    pub label: String,
    pub count: u32,
}

impl ParentState {
    /// Installs the derived-signal refresh effect (reads raw snapshots,
    /// writes derived signals — disjoint sets, so no loop).
    pub fn start_derived(&self) {
        let state = *self;
        Effect::new(move |_| {
            state.refresh();
        });
    }

    fn refresh(&self) {
        let log = self.points_log.get();
        let group_log = self.group_log.get();
        let att = self.attendance.get();
        let subs = self.submissions.get();
        let history = self.history.get();

        let total_xp = compute_total_xp(&log);
        let month_points = compute_month_points(&log, &self.month_key.get());
        let dates: Vec<&str> = att
            .iter()
            .map(|r| r.date.as_deref().unwrap_or(""))
            .map(day_of)
            .collect();
        let streak = compute_streak(&dates, now_epoch_ms());

        // Attendance rate (live): sum of the last-4 week buckets vs ~6
        // sessions per month, capped at 100.
        let buckets = self.week_buckets();
        let last4: u32 = buckets.iter().rev().take(4).map(|w| w.count).sum();
        let rate = ((last4 as f64 / 6.0) * 100.0).round() as i64;
        self.attendance_rate.set(rate.clamp(0, 100));

        // Leaderboard + child rank (month totals per deacon, RAW points —
        // live `monthPointsByDeacon` sums `points || 0` including deductions).
        let month_key = self.month_key.get();
        let mut totals: Vec<(String, i64)> = Vec::new();
        for l in group_log
            .iter()
            .filter(|l| l.month_key.as_deref() == Some(&month_key))
        {
            if let Some(d) = l.deacon_id.clone() {
                match totals.iter_mut().find(|(id, _)| *id == d) {
                    Some(slot) => slot.1 += l.points.unwrap_or(0),
                    None => totals.push((d, l.points.unwrap_or(0))),
                }
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        let cid = self.child_id.get().unwrap_or_default();
        let rank = totals
            .iter()
            .position(|(id, _)| *id == cid)
            .map(|i| i as u32 + 1)
            .unwrap_or(0);
        self.child_rank.set(rank);
        self.leaderboard_len.set(totals.len() as u32);

        // Unlocked badges (live conservative defaults: top3/afteqad/hymns
        // are not directly known at this layer).
        let passed_quiz = subs.iter().filter(|s| s.passed == Some(true)).count() as u32;
        let perfect_quiz = subs
            .iter()
            .filter(|s| s.percentage.unwrap_or(0) >= 100)
            .count() as u32;
        let months_paid = history.iter().filter(|s| s.paid == Some(true)).count() as u32;
        let ctx = BadgeCheckContext {
            total_xp,
            attendance_count: att.len() as u32,
            attendance_streak: streak.current,
            quiz_passed_count: passed_quiz,
            perfect_quiz_count: perfect_quiz,
            subscription_months_paid: months_paid,
            top3_ranks: 0,
            afteqad_completed: 0,
            hymns_classes: 0,
            has_birthday_greeting: false,
        };
        let unlocked: Vec<String> = check_unlocked_badges(&ctx)
            .iter()
            .map(|b| b.id.to_string())
            .collect();

        self.total_xp.set(total_xp);
        self.month_points.set(month_points);
        self.streak.set(streak);
        self.unlocked_ids.set(unlocked);
    }

    /// Level info for the child's computed XP (reactive via total_xp).
    pub fn level(&self) -> ComputedLevel {
        compute_level(self.total_xp.get())
    }

    /// The last 8 Sunday-aligned week buckets (oldest first) with the
    /// attendance-record count in each `[Sunday..Saturday]` window.
    pub fn week_buckets(&self) -> Vec<WeekBucket> {
        let today = self.today.get();
        let att_days: Vec<i64> = self
            .attendance
            .get()
            .iter()
            .filter_map(|r| r.date.as_deref().map(day_of).and_then(parse_date_days))
            .collect();
        let dow = weekday(&today).unwrap_or(0) as i64;
        let latest_sunday = add_days(&today, -dow).unwrap_or(today);
        (0..8)
            .rev()
            .filter_map(|i| {
                let start = add_days(&latest_sunday, -7 * i)?;
                let s = parse_date_days(&start).unwrap_or_default();
                let count = att_days.iter().filter(|d| (**d - s).abs() <= 3).count() as u32;
                let label = start
                    .get(8..)
                    .map(|md| md.replace('-', "/"))
                    .unwrap_or_default();
                Some(WeekBucket { label, count })
            })
            .collect()
    }

    /// Points feed rows for the "نقاط ابنك" tab (filtered + capped at 20).
    pub fn filtered_points(&self, month_filter: &str) -> Vec<PointLog> {
        self.points_log
            .get()
            .into_iter()
            .filter(|l| month_filter == "all" || l.month_key.as_deref() == Some(month_filter))
            .take(20)
            .collect()
    }

    /// The month-key chips available in the points filter (desc).
    pub fn available_months(&self) -> Vec<String> {
        let mut m: Vec<String> = self
            .points_log
            .get()
            .iter()
            .filter_map(|l| l.month_key.clone())
            .collect();
        m.sort();
        m.dedup();
        m.reverse();
        m
    }

    /// Leaderboard rows (top 10 by month points, child highlighted).
    pub fn leaderboard(&self) -> Vec<ParentLeaderRow> {
        let cid = self.child_id.get().unwrap_or_default();
        let month_key = self.month_key.get();
        let group_log = self.group_log.get();
        let mut totals: Vec<(String, i64)> = Vec::new();
        for l in group_log
            .iter()
            .filter(|l| l.month_key.as_deref() == Some(&month_key))
        {
            if let Some(d) = l.deacon_id.clone() {
                match totals.iter_mut().find(|(id, _)| *id == d) {
                    Some(slot) => slot.1 += l.points.unwrap_or(0),
                    None => totals.push((d, l.points.unwrap_or(0))),
                }
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        let mut rows: Vec<ParentLeaderRow> = self
            .deacons
            .get()
            .into_iter()
            .map(|d| {
                let id = d.id.clone().unwrap_or_default();
                ParentLeaderRow {
                    points: totals
                        .iter()
                        .find(|(tid, _)| *tid == id)
                        .map(|(_, p)| *p)
                        .unwrap_or(0),
                    is_child: id == cid,
                    id,
                    name: d.full_name.clone().unwrap_or_else(|| "شماس".into()),
                    photo: d.photo_url.clone(),
                }
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.points));
        rows
    }

    /// Is the child's birthday today (festive hero accent — live parity)?
    pub fn birthday_today(&self) -> bool {
        birthday_is_today(
            self.child.get().and_then(|c| c.birth_date).as_deref(),
            &self.today.get(),
        )
    }
}
