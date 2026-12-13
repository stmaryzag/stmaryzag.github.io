//! Typed Firestore document models — every collection of APP_INVENTORY §4
//! with its ACTUAL field names.
//!
//! Conventions (RUST_REBUILD_PLAN §5.3):
//! - `#[serde(rename_all = "camelCase")]` — byte-compatible field names;
//! - `#[serde(default)]` + `Option<T>` on every field — legacy documents with
//!   missing fields never fail a read, unknown fields are ignored;
//! - nested shapes modeled explicitly (`groups.settings`,
//!   `group_competitions.categoryWeights`, `finalizedRankings[]`,
//!   quiz questions as a `#[serde(tag = "type")]` enum);
//! - `quiz_submissions.answers` is a loose `HashMap<String, serde_json::Value>`
//!   (matching the live `{}` map);
//! - afetqad fields follow the BINDING inventory shape (`deaconId` = caller)
//!   with the legacy live-write fields also tolerated (see
//!   docs/DIFFERENCES.md stage A).

pub mod activity;
pub mod afteqad;
pub mod competition;
pub mod group;
pub mod notification;
pub mod quiz;
pub mod request;
pub mod study;
pub mod user;

pub use activity::{ActivityType, AttendanceRecord, PointLog, Subscription, UserLevel};
pub use afteqad::{AfetqadAssignment, HomeVisit};
pub use competition::{
    CategoryWeights, FinalizedRanking, GroupCompetition, GroupCompetitionParticipant, MonthlyWinner,
};
pub use group::{Area, Group, GroupSettings, SystemSettings, Team};
pub use notification::{InboxNotification, RecurringNotification, ScheduledNotification};
pub use quiz::{Quiz, QuizOption, QuizQuestion, QuizSubmission, QuizSubmissionAnswer};
pub use request::{RegistrationRequest, RequestKind};
pub use study::{StudyMaterial, StudySubject};
pub use user::{AdminDoc, User};

/// Firestore collection names (single source of truth).
pub mod collections {
    pub const GROUPS: &str = "groups";
    pub const USERS: &str = "users";
    pub const ADMIN: &str = "admin";
    pub const SUBSCRIPTIONS: &str = "subscriptions";
    pub const ACTIVITY_TYPES: &str = "activity_types";
    pub const LEVELS: &str = "levels";
    pub const SYSTEM_SETTINGS: &str = "system_settings";
    pub const AREAS: &str = "areas";
    pub const TEAMS: &str = "teams";
    pub const ATTENDANCE_RECORDS: &str = "attendance_records";
    pub const POINTS_LOG: &str = "points_log";
    pub const REGISTRATION_REQUESTS: &str = "registration_requests";
    pub const AFETQAD_ASSIGNMENTS: &str = "afetqad_assignments";
    pub const HOME_VISITS: &str = "home_visits";
    pub const MONTHLY_WINNERS: &str = "monthly_winners";
    pub const NOTIFICATIONS_INBOX: &str = "notifications_inbox";
    pub const NOTIFICATIONS_SCHEDULED: &str = "notifications_scheduled";
    pub const RECURRING_NOTIFICATIONS: &str = "recurring_notifications";
    pub const NOTIFICATIONS: &str = "notifications";
    pub const STUDY_MATERIALS: &str = "study_materials";
    pub const QUIZZES: &str = "quizzes";
    pub const QUIZ_SUBMISSIONS: &str = "quiz_submissions";
    pub const GROUP_COMPETITIONS: &str = "group_competitions";
    pub const GROUP_COMPETITION_PARTICIPANTS: &str = "group_competition_participants";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_names_are_verbatim() {
        assert_eq!(collections::GROUPS, "groups");
        assert_eq!(collections::ATTENDANCE_RECORDS, "attendance_records");
        assert_eq!(collections::AFETQAD_ASSIGNMENTS, "afetqad_assignments");
        assert_eq!(collections::QUIZ_SUBMISSIONS, "quiz_submissions");
        assert_eq!(
            collections::RECURRING_NOTIFICATIONS,
            "recurring_notifications"
        );
    }

    #[test]
    fn every_collection_has_a_model() {
        // Compile-time presence check: constructing defaults proves the shapes exist.
        let _ = Group::default();
        let _ = User::default();
        let _ = AdminDoc::default();
        let _ = Subscription::default();
        let _ = ActivityType::default();
        let _ = UserLevel::default();
        let _ = SystemSettings::default();
        let _ = Area::default();
        let _ = Team::default();
        let _ = AttendanceRecord::default();
        let _ = PointLog::default();
        let _ = RegistrationRequest::default();
        let _ = AfetqadAssignment::default();
        let _ = HomeVisit::default();
        let _ = MonthlyWinner::default();
        let _ = InboxNotification::default();
        let _ = ScheduledNotification::default();
        let _ = RecurringNotification::default();
        let _ = StudyMaterial::default();
        let _ = Quiz::default();
        let _ = QuizSubmission::default();
        let _ = GroupCompetition::default();
        let _ = GroupCompetitionParticipant::default();
    }
}
