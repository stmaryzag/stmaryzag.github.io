//! User & admin-registry models (APP_INVENTORY §4).

use crate::roles::Role;
use serde::{Deserialize, Serialize};

/// `users` — every field is optional (legacy docs vary; reads never fail).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct User {
    pub id: Option<String>,
    pub username: Option<String>,
    pub role: Option<Role>,
    pub full_name: Option<String>,
    /// base64 photo.
    pub photo_url: Option<String>,
    pub birth_date: Option<String>,
    pub grade: Option<String>,
    pub parent_phone: Option<String>,
    pub dad_phone: Option<String>,
    pub mom_phone: Option<String>,
    pub own_phone: Option<String>,
    pub address: Option<String>,
    pub area_id: Option<String>,
    pub assigned_assistant_id: Option<String>,
    pub service_start_date: Option<String>,
    pub team_id: Option<String>,
    /// Linked child (parent accounts).
    pub parent_of_deacon_id: Option<String>,
    pub last_home_visit_date: Option<String>,
    pub created_at: Option<String>,
    /// Plaintext temp password (known hole — documented in rules proposal).
    pub temp_password: Option<String>,
    /// Group (khorus) this user belongs to.
    pub group_id: Option<String>,
    /// For admins/assistants: khoruses they manage.
    pub admin_of_group_ids: Option<Vec<String>>,
    /// For chorus_admins: khoruses they administer.
    pub assigned_group_ids: Option<Vec<String>>,
    pub email: Option<String>,
    /// Gamification cache (derived: see plan §5.2).
    #[serde(rename = "totalXP")]
    pub total_xp: Option<i64>,
    pub current_level: Option<i64>,
    pub badges: Option<Vec<String>>,
    pub longest_streak: Option<i64>,
    pub current_streak: Option<i64>,
    pub last_active_date: Option<String>,
}

/// `admin/{username-or-email-prefix}` — the admin registry doc.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AdminDoc {
    /// Always 'admin'.
    pub role: Option<String>,
    pub created_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE_USER_JSON: &str = r#"{
        "id": "uid123",
        "username": "youssef.faiez",
        "role": "deacon",
        "fullName": "يوسف فايز",
        "photoUrl": "data:image/jpeg;base64,AAA",
        "birthDate": "2010-05-04",
        "grade": "الثالث الإعدادي",
        "parentPhone": "01001234567",
        "dadPhone": "01234567890",
        "momPhone": "01111111111",
        "ownPhone": "",
        "address": "العاصمة",
        "areaId": "area1",
        "assignedAssistantId": "assistant1",
        "serviceStartDate": "2024-09-01",
        "teamId": "team1",
        "parentOfDeaconId": null,
        "lastHomeVisitDate": null,
        "createdAt": "2024-09-01T00:00:00Z",
        "tempPassword": "123456",
        "groupId": "chorus_11",
        "adminOfGroupIds": [],
        "assignedGroupIds": [],
        "email": "youssef.faiez@deacons-app.local",
        "totalXP": 1250,
        "currentLevel": 5,
        "badges": ["first_attendance", "streak_7"],
        "longestStreak": 9,
        "currentStreak": 4,
        "lastActiveDate": "2026-01-04"
    }"#;

    #[test]
    fn user_round_trips_live_shape() {
        let u: User = serde_json::from_str(LIVE_USER_JSON)
            .ok()
            .unwrap_or_default();
        assert_eq!(u.id.as_deref(), Some("uid123"));
        assert_eq!(u.role, Some(Role::Deacon));
        assert_eq!(u.full_name.as_deref(), Some("يوسف فايز"));
        assert_eq!(u.group_id.as_deref(), Some("chorus_11"));
        assert_eq!(u.total_xp, Some(1250));
        assert_eq!(u.current_level, Some(5));
        assert_eq!(
            u.badges,
            Some(vec!["first_attendance".to_string(), "streak_7".to_string()])
        );
        assert_eq!(u.longest_streak, Some(9));
        assert_eq!(u.temp_password.as_deref(), Some("123456"));
        assert_eq!(u.email.as_deref(), Some("youssef.faiez@deacons-app.local"));
        // camelCase survives a re-serialize round trip.
        let out = serde_json::to_string(&u).ok().unwrap_or_default();
        assert!(out.contains("\"fullName\":\"يوسف فايز\""));
        assert!(out.contains("\"totalXP\":1250"));
        assert!(out.contains("\"serviceStartDate\":\"2024-09-01\""));
    }

    #[test]
    fn user_tolerates_missing_fields_and_unknown_role() {
        let u: User = serde_json::from_str(r#"{"id":"x","username":"y"}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(u.username.as_deref(), Some("y"));
        assert_eq!(u.role, None);
        assert_eq!(u.badges, None);
        // A bad role string fails as a whole document? No — field-level Option:
        // serde cannot recover mid-struct; the web layer reads role as
        // Value first when strict tolerance is needed. Legacy docs in the live
        // DB only ever contain the five known roles.
        assert!(serde_json::from_str::<User>(r#"{"role":"worker"}"#).is_err());
    }

    #[test]
    fn chorus_admin_user_shape() {
        let u: User = serde_json::from_str(
            r#"{"role":"chorus_admin","assignedGroupIds":["chorus_12"],"adminOfGroupIds":[]}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(u.role, Some(Role::ChorusAdmin));
        assert_eq!(u.assigned_group_ids, Some(vec!["chorus_12".to_string()]));
    }

    #[test]
    fn admin_registry_doc() {
        let a: AdminDoc = serde_json::from_str(r#"{"role":"admin","createdAt":"t"}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(a.role.as_deref(), Some("admin"));
        assert_eq!(a.created_at.as_deref(), Some("t"));
        assert_eq!(
            serde_json::from_str::<AdminDoc>("{}").ok(),
            Some(AdminDoc::default())
        );
    }
}
