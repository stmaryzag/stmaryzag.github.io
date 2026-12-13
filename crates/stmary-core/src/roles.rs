//! Role & permission matrix — port of the live app's guards
//! (APP_INVENTORY §3 + RUST_REBUILD_PLAN §4).
//!
//! Role semantics (binding, APP_INVENTORY §3):
//! - `admin` (مدير النظام): everything; cross-checked via the `admin` collection.
//! - `chorus_admin` (أدمن الخورس): admin-like powers ONLY over assigned khoruses
//!   (`user.assignedGroupIds` / `groups.adminIds`) — the 8 dashboard tabs
//!   (deacons/attendance/subscriptions/servants/study/quizzes/leaderboard/broadcast);
//!   no GroupSwitcher.
//! - `assistant` (خادم): attendance, subscriptions, points, requests,
//!   notifications, study/quiz authoring — within the active group.
//! - `deacon` (شماس): own dashboard, quizzes, study, leaderboard, competitions,
//!   afetqad tasks; can submit activity requests.
//! - `parent` (ولي أمر): read-only view of the linked child
//!   (`parentOfDeaconId` / `p_<username>`).
//!
//! `can(role, action)` is the single source of truth for UI route guards
//! (AdminRoute / ProtectedRoute / page-level role checks).

use serde::{Deserialize, Serialize};

/// The five app roles, serde-serialized exactly as stored in Firestore `users.role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    #[serde(rename = "deacon")]
    Deacon,
    #[serde(rename = "parent")]
    Parent,
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "chorus_admin")]
    ChorusAdmin,
    #[serde(rename = "assistant")]
    Assistant,
}

impl Role {
    /// All roles, declaration order.
    pub const ALL: [Role; 5] = [
        Role::Deacon,
        Role::Parent,
        Role::Admin,
        Role::ChorusAdmin,
        Role::Assistant,
    ];

    /// Arabic label (AppLayout ROLE_LABELS verbatim — see `strings::ROLE_LABELS_AR`).
    pub fn label_ar(self) -> &'static str {
        crate::strings::role_label_ar(self)
    }
}

/// Every guarded capability in the app. Variants are grouped by the live guard
/// that grants them:
/// - `AdminRoute` gate (admin | assistant | chorus_admin),
/// - page-level checks (e.g. `ManageUsers` is admin-only; StudyMaterials/Quiz
///   authorship uses `isAdminOrAssistant` = the three staff roles),
/// - inventory §3's enumerated role powers (assistant's daily-service set,
///   chorus_admin's 8 tabs, deacon/parent self-service).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// AdminRoute: `/admin/*` routes (admin | assistant | chorus_admin).
    EnterAdminArea,
    /// GroupSwitcher chips — admin & assistant only (APP_INVENTORY §2).
    ViewGroupSwitcher,
    /// Any signed-in role sees its own dashboard (role dispatch at `/`).
    ViewOwnDashboard,
    /// Parent: read-only view of the linked child.
    ViewChildDashboard,
    /// Profile page: edit own data (photo/phones).
    EditOwnProfile,
    /// Profile page: JSON export of own data.
    ExportOwnData,
    /// `?userId=` view-others on /profile (staff viewing a member).
    ViewOthersProfile,
    /// FastAttendance one-tap toggle (staff; chorus_admin attendance tab).
    RecordAttendance,
    /// /admin/subscriptions (assistant + admin; chorus_admin subscriptions tab).
    ManageSubscriptions,
    /// /admin/points keypad ± points (assistant + admin).
    AwardManualPoints,
    /// /admin/requests review tabs (assistant + admin).
    ReviewRequests,
    /// /admin/notifications instant/scheduled/recurring (assistant + admin).
    SendNotifications,
    /// Study materials CRUD (`isAdminOrAssistant`: all three staff roles).
    AuthorStudyMaterials,
    /// Quiz builder/manager CRUD (`isAdminOrAssistant`: all three staff roles).
    ManageQuizzes,
    /// Deacon takes a quiz (/quizzes/:id).
    TakeQuiz,
    /// Deacon submits an activity request (registration_requests activity shape).
    SubmitActivityRequest,
    /// /admin/users user CRUD + import + parent generator (admin only).
    ManageUsers,
    /// Excel/CSV import inside ManageUsers (admin only).
    ImportUsers,
    /// Parent-account generator (admin only).
    GenerateParentAccounts,
    /// Reset a user password (admin only).
    ResetUserPassword,
    /// One-click khorus transfer (AdminDashboard simplified, admin only).
    TransferDeacon,
    /// /admin/groups khorus registry editor (admin only).
    ManageGroups,
    /// Assign khorus staff (admin everywhere; chorus_admin within own khorus —
    /// the unified `assign_khorus_staff()` per plan §6).
    AssignKhorusStaff,
    /// /admin/activities activity_types CRUD (admin only).
    ManageActivities,
    /// /admin/levels per-khorus ladder editor (admin only).
    ManageLevels,
    /// /admin/teams (admin only).
    ManageTeams,
    /// /admin/areas (admin only).
    ManageAreas,
    /// /admin/competitions (admin only).
    ManageCompetitions,
    /// /admin/afetqad weekly assignments (admin only).
    ManageAfetqad,
    /// /admin/hall-of-fame monthly top-3 (AdminRoute-gated page).
    ViewHallOfFame,
    /// /admin/reports (AdminRoute-gated page).
    ViewReports,
    /// Leaderboards visible to every signed-in role (deacon tab المتصدرون).
    ViewLeaderboard,
    /// ChorusAdminDashboard broadcast tab (admin | chorus_admin).
    BroadcastToKhorus,
}

/// The permission matrix. `true` = allowed. Mirrors APP_INVENTORY §3 + the
/// live guards (AdminRoute / isAdminOrAssistant / ManageUsers-isAdmin).
pub fn can(role: Role, action: Action) -> bool {
    use Action as A;
    use Role as R;
    match (role, action) {
        // ---- admin: everything -------------------------------------------------
        (R::Admin, _) => true,

        // ---- parent: read-only window into the linked child --------------------
        (
            R::Parent,
            A::ViewChildDashboard
            | A::ViewOwnDashboard
            | A::EditOwnProfile
            | A::ExportOwnData
            | A::ViewLeaderboard,
        ) => true,
        (R::Parent, _) => false,

        // ---- deacon: own service surface ---------------------------------------
        (
            R::Deacon,
            A::ViewOwnDashboard
            | A::TakeQuiz
            | A::SubmitActivityRequest
            | A::ViewLeaderboard
            | A::EditOwnProfile
            | A::ExportOwnData,
        ) => true,
        (R::Deacon, _) => false,

        // ---- assistant: daily-service set within the active group ---------------
        (
            R::Assistant,
            A::EnterAdminArea
            | A::ViewGroupSwitcher
            | A::RecordAttendance
            | A::ManageSubscriptions
            | A::AwardManualPoints
            | A::ReviewRequests
            | A::SendNotifications
            | A::AuthorStudyMaterials
            | A::ManageQuizzes
            | A::ViewHallOfFame
            | A::ViewReports
            | A::ViewLeaderboard
            | A::ViewOthersProfile
            | A::EditOwnProfile
            | A::ExportOwnData,
        ) => true,
        (R::Assistant, _) => false,

        // ---- chorus_admin: the 8 dashboard tabs + admin-like powers on own khorus -
        (
            R::ChorusAdmin,
            A::EnterAdminArea
            | A::RecordAttendance
            | A::ManageSubscriptions
            | A::AuthorStudyMaterials
            | A::ManageQuizzes
            | A::AssignKhorusStaff
            | A::BroadcastToKhorus
            | A::ViewHallOfFame
            | A::ViewReports
            | A::ViewLeaderboard
            | A::ViewOthersProfile
            | A::EditOwnProfile
            | A::ExportOwnData,
        ) => true,
        (R::ChorusAdmin, _) => false,
    }
}

/// Convenience: is this role staff (passes AdminRoute)? admin | assistant | chorus_admin.
pub fn is_staff(role: Role) -> bool {
    can(role, Action::EnterAdminArea)
}

/// Convenience: roles allowed to pass the AdminRoute guard, in Role::ALL order.
pub fn staff_roles() -> Vec<Role> {
    Role::ALL.into_iter().filter(|r| is_staff(*r)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_matrix_matches_route_guards() {
        // AdminRoute: exactly admin | assistant | chorus_admin.
        for r in Role::ALL {
            let expected = matches!(r, Role::Admin | Role::Assistant | Role::ChorusAdmin);
            assert_eq!(is_staff(r), expected, "is_staff({r:?})");
            assert_eq!(can(r, Action::EnterAdminArea), expected);
        }
        // Deacon and parent bounce off /admin/*.
        assert!(!can(Role::Deacon, Action::EnterAdminArea));
        assert!(!can(Role::Parent, Action::EnterAdminArea));
    }

    #[test]
    fn group_switcher_is_admin_and_assistant_only() {
        assert!(can(Role::Admin, Action::ViewGroupSwitcher));
        assert!(can(Role::Assistant, Action::ViewGroupSwitcher));
        assert!(!can(Role::ChorusAdmin, Action::ViewGroupSwitcher)); // inventory §3
        assert!(!can(Role::Deacon, Action::ViewGroupSwitcher));
        assert!(!can(Role::Parent, Action::ViewGroupSwitcher));
    }

    #[test]
    fn assistant_daily_service_set() {
        for a in [
            Action::RecordAttendance,
            Action::ManageSubscriptions,
            Action::AwardManualPoints,
            Action::ReviewRequests,
            Action::SendNotifications,
            Action::AuthorStudyMaterials,
            Action::ManageQuizzes,
        ] {
            assert!(can(Role::Assistant, a), "assistant should {a:?}");
        }
        // Not part of the assistant's enumerated powers (inventory §3):
        assert!(!can(Role::Assistant, Action::ManageUsers));
        assert!(!can(Role::Assistant, Action::ManageGroups));
        assert!(!can(Role::Assistant, Action::ManageAfetqad));
        assert!(!can(Role::Assistant, Action::BroadcastToKhorus));
        assert!(!can(Role::Assistant, Action::TransferDeacon));
    }

    #[test]
    fn chorus_admin_restricted_to_own_surface() {
        // The 8 tabs (deacons/attendance/subs/servants/study/quizzes/leaderboard/broadcast).
        for a in [
            Action::RecordAttendance,
            Action::ManageSubscriptions,
            Action::AuthorStudyMaterials,
            Action::ManageQuizzes,
            Action::AssignKhorusStaff,
            Action::BroadcastToKhorus,
            Action::ViewLeaderboard,
        ] {
            assert!(can(Role::ChorusAdmin, a), "chorus_admin should {a:?}");
        }
        assert!(!can(Role::ChorusAdmin, Action::ManageUsers));
        assert!(!can(Role::ChorusAdmin, Action::AwardManualPoints));
        assert!(!can(Role::ChorusAdmin, Action::ReviewRequests));
        assert!(!can(Role::ChorusAdmin, Action::ManageGroups));
        assert!(!can(Role::ChorusAdmin, Action::ManageCompetitions));
    }

    #[test]
    fn deacon_and_parent_self_service() {
        assert!(can(Role::Deacon, Action::TakeQuiz));
        assert!(can(Role::Deacon, Action::SubmitActivityRequest));
        assert!(!can(Role::Parent, Action::TakeQuiz));
        assert!(can(Role::Parent, Action::ViewChildDashboard));
        assert!(!can(Role::Deacon, Action::ViewChildDashboard));
        assert!(can(Role::Deacon, Action::EditOwnProfile));
        assert!(can(Role::Parent, Action::ExportOwnData));
    }

    #[test]
    fn admin_can_everything_and_roles_roundtrip() {
        for a in [
            Action::ManageUsers,
            Action::ImportUsers,
            Action::GenerateParentAccounts,
            Action::ResetUserPassword,
            Action::TransferDeacon,
            Action::ManageGroups,
            Action::ManageActivities,
            Action::ManageLevels,
            Action::ManageTeams,
            Action::ManageAreas,
            Action::ManageCompetitions,
            Action::ManageAfetqad,
            Action::AssignKhorusStaff,
            Action::BroadcastToKhorus,
        ] {
            assert!(can(Role::Admin, a), "admin should {a:?}");
        }
        assert_eq!(staff_roles().len(), 3);
        assert_eq!(Role::ALL.len(), 5);
    }

    #[test]
    fn role_serde_matches_firestore_strings() {
        for (r, s) in [
            (Role::Deacon, "deacon"),
            (Role::Parent, "parent"),
            (Role::Admin, "admin"),
            (Role::ChorusAdmin, "chorus_admin"),
            (Role::Assistant, "assistant"),
        ] {
            assert_eq!(
                serde_json::to_value(r)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string)),
                Some(s.to_string())
            );
            assert_eq!(
                serde_json::from_value(serde_json::Value::String(s.to_string())).ok(),
                Some(r)
            );
        }
        // Unknown role strings never break a legacy read when read as Option<Role>.
        assert!(serde_json::from_str::<Option<Role>>("\"worker\"").is_err());
    }

    #[test]
    fn role_labels_are_arabic() {
        assert_eq!(Role::Admin.label_ar(), "مدير النظام");
        assert_eq!(Role::ChorusAdmin.label_ar(), "أدمن الخورس");
        assert_eq!(Role::Assistant.label_ar(), "خادم");
        assert_eq!(Role::Deacon.label_ar(), "شماس");
        assert_eq!(Role::Parent.label_ar(), "ولي أمر");
    }
}
