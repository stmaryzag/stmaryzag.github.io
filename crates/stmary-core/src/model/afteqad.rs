//! Afetqad (weekly calling) assignments + home visits (APP_INVENTORY §4).
//!
//! BINDING shape (inventory §4, overrides the stale types.ts):
//! `deaconId` = the CALLER, `targetId` = the deacon being called,
//! `weekKey` = Friday-based "YYYY-MM-DD" (see `timeutil::liturgical_week_key`),
//! `task`, `status`, `completedAt`, `callNotes`, `pointsAwarded`,
//! `pointsAwardedAt`, `pointsLogId`, `awardedPoints`, `attendanceDate`,
//! `groupId`.
//! The live `ManageAfetqad.tsx` additionally writes legacy fields (`callerId`,
//! `priority`, `completed`, `clonedFrom`) — tolerated as optional fields here
//! (docs/DIFFERENCES.md stage A).

use serde::{Deserialize, Serialize};

/// `afetqad_assignments` — one weekly call task.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AfetqadAssignment {
    /// Firestore doc id (injected by the web layer from the snapshot).
    pub id: Option<String>,
    /// BINDING shape: the CALLER deacon id.
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    /// Friday-based week key "YYYY-MM-DD".
    pub week_key: Option<String>,
    /// e.g. "اتصال أسبوعي" (binding shape field).
    pub task: Option<String>,
    /// The deacon being called.
    pub target_id: Option<String>,
    /// 'pending' | 'completed'.
    pub status: Option<String>,
    /// Legacy live field (kept for tolerant reads).
    pub completed: Option<bool>,
    pub completed_at: Option<String>,
    pub call_notes: Option<String>,
    /// Reward bookkeeping (set true on award, nulled on revert).
    pub points_awarded: Option<bool>,
    pub points_awarded_at: Option<String>,
    pub points_log_id: Option<String>,
    pub awarded_points: Option<i64>,
    pub attendance_date: Option<String>,
    pub group_id: Option<String>,
    /// Legacy live-write field for the caller id.
    pub caller_id: Option<String>,
    /// Legacy live-write flag (auto-import priority targets).
    pub priority: Option<bool>,
    /// Legacy clone lineage.
    pub cloned_from: Option<String>,
    pub created_at: Option<String>,
}

/// `home_visits` — a visit log entry (inventory shape + live-write extras).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HomeVisit {
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    /// "YYYY-MM-DD" (inventory shape).
    pub visit_date: Option<String>,
    /// Live write uses an ISO `date` field instead.
    pub date: Option<String>,
    /// Visitor id (inventory) …
    pub visitor_id: Option<String>,
    /// … or visitor NAME ("visitorId(Name)" in the inventory).
    pub visitor_name: Option<String>,
    pub notes: Option<String>,
    pub group_id: Option<String>,
    /// Live write records `recordedBy` = uid.
    pub recorded_by: Option<String>,
    pub created_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_shape_round_trips() {
        let a: AfetqadAssignment = serde_json::from_str(
            r#"{
                "deaconId": "caller1",
                "deaconName": "يوسف",
                "weekKey": "2026-01-02",
                "task": "اتصال",
                "targetId": "target2",
                "status": "completed",
                "completedAt": "2026-01-04T18:00:00Z",
                "callNotes": "تم الاتصال",
                "pointsAwarded": true,
                "pointsAwardedAt": "2026-01-04T19:00:00Z",
                "pointsLogId": "afteqad_reward_asg1_target2",
                "awardedPoints": 50,
                "attendanceDate": "2026-01-04",
                "groupId": "chorus_11"
            }"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(a.deacon_id.as_deref(), Some("caller1"));
        assert_eq!(a.target_id.as_deref(), Some("target2"));
        assert_eq!(a.week_key.as_deref(), Some("2026-01-02"));
        assert_eq!(a.points_awarded, Some(true));
        assert_eq!(
            a.points_log_id.as_deref(),
            Some("afteqad_reward_asg1_target2")
        );
        assert_eq!(a.awarded_points, Some(50));
        assert_eq!(a.attendance_date.as_deref(), Some("2026-01-04"));
        assert_eq!(a.status.as_deref(), Some("completed"));
    }

    #[test]
    fn live_write_shape_tolerated() {
        // What ManageAfetqad.addDoc actually writes today.
        let a: AfetqadAssignment = serde_json::from_str(
            r#"{
                "callerId": "caller1",
                "targetId": "target2",
                "weekKey": "2026-01-02",
                "priority": true,
                "status": "pending",
                "completed": false,
                "completedAt": null,
                "callNotes": null,
                "pointsAwarded": false,
                "pointsAwardedAt": null,
                "pointsLogId": null,
                "awardedPoints": null,
                "attendanceDate": null,
                "groupId": "chorus_11",
                "clonedFrom": "oldDoc",
                "createdAt": "2026-01-02T12:00:00Z"
            }"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(a.caller_id.as_deref(), Some("caller1"));
        assert_eq!(a.priority, Some(true));
        assert_eq!(a.completed, Some(false));
        assert_eq!(a.cloned_from.as_deref(), Some("oldDoc"));
        assert_eq!(a.points_awarded, Some(false));
    }

    #[test]
    fn revert_null_fields_deserialize() {
        // The revert write sets these to null (§5.1).
        let a: AfetqadAssignment = serde_json::from_str(
            r#"{"pointsAwarded":false,"pointsAwardedAt":null,"pointsLogId":null,"awardedPoints":null,"attendanceDate":null}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(a.points_awarded, Some(false));
        assert_eq!(a.points_log_id, None);
        assert_eq!(a.awarded_points, None);
        assert_eq!(a.attendance_date, None);
    }

    #[test]
    fn home_visit_shapes() {
        let v: HomeVisit = serde_json::from_str(
            r#"{"deaconId":"d","deaconName":"يوسف","visitDate":"2026-01-05","visitorId":"الخادم مينا","notes":"زيارة","groupId":"g"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(v.visit_date.as_deref(), Some("2026-01-05"));
        assert_eq!(v.visitor_id.as_deref(), Some("الخادم مينا"));
        // Live write shape (date + recordedBy).
        let v2: HomeVisit = serde_json::from_str(
            r#"{"deaconId":"d","date":"2026-01-05T10:00:00Z","notes":"n","recordedBy":"uid","groupId":"g","createdAt":"t"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(v2.date.as_deref(), Some("2026-01-05T10:00:00Z"));
        assert_eq!(v2.recorded_by.as_deref(), Some("uid"));
    }
}
