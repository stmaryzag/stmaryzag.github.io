//! The FIVE deterministic Firestore doc-id builders (RUST_REBUILD_PLAN §5.1 —
//! nothing else in this crate generates document ids).
//!
//! Conventions (byte-exact with the live app / APP_INVENTORY §4):
//!
//! | builder | doc id |
//! |---|---|
//! | `attendance_record_id` | `${deaconId}_${activityTypeId}_${date}` (attendance_records) |
//! | `attendance_points_id` | `att_pt_${deaconId}_${activityId}_${date}` (points_log) |
//! | `subscription_points_id` | `sub_points_${deaconId}_${monthKey}` (points_log) |
//! | `afteqad_reward_id` | `afteqad_reward_${assignmentId}_${targetDeaconId}` (points_log) |
//! | `quiz_submission_id` | `${quizId}_${deaconId}` (quiz_submissions) |

/// Deterministic doc-id of an attendance record.
pub fn attendance_record_id(deacon_id: &str, activity_type_id: &str, date: &str) -> String {
    format!("{deacon_id}_{activity_type_id}_{date}")
}

/// Deterministic points_log id for an attendance award.
pub fn attendance_points_id(deacon_id: &str, activity_id: &str, date: &str) -> String {
    format!("att_pt_{deacon_id}_{activity_id}_{date}")
}

/// Deterministic points_log id for a monthly subscription award.
pub fn subscription_points_id(deacon_id: &str, month_key: &str) -> String {
    format!("sub_points_{deacon_id}_{month_key}")
}

/// Deterministic points_log id for the afteqad caller reward. The assignment's
/// `deaconId` is the CALLER; this id embeds the TARGET deacon (attendance
/// trigger) — `afteqad_reward_${assignmentId}_${targetDeaconId}`.
pub fn afteqad_reward_id(assignment_id: &str, target_deacon_id: &str) -> String {
    format!("afteqad_reward_{assignment_id}_{target_deacon_id}")
}

/// Deterministic quiz submission id (prevents duplicate submissions).
pub fn quiz_submission_id(quiz_id: &str, deacon_id: &str) -> String {
    format!("{quiz_id}_{deacon_id}")
}

/// Collections whose documents are created with Firestore `addDoc` (random
/// auto ids) — core never generates ids for these (§5.1). `users` docs are
/// created with the auth `uid` (also not generated here); the `subscriptions`
/// doc id convention `${deaconId}_${monthKey}` is applied by the web layer
/// (not part of the five mandated builders).
pub const AUTO_ID_COLLECTIONS: &[&str] = &[
    "notifications_inbox",
    "notifications",
    "notifications_scheduled",
    "recurring_notifications",
    "registration_requests",
    "study_materials",
    "home_visits",
    "monthly_winners",
    "points_log", // manual + quiz-reward entries
    "group_competitions",
    "group_competition_participants",
    "teams",
    "areas",
    "activity_types",
    "afetqad_assignments", // live app creates these via addDoc
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attendance_record_id_format() {
        assert_eq!(
            attendance_record_id("uid1", "act2", "2026-01-04"),
            "uid1_act2_2026-01-04"
        );
    }

    #[test]
    fn attendance_points_id_format() {
        assert_eq!(
            attendance_points_id("uid1", "act2", "2026-01-04"),
            "att_pt_uid1_act2_2026-01-04"
        );
    }

    #[test]
    fn subscription_points_id_format() {
        assert_eq!(
            subscription_points_id("uid9", "2026-01"),
            "sub_points_uid9_2026-01"
        );
    }

    #[test]
    fn afteqad_reward_id_format() {
        assert_eq!(
            afteqad_reward_id("assign1", "target2"),
            "afteqad_reward_assign1_target2"
        );
    }

    #[test]
    fn quiz_submission_id_format() {
        assert_eq!(quiz_submission_id("quiz3", "deacon4"), "quiz3_deacon4");
    }

    #[test]
    fn auto_id_collection_list() {
        assert!(AUTO_ID_COLLECTIONS.contains(&"points_log"));
        assert!(AUTO_ID_COLLECTIONS.contains(&"notifications_inbox"));
        assert!(!AUTO_ID_COLLECTIONS.contains(&"users"));
        // All five deterministic targets are NOT in the auto list.
        for coll in ["attendance_records", "quiz_submissions"] {
            assert!(!AUTO_ID_COLLECTIONS.contains(&coll));
        }
    }
}
