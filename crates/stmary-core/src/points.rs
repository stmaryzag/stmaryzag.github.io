//! Pure award/revert planning (RUST_REBUILD_PLAN §5.2 — "ONE write path:
//! `core::points::plan_award/plan_revert` + web writes").
//!
//! These are PLANS only — no I/O. The web layer executes them against
//! Firestore. Write semantics (byte-parity with the live app):
//! - award ⇒ write the points_log doc (deterministic id when the source has
//!   one; `addDoc` auto-id for manual & quiz) + refresh the
//!   `users.totalXP/currentLevel` cache + unlock badges + fan-out
//!   notifications (deacon AND linked parent);
//! - **revert = pure deletion** of the deterministic points_log doc (+ afteqad
//!   field-nulls). Compensating negative entries are NEVER written (§5.2);
//! - attendance award writes attendance_records + points; attendance revert
//!   deletes both (+ reverts afteqad rewards);
//! - subscription award writes points with `isSubscription: true`; revert
//!   deletes `sub_points_…`.

use crate::gamification::{check_unlocked_badges, compute_level, BadgeCheckContext, ComputedLevel};
use crate::ids;
use crate::model::{AttendanceRecord, PointLog};
use crate::timeutil;

/// What is being awarded (drives ids, reasons and badge deltas).
#[derive(Debug, Clone)]
pub enum AwardKind<'a> {
    /// Attendance toggle ON. `date` is "YYYY-MM-DD"; `record_date_time` is the
    /// ISO-Z timestamp written into both docs.
    Attendance {
        activity_type_id: &'a str,
        activity_name: &'a str,
        default_points: i64,
        date: &'a str,
        month_key: &'a str,
        record_date_time: &'a str,
        /// true for the bulk (جماعي) path — changes the reason string.
        bulk: bool,
    },
    /// Monthly subscription marked paid.
    Subscription {
        month_key: &'a str,
        month_name_ar: &'a str,
        year: i64,
        points: i64,
    },
    /// Afetqad caller reward (target attended the liturgy).
    AfteqadReward {
        assignment_id: &'a str,
        target_deacon_id: &'a str,
        target_deacon_name: &'a str,
        points: i64,
        attendance_date: &'a str,
        month_key: &'a str,
    },
    /// Quiz passed with a points reward.
    Quiz {
        quiz_id: &'a str,
        quiz_title: &'a str,
        points: i64,
        percentage: i64,
        passed: bool,
        month_key: &'a str,
    },
    /// Manual ±points (source 'manual').
    Manual {
        points: i64,
        reason: &'a str,
        month_key: &'a str,
    },
}

/// Users cache refresh derived from the award (`totalXP`/`currentLevel` are a
/// derived cache — §5.2; legacy users missing the fields get computed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserCacheRefresh {
    pub total_xp: i64,
    pub current_level: u32,
    pub level_title: &'static str,
    pub rank: crate::gamification::Rank,
}

impl UserCacheRefresh {
    fn from_total_xp(total_xp: i64) -> Self {
        let ComputedLevel { level, rank, .. } = compute_level(total_xp);
        UserCacheRefresh {
            total_xp,
            current_level: level.level,
            level_title: level.title,
            rank,
        }
    }
}

/// Assignment field updates of a successful afteqad reward
/// (`pointsAwarded:true, pointsAwardedAt, pointsLogId, awardedPoints,
/// attendanceDate`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AfteqadAwardUpdate {
    pub assignment_id: String,
    pub points_log_id: String,
    pub awarded_points: i64,
    pub attendance_date: String,
    pub points_awarded_at: String,
}

/// Notification fan-out targets (the web layer resolves the linked parent id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyTargets {
    pub deacon: bool,
    pub linked_parent: bool,
}

impl Default for NotifyTargets {
    fn default() -> Self {
        NotifyTargets {
            deacon: true,
            linked_parent: true,
        }
    }
}

/// The full award plan — exactly what to write.
#[derive(Debug, Clone, PartialEq)]
pub struct AwardPlan {
    /// Deterministic points_log doc id; `None` ⇒ `addDoc` auto-id
    /// (manual + quiz rewards, per plan §5.1).
    pub points_doc_id: Option<String>,
    /// The points_log entry to write.
    pub points_log: PointLog,
    /// attendance_record doc id + entry (attendance kind only).
    pub attendance_doc_id: Option<String>,
    pub attendance_record: Option<AttendanceRecord>,
    /// Afetqad assignment field updates (afteqad kind only).
    pub afteqad_update: Option<AfteqadAwardUpdate>,
    /// Refreshed users cache.
    pub user_cache: UserCacheRefresh,
    /// Badge ids newly unlocked by this award (write to users.badges + inbox).
    pub new_badges: Vec<&'static str>,
    /// Notification fan-out (deacon + linked parent).
    pub notify: NotifyTargets,
}

/// The revert plan — deletions only (never compensating negatives).
#[derive(Debug, Clone, PartialEq)]
pub struct RevertPlan {
    /// points_log docs to DELETE.
    pub delete_points_doc_ids: Vec<String>,
    /// attendance_record doc to DELETE (attendance revert).
    pub delete_attendance_doc_id: Option<String>,
    /// Afetqad assignment revert (attendance revert path, per eligible
    /// assignment — the caller queries them, then applies this plan).
    pub afteqad_revert: Option<AfteqadRevert>,
}

/// Afetqad reward revert: delete the stored `pointsLogId` doc and null the
/// assignment fields (`pointsAwarded:false; pointsAwardedAt/pointsLogId/
/// awardedPoints/attendanceDate:null` — plan §5.1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AfteqadRevert {
    pub assignment_id: String,
    /// The stored pointsLogId doc to delete (when present).
    pub points_log_id: Option<String>,
}

impl AfteqadRevert {
    /// Assignment fields to null on revert (pointsAwarded becomes `false`).
    pub const NULL_FIELDS: [&'static str; 4] = [
        "pointsAwardedAt",
        "pointsLogId",
        "awardedPoints",
        "attendanceDate",
    ];
}

/// Plan an award. `ctx_before` is the deacon's badge-check context BEFORE the
/// award (the plan computes the after-state, the new XP cache and the newly
/// unlocked badges). `now_ms` is the injection point for "now".
pub fn plan_award(
    kind: AwardKind<'_>,
    deacon_id: &str,
    group_id: &str,
    added_by: &str,
    now_ms: i64,
    ctx_before: &BadgeCheckContext,
) -> AwardPlan {
    let now_iso = timeutil::iso_z_from_epoch_ms(now_ms);
    let mut log = PointLog {
        deacon_id: Some(deacon_id.to_string()),
        date: Some(now_iso.clone()),
        added_by: Some(added_by.to_string()),
        group_id: Some(group_id.to_string()),
        ..PointLog::default()
    };
    let mut attendance: Option<(String, AttendanceRecord)> = None;
    let mut afteqad_update = None;
    let mut after = *ctx_before;
    let mut points_doc_id: Option<String> = None;

    match kind {
        AwardKind::Attendance {
            activity_type_id,
            activity_name,
            default_points,
            date,
            month_key,
            record_date_time,
            bulk,
        } => {
            let reason = if bulk {
                format!("حضور جماعي: {activity_name}")
            } else {
                format!("حضور: {activity_name}")
            };
            log.reason = Some(reason);
            log.points = Some(default_points);
            log.month_key = Some(month_key.to_string());
            log.activity_type_id = Some(activity_type_id.to_string());
            points_doc_id = Some(ids::attendance_points_id(deacon_id, activity_type_id, date));
            let record = AttendanceRecord {
                deacon_id: Some(deacon_id.to_string()),
                activity_type_id: Some(activity_type_id.to_string()),
                activity_name: Some(activity_name.to_string()),
                date: Some(record_date_time.to_string()),
                month_key: Some(month_key.to_string()),
                recorded_by: Some(added_by.to_string()),
                status: Some("confirmed".to_string()),
                timestamp: Some(now_iso.clone()),
                group_id: Some(group_id.to_string()),
                ..AttendanceRecord::default()
            };
            attendance = Some((
                ids::attendance_record_id(deacon_id, activity_type_id, date),
                record,
            ));
            after.total_xp += default_points.max(0);
            after.attendance_count += 1;
        }
        AwardKind::Subscription {
            month_key,
            month_name_ar,
            year,
            points: sub_points,
        } => {
            log.reason = Some(format!(
                "سداد اشتراك خورس الشمامسة الشهري ({month_name_ar} {year})"
            ));
            log.points = Some(sub_points);
            log.month_key = Some(month_key.to_string());
            log.is_subscription = Some(true);
            points_doc_id = Some(ids::subscription_points_id(deacon_id, month_key));
            after.total_xp += sub_points.max(0);
            after.subscription_months_paid += 1;
        }
        AwardKind::AfteqadReward {
            assignment_id,
            target_deacon_id,
            target_deacon_name,
            points: call_points,
            attendance_date,
            month_key,
        } => {
            log.reason = Some(format!(
                "مكافأة نجاح افتقاد الشماس ({target_deacon_name}) وحضوره القداس ✨"
            ));
            log.points = Some(call_points);
            log.month_key = Some(month_key.to_string());
            log.source = Some("afteqad_reward".to_string());
            log.afetqad_assignment_id = Some(assignment_id.to_string());
            log.target_deacon_id = Some(target_deacon_id.to_string());
            log.attendance_date = Some(attendance_date.to_string());
            points_doc_id = Some(ids::afteqad_reward_id(assignment_id, target_deacon_id));
            afteqad_update = Some(AfteqadAwardUpdate {
                assignment_id: assignment_id.to_string(),
                points_log_id: ids::afteqad_reward_id(assignment_id, target_deacon_id),
                awarded_points: call_points,
                attendance_date: attendance_date.to_string(),
                points_awarded_at: now_iso,
            });
            after.total_xp += call_points.max(0);
            after.afteqad_completed += 1;
        }
        AwardKind::Quiz {
            quiz_id: _,
            quiz_title,
            points: quiz_points,
            percentage,
            passed,
            month_key,
        } => {
            log.reason = Some(format!("اجتياز اختبار: {quiz_title}"));
            log.points = Some(quiz_points);
            log.month_key = Some(month_key.to_string());
            log.added_by = Some("system_quiz".to_string());
            log.activity_type_id = Some("quiz".to_string());
            if passed {
                after.quiz_passed_count += 1;
            }
            if percentage >= 100 {
                after.perfect_quiz_count += 1;
            }
            after.total_xp += quiz_points.max(0);
        }
        AwardKind::Manual {
            points: manual_points,
            reason,
            month_key,
        } => {
            log.reason = Some(reason.to_string());
            log.points = Some(manual_points);
            log.month_key = Some(month_key.to_string());
            log.source = Some("manual".to_string());
            log.activity_type_id = Some("manual".to_string());
            after.total_xp += manual_points.max(0);
        }
    }
    let before_ids: Vec<&str> = check_unlocked_badges(ctx_before)
        .iter()
        .map(|b| b.id)
        .collect();
    let new_badges: Vec<&'static str> = check_unlocked_badges(&after)
        .iter()
        .map(|b| b.id)
        .filter(|id| !before_ids.contains(id))
        .collect();

    let (attendance_doc_id, attendance_record) = match attendance {
        Some((id, rec)) => (Some(id), Some(rec)),
        None => (None, None),
    };

    AwardPlan {
        points_doc_id,
        points_log: log,
        attendance_doc_id,
        attendance_record,
        afteqad_update,
        user_cache: UserCacheRefresh::from_total_xp(after.total_xp),
        new_badges,
        notify: NotifyTargets::default(),
    }
}

/// Attendance unmark plan: delete the attendance record + the `att_pt_…`
/// points doc. (The live app also sweeps legacy random-id duplicates — an
/// I/O-side concern for the web layer.) Afteqad rewards for this deacon are
/// reverted via [`plan_afteqad_revert`] per eligible assignment.
pub fn plan_attendance_revert(deacon_id: &str, activity_id: &str, date: &str) -> RevertPlan {
    RevertPlan {
        delete_points_doc_ids: vec![ids::attendance_points_id(deacon_id, activity_id, date)],
        delete_attendance_doc_id: Some(ids::attendance_record_id(deacon_id, activity_id, date)),
        afteqad_revert: None,
    }
}

/// Subscription unmark plan: delete the `sub_points_…` points doc.
pub fn plan_subscription_revert(deacon_id: &str, month_key: &str) -> RevertPlan {
    RevertPlan {
        delete_points_doc_ids: vec![ids::subscription_points_id(deacon_id, month_key)],
        delete_attendance_doc_id: None,
        afteqad_revert: None,
    }
}

/// Manual-points undo plan: delete the doc (= undo semantics, plan §7).
pub fn plan_manual_revert(points_doc_id: &str) -> RevertPlan {
    RevertPlan {
        delete_points_doc_ids: vec![points_doc_id.to_string()],
        delete_attendance_doc_id: None,
        afteqad_revert: None,
    }
}

/// Afetqad reward revert plan (attendance-cancel path): delete the stored
/// points_log doc and null the assignment fields.
pub fn plan_afteqad_revert(assignment_id: &str, points_log_id: Option<String>) -> RevertPlan {
    RevertPlan {
        delete_points_doc_ids: points_log_id
            .as_deref()
            .map(|id| vec![id.to_string()])
            .unwrap_or_default(),
        delete_attendance_doc_id: None,
        afteqad_revert: Some(AfteqadRevert {
            assignment_id: assignment_id.to_string(),
            points_log_id,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamification::Rank;

    const NOW_MS: i64 = 1_767_225_600_000; // 2026-01-01T00:00:00Z

    fn ctx() -> BadgeCheckContext {
        BadgeCheckContext {
            total_xp: 950,
            ..Default::default()
        }
    }

    #[test]
    fn attendance_award_plan_is_byte_parity() {
        let plan = plan_award(
            AwardKind::Attendance {
                activity_type_id: "act1",
                activity_name: "القداس",
                default_points: 100,
                date: "2026-01-04",
                month_key: "2026-01",
                record_date_time: "2026-01-04T08:30:00Z",
                bulk: false,
            },
            "uid1",
            "chorus_11",
            "recruiter",
            NOW_MS,
            &ctx(),
        );
        assert_eq!(
            plan.points_doc_id.as_deref(),
            Some("att_pt_uid1_act1_2026-01-04")
        );
        assert_eq!(plan.points_log.reason.as_deref(), Some("حضور: القداس"));
        assert_eq!(plan.points_log.points, Some(100));
        assert_eq!(plan.points_log.month_key.as_deref(), Some("2026-01"));
        assert_eq!(plan.points_log.activity_type_id.as_deref(), Some("act1"));
        assert_eq!(plan.points_log.group_id.as_deref(), Some("chorus_11"));
        // attendance record planned with a deterministic id.
        assert_eq!(
            plan.attendance_doc_id.as_deref(),
            Some("uid1_act1_2026-01-04")
        );
        let rec = plan.attendance_record.unwrap_or_default();
        assert_eq!(rec.status.as_deref(), Some("confirmed"));
        assert_eq!(rec.date.as_deref(), Some("2026-01-04T08:30:00Z"));
        assert_eq!(rec.activity_type_id.as_deref(), Some("act1"));
        // XP 950 + 100 ⇒ level 5 (min 1000), rank silver.
        assert_eq!(plan.user_cache.total_xp, 1050);
        assert_eq!(plan.user_cache.current_level, 5);
        assert_eq!(plan.user_cache.rank, Rank::Silver);
        assert!(plan.notify.deacon);
        assert!(plan.notify.linked_parent);
        assert!(plan.afteqad_update.is_none());
        // first_attendance (count 0→1) + level_5 (XP 950→1050) unlock here.
        assert_eq!(plan.new_badges, vec!["first_attendance", "level_5"]);
    }

    #[test]
    fn bulk_attendance_reason() {
        let plan = plan_award(
            AwardKind::Attendance {
                activity_type_id: "act1",
                activity_name: "القداس",
                default_points: 100,
                date: "2026-01-04",
                month_key: "2026-01",
                record_date_time: "2026-01-04T08:30:00Z",
                bulk: true,
            },
            "uid1",
            "g",
            "u",
            NOW_MS,
            &BadgeCheckContext::default(),
        );
        assert_eq!(
            plan.points_log.reason.as_deref(),
            Some("حضور جماعي: القداس")
        );
        assert_eq!(plan.new_badges, vec!["first_attendance"]);
    }

    #[test]
    fn subscription_award_plan() {
        let plan = plan_award(
            AwardKind::Subscription {
                month_key: "2026-01",
                month_name_ar: "يناير",
                year: 2026,
                points: 300,
            },
            "uid2",
            "chorus_12",
            "recorder",
            NOW_MS,
            &ctx(),
        );
        assert_eq!(
            plan.points_doc_id.as_deref(),
            Some("sub_points_uid2_2026-01")
        );
        assert_eq!(
            plan.points_log.reason.as_deref(),
            Some("سداد اشتراك خورس الشمامسة الشهري (يناير 2026)")
        );
        assert_eq!(plan.points_log.is_subscription, Some(true));
        assert_eq!(plan.points_log.points, Some(300));
        assert_eq!(plan.user_cache.total_xp, 1250);
        assert!(plan.attendance_doc_id.is_none());
    }

    #[test]
    fn afteqad_award_plan() {
        let plan = plan_award(
            AwardKind::AfteqadReward {
                assignment_id: "asg1",
                target_deacon_id: "target1",
                target_deacon_name: "يوسف فايز",
                points: 50,
                attendance_date: "2026-01-04",
                month_key: "2026-01",
            },
            "caller1",
            "chorus_11",
            "recruiter",
            NOW_MS,
            &BadgeCheckContext::default(),
        );
        assert_eq!(
            plan.points_doc_id.as_deref(),
            Some("afteqad_reward_asg1_target1")
        );
        assert_eq!(
            plan.points_log.reason.as_deref(),
            Some("مكافأة نجاح افتقاد الشماس (يوسف فايز) وحضوره القداس ✨")
        );
        assert_eq!(plan.points_log.source.as_deref(), Some("afteqad_reward"));
        assert_eq!(plan.points_log.target_deacon_id.as_deref(), Some("target1"));
        assert_eq!(
            plan.points_log.attendance_date.as_deref(),
            Some("2026-01-04")
        );
        let upd = plan.afteqad_update.unwrap_or_default();
        assert_eq!(upd.assignment_id, "asg1");
        assert_eq!(upd.points_log_id, "afteqad_reward_asg1_target1");
        assert_eq!(upd.awarded_points, 50);
        assert_eq!(upd.attendance_date, "2026-01-04");
        assert_eq!(upd.points_awarded_at, "2026-01-01T00:00:00Z");
    }

    #[test]
    fn quiz_award_plan_uses_auto_id() {
        let plan = plan_award(
            AwardKind::Quiz {
                quiz_id: "quiz1",
                quiz_title: "اختبار الألحان",
                points: 100,
                percentage: 100,
                passed: true,
                month_key: "2026-01",
            },
            "uid9",
            "chorus_13",
            "ignored",
            NOW_MS,
            &BadgeCheckContext::default(),
        );
        assert!(plan.points_doc_id.is_none()); // addDoc auto-id (§5.1)
        assert_eq!(
            plan.points_log.reason.as_deref(),
            Some("اجتياز اختبار: اختبار الألحان")
        );
        assert_eq!(plan.points_log.added_by.as_deref(), Some("system_quiz"));
        assert_eq!(plan.points_log.activity_type_id.as_deref(), Some("quiz"));
        // perfect_quiz unlocked (percentage 100).
        assert_eq!(plan.new_badges, vec!["perfect_quiz"]);
    }

    #[test]
    fn manual_award_negative_points_do_not_change_xp() {
        let plan = plan_award(
            AwardKind::Manual {
                points: -20,
                reason: "سبب الخصم",
                month_key: "2026-01",
            },
            "uid3",
            "g",
            "admin",
            NOW_MS,
            &BadgeCheckContext {
                total_xp: 500,
                ..Default::default()
            },
        );
        assert!(plan.points_doc_id.is_none());
        assert_eq!(plan.points_log.points, Some(-20));
        assert_eq!(plan.points_log.source.as_deref(), Some("manual"));
        assert_eq!(plan.points_log.activity_type_id.as_deref(), Some("manual"));
        assert_eq!(plan.user_cache.total_xp, 500); // XP counts positives only
        assert!(plan.new_badges.is_empty());
    }

    #[test]
    fn reverts_are_deletions_only() {
        let att = plan_attendance_revert("uid1", "act1", "2026-01-04");
        assert_eq!(
            att.delete_points_doc_ids,
            vec!["att_pt_uid1_act1_2026-01-04".to_string()]
        );
        assert_eq!(
            att.delete_attendance_doc_id.as_deref(),
            Some("uid1_act1_2026-01-04")
        );
        assert!(att.afteqad_revert.is_none());

        let sub = plan_subscription_revert("uid2", "2026-01");
        assert_eq!(
            sub.delete_points_doc_ids,
            vec!["sub_points_uid2_2026-01".to_string()]
        );
        assert!(sub.delete_attendance_doc_id.is_none());

        let man = plan_manual_revert("autoId123");
        assert_eq!(man.delete_points_doc_ids, vec!["autoId123".to_string()]);

        let afq = plan_afteqad_revert("asg1", Some("afteqad_reward_asg1_target1".to_string()));
        assert_eq!(
            afq.delete_points_doc_ids,
            vec!["afteqad_reward_asg1_target1".to_string()]
        );
        let r = afq.afteqad_revert.unwrap_or_default();
        assert_eq!(r.assignment_id, "asg1");
        assert_eq!(
            r.points_log_id.as_deref(),
            Some("afteqad_reward_asg1_target1")
        );
        assert_eq!(AfteqadRevert::NULL_FIELDS.len(), 4);
        // No plan ever contains negative compensating writes (only deletions).
        for plan in [att, sub, man] {
            assert!(plan.afteqad_revert.is_none());
        }
    }
}
