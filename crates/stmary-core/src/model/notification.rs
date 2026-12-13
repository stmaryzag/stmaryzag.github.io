//! Notifications models (APP_INVENTORY §4).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// `notifications_inbox` — per-user inbox card. Write shapes vary per source
/// (direct/scheduler/recurring historically omit `groupId` — preserved quirk,
/// plan §5.2); reads tolerate every variant.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InboxNotification {
    /// Firestore doc id (injected by the web layer from the snapshot — the
    /// C1 id-injection precedent; no write path uses the field).
    pub id: Option<String>,
    pub user_id: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    /// 'blue' | 'green' | 'red' | 'yellow'.
    pub color_tag: Option<String>,
    pub read: Option<bool>,
    pub created_at: Option<String>,
    pub group_id: Option<String>,
    /// Arbitrary push payload.
    pub data: Option<serde_json::Value>,
    /// Award-styled cards (monthly top-3 …).
    pub is_award: Option<bool>,
    /// Marked on recurring dispatches.
    pub is_recurring: Option<bool>,
    /// Loose card flavor written by some sources ('transfer' on khorus
    /// transfers, 'birthday' on greeting cards — live AdminDashboard
    /// writes it top-level; reads tolerate its absence).
    pub r#type: Option<String>,
    /// Suggested icon name ('Users' | 'Cake' | …) — display-only, tolerant.
    pub icon: Option<String>,
}

/// `notifications_scheduled` — one-time scheduled notifications.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScheduledNotification {
    pub title: Option<String>,
    pub body: Option<String>,
    /// ISO send time.
    pub send_at: Option<String>,
    pub sent: Option<bool>,
    pub actual_sent_at: Option<String>,
    /// 'all' | 'deacons' | 'parents' | 'specific_user'.
    pub audience: Option<String>,
    pub specific_user_id: Option<String>,
    /// 'blue' | 'green' | 'red' | 'yellow'.
    pub color_tag: Option<String>,
    pub group_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: Option<String>,
}

/// `recurring_notifications` — weekly recurring cards.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecurringNotification {
    pub title: Option<String>,
    pub body: Option<String>,
    /// 0..=6 (0 = Sunday).
    pub day_of_week: Option<i64>,
    /// "HH:mm".
    pub time: Option<String>,
    /// 'all' | 'deacons' | 'parents'.
    pub audience: Option<String>,
    /// 'blue' | 'green' | 'red' | 'yellow'.
    pub color_tag: Option<String>,
    pub active: Option<bool>,
    /// ISO week key "YYYY-Wnn" (weekly dedupe — see `timeutil::iso_week_key`).
    pub last_dispatched_week_key: Option<String>,
    pub last_dispatched_at: Option<String>,
    pub created_at: Option<String>,
    pub created_by: Option<String>,
    pub group_id: Option<String>,
}

/// `notifications` — the broadcast log (written by the chorus broadcast tab;
/// loose shape, extra fields tolerated).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BroadcastLog {
    pub title: Option<String>,
    pub body: Option<String>,
    /// 'all' | 'deacons' | 'parents'.
    pub audience: Option<String>,
    pub group_id: Option<String>,
    pub sent_by: Option<String>,
    pub sent_by_name: Option<String>,
    pub recipient_count: Option<i64>,
    pub created_at: Option<String>,
    /// e.g. 'chorus_broadcast'.
    pub r#type: Option<String>,
    #[serde(flatten)]
    pub extra: Option<HashMap<String, serde_json::Value>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_direct_write_shape() {
        // notificationHelper.sendDirectNotification (no groupId — preserved quirk).
        let n: InboxNotification = serde_json::from_str(
            r#"{"userId":"u","title":"✨ حصلت على +100 نقطة جديدة!","body":"النشاط: حضور: القداس","colorTag":"green","createdAt":"2026-01-04T09:00:00Z","read":false,"isAward":false}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(n.user_id.as_deref(), Some("u"));
        assert_eq!(n.color_tag.as_deref(), Some("green"));
        assert_eq!(n.read, Some(false));
        assert_eq!(n.group_id, None);
        assert_eq!(n.is_award, Some(false));
    }

    #[test]
    fn inbox_award_and_broadcast_shapes() {
        // Award card (monthly top-3).
        let a: InboxNotification = serde_json::from_str(
            r#"{"userId":"u","title":"🏆 مبروك!","body":"تهانينا","colorTag":"yellow","isAward":true,"isRecurring":true,"groupId":"chorus_11","data":{"type":"chorus_broadcast","groupId":"chorus_11","audience":"deacons"}}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(a.is_award, Some(true));
        assert_eq!(a.is_recurring, Some(true));
        assert!(a.data.is_some());
        assert_eq!(
            a.data
                .as_ref()
                .and_then(|d| d.get("type"))
                .and_then(|t| t.as_str()),
            Some("chorus_broadcast")
        );
        // Broadcast inbox write (with groupId).
        let b: InboxNotification = serde_json::from_str(
            r#"{"userId":"u2","title":"إشعار","body":"نص","colorTag":"blue","read":false,"createdAt":"t","groupId":"chorus_12"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(b.group_id.as_deref(), Some("chorus_12"));
    }

    #[test]
    fn scheduled_write_shape() {
        let s: ScheduledNotification = serde_json::from_str(
            r#"{"title":"تذكير","body":"نص","colorTag":"blue","audience":"specific_user","specificUserId":"u9","sendAt":"2026-01-09T20:00:00.000Z","createdBy":"admin","createdAt":"2026-01-01T10:00:00Z","sent":false,"groupId":"chorus_11"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(s.audience.as_deref(), Some("specific_user"));
        assert_eq!(s.specific_user_id.as_deref(), Some("u9"));
        assert_eq!(s.sent, Some(false));
        // After dispatch: sent:true, actualSentAt set.
        let s2: ScheduledNotification =
            serde_json::from_str(r#"{"sent":true,"actualSentAt":"2026-01-09T20:00:05Z"}"#)
                .ok()
                .unwrap_or_default();
        assert_eq!(s2.sent, Some(true));
        assert_eq!(s2.actual_sent_at.as_deref(), Some("2026-01-09T20:00:05Z"));
    }

    #[test]
    fn recurring_write_shape() {
        let r: RecurringNotification = serde_json::from_str(
            r#"{"title":"🔔 تذكير","body":"نص","dayOfWeek":4,"time":"20:00","audience":"all","colorTag":"blue","active":true,"lastDispatchedWeekKey":"2026-W02","lastDispatchedAt":"2026-01-09T20:00:00Z","createdAt":"t","createdBy":"u","groupId":"chorus_11"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(r.day_of_week, Some(4));
        assert_eq!(r.time.as_deref(), Some("20:00"));
        assert_eq!(r.last_dispatched_week_key.as_deref(), Some("2026-W02"));
        assert_eq!(r.active, Some(true));
    }

    #[test]
    fn broadcast_log_shape() {
        let b: BroadcastLog = serde_json::from_str(
            r#"{"title":"إشعار","body":"نص","audience":"deacons","groupId":"chorus_11","sentBy":"uid","sentByName":"أدمن الخورس","recipientCount":12,"createdAt":"t","type":"chorus_broadcast"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(b.recipient_count, Some(12));
        assert_eq!(b.r#type.as_deref(), Some("chorus_broadcast"));
        // Unknown fields are flattened into extra (never dropped hard).
        let b2: BroadcastLog = serde_json::from_str(r#"{"title":"t","futureField":1}"#)
            .ok()
            .unwrap_or_default();
        assert!(b2.extra.is_some_and(|m| m.contains_key("futureField")));
    }

    #[test]
    fn inbox_type_and_icon_fields_parse() {
        // Khorus-transfer card (Rust app write shape) + the live birthday
        // card — both carry top-level `type`/`icon`; reads tolerate absence.
        let t: InboxNotification = serde_json::from_str(
            r#"{"userId":"u","title":"تم نقلك","body":"أهلاً","read":false,"type":"transfer","icon":"Users","groupId":"g2"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(t.r#type.as_deref(), Some("transfer"));
        assert_eq!(t.icon.as_deref(), Some("Users"));
        let b: InboxNotification = serde_json::from_str(
            r#"{"userId":"u","title":"🎂","read":false,"type":"birthday","icon":"Cake"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(b.r#type.as_deref(), Some("birthday"));
        // Legacy card without them still parses (None everywhere).
        let n: InboxNotification = serde_json::from_str(r#"{"userId":"u","read":true}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(n.r#type, None);
        assert_eq!(n.icon, None);
    }
}
