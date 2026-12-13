//! Activities / attendance / points / subscriptions models (APP_INVENTORY §4).

use serde::{Deserialize, Serialize};

/// `activity_types` — defaults: القداس 100، الحصة 80، العشية 50، التسبحة 50،
/// نشاط آخر 10 (requires approval).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ActivityType {
    /// Firestore doc id (injected by the web layer from the snapshot).
    pub id: Option<String>,
    pub name: Option<String>,
    pub default_points: Option<i64>,
    pub requires_approval: Option<bool>,
    pub active: Option<bool>,
    pub icon: Option<String>,
    /// 'liturgy' | 'confession' | 'hymns' | 'service' | 'study' | 'quiz' | 'other'.
    pub category: Option<String>,
    pub group_id: Option<String>,
}

/// `levels` — per-khorus ladder overrides (`${groupId}_level_${n}` doc ids);
/// the default 12-tier XP ladder lives in `crate::gamification` (legacy
/// global `level_N` docs are never read — §9.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserLevel {
    pub level_number: Option<i64>,
    pub title: Option<String>,
    /// XP threshold when used as a per-khorus override.
    pub min_points: Option<i64>,
    pub badge_color: Option<String>,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub group_id: Option<String>,
}

/// `attendance_records` — doc id `${deaconId}_${activityTypeId}_${date}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AttendanceRecord {
    pub deacon_id: Option<String>,
    /// ACTUAL field name (never the stale `activityId`).
    pub activity_type_id: Option<String>,
    pub activity_name: Option<String>,
    /// "YYYY-MM-DDTHH:mm:ssZ"-style datetime.
    pub date: Option<String>,
    pub month_key: Option<String>,
    pub recorded_by_name: Option<String>,
    pub recorded_by: Option<String>,
    /// Always 'confirmed' in practice.
    pub status: Option<String>,
    pub timestamp: Option<String>,
    pub group_id: Option<String>,
}

/// `points_log` — the audit log behind XP. Deterministic ids: `att_pt_…`,
/// `sub_points_…`, `afteqad_reward_…`; manual/quiz entries use auto ids.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PointLog {
    pub deacon_id: Option<String>,
    pub reason: Option<String>,
    /// ± points.
    pub points: Option<i64>,
    pub date: Option<String>,
    pub added_by: Option<String>,
    /// "YYYY-MM".
    pub month_key: Option<String>,
    pub activity_type_id: Option<String>,
    pub group_id: Option<String>,
    pub competition_id: Option<String>,
    /// 'manual' | 'afteqad_reward' | attendance (unset) | …
    pub source: Option<String>,
    pub afetqad_assignment_id: Option<String>,
    pub target_deacon_id: Option<String>,
    pub attendance_date: Option<String>,
    /// legacy subscription marker written by the live app.
    pub is_subscription: Option<bool>,
    /// legacy `type: 'subscription_reward'` docs.
    #[serde(rename = "type")]
    pub log_type: Option<String>,
}

/// `subscriptions` — doc id `${deaconId}_${monthKey}` (web layer convention).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Subscription {
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    pub group_id: Option<String>,
    /// "YYYY-MM".
    pub month_key: Option<String>,
    pub year: Option<i64>,
    pub month: Option<i64>,
    /// EGP (default 30).
    pub amount: Option<i64>,
    pub paid: Option<bool>,
    pub paid_at: Option<String>,
    pub recorded_by: Option<String>,
    pub recorded_by_name: Option<String>,
    pub notes: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_type_shape() {
        let a: ActivityType = serde_json::from_str(
            r#"{"name":"القداس","defaultPoints":100,"requiresApproval":false,"active":true,"icon":"⛪","category":"liturgy","groupId":"chorus_11"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(a.name.as_deref(), Some("القداس"));
        assert_eq!(a.default_points, Some(100));
        assert_eq!(a.category.as_deref(), Some("liturgy"));
    }

    #[test]
    fn attendance_record_uses_activity_type_id() {
        let r: AttendanceRecord = serde_json::from_str(
            r#"{
                "deaconId": "uid1",
                "activityTypeId": "act1",
                "activityName": "القداس",
                "date": "2026-01-04T08:30:00Z",
                "monthKey": "2026-01",
                "recordedByName": "خادم",
                "recordedBy": "uid2",
                "status": "confirmed",
                "timestamp": "2026-01-04T08:31:00Z",
                "groupId": "chorus_11"
            }"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(r.activity_type_id.as_deref(), Some("act1"));
        assert_eq!(r.status.as_deref(), Some("confirmed"));
        assert_eq!(r.month_key.as_deref(), Some("2026-01"));
    }

    #[test]
    fn points_log_all_write_shapes() {
        // attendance award
        let p1: PointLog = serde_json::from_str(
            r#"{"deaconId":"d","activityTypeId":"a","reason":"حضور: القداس","points":100,"date":"2026-01-04T08:30:00Z","addedBy":"u","monthKey":"2026-01","groupId":"g"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(p1.points, Some(100));
        // afteqad reward
        let p2: PointLog = serde_json::from_str(
            r#"{"deaconId":"caller","reason":"مكافأة نجاح افتقاد الشماس (يوسف) وحضوره القداس ✨","points":50,"date":"2026-01-04T09:00:00Z","addedBy":"system","monthKey":"2026-01","source":"afteqad_reward","afetqadAssignmentId":"asg1","targetDeaconId":"target","attendanceDate":"2026-01-04","groupId":"g"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(p2.source.as_deref(), Some("afteqad_reward"));
        assert_eq!(p2.afetqad_assignment_id.as_deref(), Some("asg1"));
        assert_eq!(p2.target_deacon_id.as_deref(), Some("target"));
        // subscription award (legacy markers)
        let p3: PointLog = serde_json::from_str(
            r#"{"deaconId":"d","reason":"سداد اشتراك خورس الشمامسة الشهري (يناير 2026)","points":300,"isSubscription":true,"monthKey":"2026-01"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(p3.is_subscription, Some(true));
        // manual deduction
        let p4: PointLog = serde_json::from_str(
            r#"{"deaconId":"d","reason":"سبب","points":-20,"source":"manual","activityTypeId":"manual"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(p4.points, Some(-20));
    }

    #[test]
    fn levels_doc_shape() {
        let l: UserLevel = serde_json::from_str(
            r##"{"levelNumber":2,"title":"طالب","minPoints":100,"badgeColor":"#10B981","icon":"📖","description":"","groupId":"chorus_11"}"##,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(l.level_number, Some(2));
        assert_eq!(l.min_points, Some(100));
        assert_eq!(l.group_id.as_deref(), Some("chorus_11"));
    }

    #[test]
    fn subscription_shape() {
        let s: Subscription = serde_json::from_str(
            r#"{"deaconId":"d","deaconName":"يوسف","groupId":"chorus_11","monthKey":"2026-01","year":2026,"month":1,"amount":30,"paid":true,"paidAt":"2026-01-05T10:00:00Z","recordedBy":"uid","recordedByName":"خادم","notes":""}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(s.month_key.as_deref(), Some("2026-01"));
        assert_eq!(s.amount, Some(30));
        assert_eq!(s.paid, Some(true));
        assert_eq!(s.recorded_by_name.as_deref(), Some("خادم"));
    }
}
