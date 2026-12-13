//! Derived-signal refresh + pure display computations for the deacon
//! dashboard. ALL gamification math is `stmary-core` (`compute_level`,
//! `compute_streak`, `compute_total_xp`, `compute_month_points`,
//! `check_unlocked_badges`) — this file only wires it to the signals and
//! adds view-shaped helpers (sundays calendar, quiz window filter, afetqad
//! week filter, leaderboard entries, subject mastery, khorus goal).

use leptos::prelude::*;

use stmary_core::gamification::{
    check_unlocked_badges, compute_level, compute_month_points, compute_streak, compute_total_xp,
    BadgeCheckContext, ComputedLevel,
};
use stmary_core::model::activity::PointLog;
use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::quiz::Quiz;
use stmary_core::model::study::StudySubject;
use stmary_core::timeutil::{add_days, parse_date_days};

use super::state::{now_epoch_ms, DeaconState};
use crate::store::group::GroupStore;

/// "YYYY-MM-DD" of an ISO datetime (or of an already-short date).
fn day_of(date: &str) -> &str {
    date.get(..10).unwrap_or(date)
}

impl DeaconState {
    /// Installs the derived-signal refresh effect (reads raw snapshots,
    /// writes derived signals — disjoint sets, so no loop).
    pub fn start_derived(&self) {
        let state = *self;
        let groups: GroupStore = expect_context();
        Effect::new(move |_| {
            state.refresh(&groups);
        });
    }

    fn refresh(&self, groups: &GroupStore) {
        let log = self.points_log.get();
        let group_log = self.group_log.get();
        let att = self.attendance.get();
        let subs = self.submissions.get();
        let sub_doc = self.subscription.get();
        let afetqad = self.afetqad.get();
        let uid = self.uid.get();

        let total_xp = compute_total_xp(&log);
        let month_points = compute_month_points(&log, &self.month_key.get());
        let dates: Vec<&str> = att
            .iter()
            .map(|r| r.date.as_deref().unwrap_or(""))
            .map(day_of)
            .collect();
        let streak = compute_streak(&dates, now_epoch_ms());
        let sundays = self.sundays();
        let attended_count = sundays.iter().filter(|(_, hit)| *hit).count() as f64;
        let attendance_pct = (attended_count / sundays.len().max(1) as f64 * 100.0) as i64;
        let quizzes_passed = subs.iter().filter(|s| s.passed == Some(true)).count() as u32;
        let perfect = subs
            .iter()
            .filter(|s| s.percentage.unwrap_or(0) >= 100)
            .count() as u32;
        let (rank, total) = month_rank_of(&group_log, &self.month_key.get(), &uid);
        let ctx = BadgeCheckContext {
            total_xp,
            attendance_count: att.len() as u32,
            attendance_streak: streak.current,
            quiz_passed_count: quizzes_passed,
            perfect_quiz_count: perfect,
            subscription_months_paid: u32::from(sub_doc.is_some_and(|s| s.paid == Some(true))),
            top3_ranks: u32::from((1..=3).contains(&rank)),
            afteqad_completed: afetqad
                .iter()
                .filter(|t| t.status.as_deref() == Some("completed"))
                .count() as u32,
            hymns_classes: 0, // live parity (known simplification)
            has_birthday_greeting: self.birthday_today.get(),
        };
        let unlocked: Vec<String> = check_unlocked_badges(&ctx)
            .iter()
            .map(|b| b.id.to_string())
            .collect();
        // afetqad call points: khorus settings preferred, system-settings
        // fallback (50 default) — plan §6 / §5.
        let group_pts = groups
            .find(&self.group_id.get())
            .and_then(|g| g.settings)
            .and_then(|s| s.afteqad_call_points);
        let sys_pts = self.settings.get().and_then(|s| s.afteqad_call_points);
        self.call_points.set(group_pts.or(sys_pts).unwrap_or(50));

        self.total_xp.set(total_xp);
        self.month_points.set(month_points);
        self.streak.set(streak);
        self.attendance_pct.set(attendance_pct);
        self.quizzes_passed.set(quizzes_passed as i64);
        self.badge_ctx.set(ctx);
        self.badges_count.set(unlocked.len() as i64);
        self.unlocked_ids.set(unlocked);
        self.month_rank.set((rank, total));
    }

    /// Level info for the current computed XP (reactive via total_xp).
    pub fn level(&self) -> ComputedLevel {
        compute_level(self.total_xp.get())
    }

    /// The last `n` Sundays (oldest → newest) with an attended flag
    /// (±2-day window per the live calendar).
    pub fn sundays(&self) -> Vec<(String, bool)> {
        let today = self.today.get();
        let weekday = stmary_core::timeutil::weekday(&today).unwrap_or(0);
        let latest_sunday = add_days(&today, -(weekday as i64)).unwrap_or(today);
        // Attendance dates are ISO datetimes ("YYYY-MM-DDTHH:mm:ssZ") —
        // truncate to the calendar day before the strict date parse.
        let att_days: Vec<i64> = self
            .attendance
            .get()
            .iter()
            .filter_map(|r| r.date.as_deref().map(day_of).and_then(parse_date_days))
            .collect();
        (0..8)
            .filter_map(|i| add_days(&latest_sunday, -7 * i))
            .map(|sunday| {
                let hit = att_days
                    .iter()
                    .any(|d| (d - parse_date_days(&sunday).unwrap_or_default()).abs() <= 2);
                (sunday, hit)
            })
            .collect()
    }

    /// 4-week attendance counts (sparkline values; oldest bucket first).
    pub fn week_counts(&self) -> Vec<f64> {
        let att_days: Vec<i64> = self
            .attendance
            .get()
            .iter()
            .filter_map(|r| r.date.as_deref().map(day_of).and_then(parse_date_days))
            .collect();
        (0..4)
            .rev()
            .map(|w| {
                let anchor = add_days(&self.today.get(), -7 * w).unwrap_or_default();
                let a = parse_date_days(&anchor).unwrap_or_default();
                att_days.iter().filter(|d| (**d - a).abs() <= 3).count() as f64
            })
            .collect()
    }

    /// Active quizzes in their start/end window visible to my khorus
    /// (live filter parity, client-side group check).
    pub fn visible_quizzes(&self) -> Vec<Quiz> {
        let gid = self.group_id.get();
        let today = self.today.get();
        self.quizzes
            .get()
            .into_iter()
            .filter(|q| {
                if q.active != Some(true) {
                    return false;
                }
                let group_ok = q
                    .group_id
                    .as_deref()
                    .is_some_and(|g| g == "all" || g == gid);
                let start_ok = q
                    .start_date
                    .as_deref()
                    .map(day_of)
                    .is_none_or(|s| s <= today.as_str());
                let end_ok = q
                    .end_date
                    .as_deref()
                    .map(day_of)
                    .is_none_or(|e| e >= today.as_str());
                group_ok && start_ok && end_ok
            })
            .collect()
    }

    /// My afetqad tasks: current liturgical week preferred, pending first,
    /// newest first, deduped by target (live ordering semantics).
    pub fn visible_afetqad(&self) -> Vec<AfetqadAssignment> {
        let mut all = self.afetqad.get();
        let current_week = stmary_core::timeutil::liturgical_week_key(&self.today.get());
        let in_week: Vec<AfetqadAssignment> = all
            .iter()
            .filter(|t| {
                t.week_key
                    .as_deref()
                    .is_some_and(|w| Some(w) == current_week.as_deref())
            })
            .cloned()
            .collect();
        if !in_week.is_empty() {
            all = in_week;
        }
        all.sort_by(|a, b| {
            let done = |t: &AfetqadAssignment| i32::from(t.status.as_deref() == Some("completed"));
            done(a).cmp(&done(b)).then(
                b.created_at
                    .as_deref()
                    .unwrap_or("")
                    .cmp(a.created_at.as_deref().unwrap_or("")),
            )
        });
        let mut seen: Vec<String> = Vec::new();
        all.into_iter()
            .filter(|t| match t.target_id.as_deref() {
                Some(target) if !target.is_empty() => {
                    if seen.contains(&target.to_string()) {
                        false
                    } else {
                        seen.push(target.to_string());
                        true
                    }
                }
                _ => true,
            })
            .collect()
    }

    /// Per-subject mastery: passed submissions ÷ available quizzes (the
    /// hymn-mastery progress rings of §9.2 c).
    pub fn subject_mastery(&self) -> Vec<(StudySubject, u32, u32)> {
        let gid = self.group_id.get();
        let quizzes = self.quizzes.get();
        let submissions = self.submissions.get();
        StudySubject::ALL
            .into_iter()
            .map(|subject| {
                let quiz_ids: Vec<&str> = quizzes
                    .iter()
                    .filter(|q| {
                        q.subject == Some(subject)
                            && q.group_id
                                .as_deref()
                                .is_some_and(|g| g == "all" || g == gid)
                    })
                    .filter_map(|q| q.id.as_deref())
                    .collect();
                let passed = submissions
                    .iter()
                    .filter(|s| {
                        s.passed == Some(true)
                            && s.quiz_id
                                .as_deref()
                                .is_some_and(|id| quiz_ids.contains(&id))
                    })
                    .count() as u32;
                (subject, quiz_ids.len() as u32, passed)
            })
            .collect()
    }

    /// Khorus collective monthly goal: distinct deacons with attendance-born
    /// points this month vs the roster (§9.2 d).
    pub fn khorus_goal(&self) -> (usize, usize) {
        let group_log = self.group_log.get();
        let mut attended: Vec<&str> = Vec::new();
        for l in group_log.iter() {
            if attendance_born(l) && l.month_key.as_deref() == Some(&self.month_key.get()) {
                if let Some(d) = l.deacon_id.as_deref() {
                    if !attended.contains(&d) {
                        attended.push(d);
                    }
                }
            }
        }
        (attended.len(), self.deacons.get().len())
    }

    /// Leaderboard entries (top by XP; me highlighted, my XP computed).
    pub fn leaderboard(&self) -> Vec<LeaderEntry> {
        let group_log = self.group_log.get();
        let uid = self.uid.get();
        let my_xp = self.total_xp.get();
        let mut xp_map: std::collections::HashMap<String, i64> = Default::default();
        let mut month_map: std::collections::HashMap<String, i64> = Default::default();
        for l in group_log.iter() {
            let pts = l.points.unwrap_or(0).max(0);
            if let Some(d) = l.deacon_id.as_deref() {
                *xp_map.entry(d.to_string()).or_insert(0) += pts;
                if l.month_key.as_deref() == Some(&self.month_key.get()) {
                    *month_map.entry(d.to_string()).or_insert(0) += pts;
                }
            }
        }
        let mut entries: Vec<LeaderEntry> = self
            .deacons
            .get()
            .into_iter()
            .map(|d| {
                let id = d.id.clone().unwrap_or_default();
                let is_me = id == uid;
                let xp = if is_me {
                    my_xp
                } else {
                    xp_map
                        .get(&id)
                        .copied()
                        .unwrap_or_else(|| d.total_xp.unwrap_or(0))
                };
                let month = month_map.get(&id).copied().unwrap_or(0);
                LeaderEntry {
                    id,
                    name: d.full_name.clone().unwrap_or_else(|| "شماس".into()),
                    photo: d.photo_url.clone(),
                    xp,
                    month,
                    is_me,
                }
            })
            .collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.xp));
        entries
    }
}

/// An attendance/subscription points entry that came from attendance
/// (positive, non-manual/quiz/subscription sources).
fn attendance_born(l: &PointLog) -> bool {
    let pts = l.points.unwrap_or(0);
    if pts <= 0 {
        return false;
    }
    if l.is_subscription == Some(true) {
        return false;
    }
    !matches!(
        l.activity_type_id.as_deref(),
        Some("manual") | Some("quiz") | Some("subscription")
    )
}

/// Month rank (rank, total) from the group log (positives per deacon).
fn month_rank_of(group_log: &[PointLog], month_key: &str, uid: &str) -> (u32, u32) {
    let mut totals: Vec<(String, i64)> = Vec::new();
    for l in group_log
        .iter()
        .filter(|l| l.month_key.as_deref() == Some(month_key))
    {
        if let Some(d) = l.deacon_id.clone() {
            let pts = l.points.unwrap_or(0).max(0);
            if let Some(slot) = totals.iter_mut().find(|(id, _)| *id == d) {
                slot.1 += pts;
            } else {
                totals.push((d, pts));
            }
        }
    }
    totals.sort_by_key(|t| std::cmp::Reverse(t.1));
    let rank = totals
        .iter()
        .position(|(id, _)| id == uid)
        .map(|i| i as u32 + 1)
        .unwrap_or(0);
    (rank, totals.len() as u32)
}

/// One leaderboard row (view-shaped).
#[derive(Clone)]
pub struct LeaderEntry {
    pub id: String,
    pub name: String,
    pub photo: Option<String>,
    pub xp: i64,
    pub month: i64,
    pub is_me: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_rank_orders_positives_desc() {
        let log = vec![
            pl("a", 100, "2026-01"),
            pl("b", 300, "2026-01"),
            pl("a", -50, "2026-01"),
            pl("c", 90, "2026-01"),
            pl("a", 100, "2025-12"),
        ];
        assert_eq!(month_rank_of(&log, "2026-01", "b"), (1, 3));
        assert_eq!(month_rank_of(&log, "2026-01", "a"), (2, 3));
        assert_eq!(month_rank_of(&log, "2026-01", "c"), (3, 3));
        assert_eq!(month_rank_of(&log, "2026-01", "zz"), (0, 3));
        assert_eq!(month_rank_of(&log, "2025-12", "a"), (1, 1));
    }

    #[test]
    fn attendance_born_filters_manual_quiz_subscription() {
        assert!(attendance_born(&pl("a", 100, "m")));
        assert!(!attendance_born(&pl("a", -20, "m")));
        assert!(!attendance_born(&pl("a", 15, "m"))); // manual
        let mut q = pl("a", 100, "m");
        q.activity_type_id = Some("quiz".into());
        assert!(!attendance_born(&q));
        let mut s = pl("a", 300, "m");
        s.is_subscription = Some(true);
        assert!(!attendance_born(&s));
    }

    fn pl(deacon: &str, points: i64, month: &str) -> PointLog {
        PointLog {
            deacon_id: Some(deacon.into()),
            points: Some(points),
            month_key: Some(month.into()),
            activity_type_id: (points == 15).then(|| "manual".to_string()),
            ..Default::default()
        }
    }
}
