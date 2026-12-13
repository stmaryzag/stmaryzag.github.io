//! Registration requests (APP_INVENTORY §4 issue 13 — the collection serves
//! BOTH an activity-request shape and a public-signup shape).
//!
//! Modeled as one flat optional-field struct + [`RegistrationRequest::kind`]
//! (see docs/DIFFERENCES.md stage A): an untagged serde enum cannot
//! discriminate two all-optional shapes; the flat superset tolerates both and
//! the two-tab UI keys off `kind()`.

use serde::{Deserialize, Serialize};

/// Which of the two live shapes a request document represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    /// Deacon activity request: `deaconId, deaconName, activityTypeId,
    /// activityName, notes, date, status, groupId, reviewedAt/By`.
    Activity,
    /// Public signup: `fullName, phone, grade, birthDate, area, notes,
    /// status, createdAt`.
    Signup,
}

/// `registration_requests` — flat superset of both live shapes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RegistrationRequest {
    /// Firestore doc id (injected by the web layer from the snapshot — the
    /// D1b requests page keys cards and write-backs by doc id).
    pub id: Option<String>,
    // ---- activity-request shape ----
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    pub activity_type_id: Option<String>,
    pub activity_name: Option<String>,
    pub date: Option<String>,
    // ---- signup shape ----
    pub full_name: Option<String>,
    pub phone: Option<String>,
    pub grade: Option<String>,
    pub birth_date: Option<String>,
    pub area: Option<String>,
    // ---- shared ----
    pub notes: Option<String>,
    /// 'pending' | 'approved' | 'rejected'.
    pub status: Option<String>,
    pub group_id: Option<String>,
    pub created_at: Option<String>,
    pub reviewed_at: Option<String>,
    pub reviewed_by: Option<String>,
    /// Rejection reason (live reject write: `reviewNotes`).
    pub review_notes: Option<String>,
    /// Written on signup approval (plan §5.2 write-back).
    pub approved_user_id: Option<String>,
    /// Provisioned account username (plan §5.2).
    pub approved_username: Option<String>,
}

impl RegistrationRequest {
    /// Discriminate the two live shapes: activity requests carry a
    /// `deaconId`; signups carry a `fullName` without one.
    pub fn kind(&self) -> RequestKind {
        if self.deacon_id.is_some() {
            RequestKind::Activity
        } else {
            RequestKind::Signup
        }
    }

    /// Is the request still pending review?
    pub fn is_pending(&self) -> bool {
        self.status.as_deref().unwrap_or("pending") == "pending"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_request_shape() {
        let r: RegistrationRequest = serde_json::from_str(
            r#"{
                "deaconId": "uid9",
                "deaconName": "يوسف",
                "activityTypeId": "act1",
                "activityName": "التسبحة",
                "notes": "طلب",
                "date": "2026-01-04",
                "status": "pending",
                "groupId": "chorus_11"
            }"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(r.kind(), RequestKind::Activity);
        assert!(r.is_pending());
        assert_eq!(r.activity_name.as_deref(), Some("التسبحة"));
        assert_eq!(r.full_name, None);
    }

    #[test]
    fn signup_shape_and_approval_write_back() {
        let json = r#"{
            "fullName": "مينا يوسف",
            "phone": "01001234567",
            "grade": "أولى ثانوي",
            "birthDate": "2010-02-01",
            "area": "العاصمة",
            "notes": "انضمام",
            "status": "approved",
            "createdAt": "2026-01-01T00:00:00Z",
            "reviewedAt": "2026-01-02T00:00:00Z",
            "reviewedBy": "uid-admin",
            "approvedUserId": "new-uid",
            "groupId": "chorus_12"
        }"#;
        let r: RegistrationRequest = serde_json::from_str(json).ok().unwrap_or_default();
        assert_eq!(r.kind(), RequestKind::Signup);
        assert!(!r.is_pending());
        assert_eq!(r.full_name.as_deref(), Some("مينا يوسف"));
        assert_eq!(r.approved_user_id.as_deref(), Some("new-uid"));
        assert_eq!(r.status.as_deref(), Some("approved"));
        // camelCase survives a round trip.
        let out = serde_json::to_string(&r).ok().unwrap_or_default();
        assert!(out.contains("\"approvedUserId\":\"new-uid\""));
        assert!(out.contains("\"birthDate\":\"2010-02-01\""));
    }

    #[test]
    fn rejected_activity_request() {
        let r: RegistrationRequest = serde_json::from_str(
            r#"{"deaconId":"u","activityTypeId":"a","status":"rejected","reviewedAt":"t","reviewedBy":"uid","reviewNotes":"العمر غير مناسب"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert!(!r.is_pending());
        assert_eq!(r.kind(), RequestKind::Activity);
        assert_eq!(r.review_notes.as_deref(), Some("العمر غير مناسب"));
        // The reject write survives a round trip in camelCase.
        let out = serde_json::to_string(&r).ok().unwrap_or_default();
        assert!(out.contains("\"reviewNotes\":\"العمر غير مناسب\""));
    }

    #[test]
    fn empty_doc_defaults_to_signup_pending() {
        let r: RegistrationRequest = serde_json::from_str("{}").ok().unwrap_or_default();
        assert_eq!(r.kind(), RequestKind::Signup);
        assert!(r.is_pending());
        assert_eq!(r.status, None);
        assert_eq!(r.id, None); // doc id only arrives via web-layer injection
    }
}
