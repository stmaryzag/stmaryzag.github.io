//! Group / settings / areas / teams models (APP_INVENTORY §4).

use serde::{Deserialize, Serialize};

/// `groups` — the khorus registry, single source of truth (id = e.g.
/// `chorus_11` / `main`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    pub id: Option<String>,
    /// e.g. "الخورس الحادي عشر".
    pub name: Option<String>,
    /// Machine-friendly code, e.g. "chorus_11".
    pub code: Option<String>,
    /// 11 / 12 / 13 …
    #[serde(rename = "order")]
    pub order: Option<i64>,
    pub description: Option<String>,
    /// Hex accent, e.g. "#3B82F6".
    pub color: Option<String>,
    /// Emoji or lucide icon name, e.g. "🕊️".
    pub icon: Option<String>,
    pub active: Option<bool>,
    pub created_at: Option<String>,
    pub created_by: Option<String>,
    /// Assigned chorus admins (أدمن الخورس).
    pub admin_ids: Option<Vec<String>>,
    pub admin_names: Option<Vec<String>>,
    /// Assigned servants (خدام).
    pub servant_ids: Option<Vec<String>>,
    pub servant_names: Option<Vec<String>>,
    pub settings: Option<GroupSettings>,
}

/// `groups.settings` — per-khorus configurable settings
/// (defaults: 30 EGP / 300 pts / 50 pts / competitions on).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupSettings {
    /// EGP (default 30).
    pub monthly_subscription_amount: Option<i64>,
    /// Points awarded on payment (default 300).
    pub subscription_points: Option<i64>,
    /// Points per afteqad call (default 50).
    pub afteqad_call_points: Option<i64>,
    pub enable_inter_group_competitions: Option<bool>,
    /// 'all' | 'deacons' | 'parents' (lazy default 'all' — plan §6).
    pub default_audience: Option<String>,
}

/// `system_settings/general_config` — legacy fallback (group settings preferred).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemSettings {
    /// default 300.
    pub subscription_points: Option<i64>,
    /// default 30.
    pub subscription_amount: Option<i64>,
    /// default 50.
    pub afteqad_call_points: Option<i64>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
}

/// `areas`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Area {
    /// Firestore doc id (injected by the web layer from the snapshot —
    /// users reference areas by doc id, `users.areaId`).
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub group_id: Option<String>,
    pub created_at: Option<String>,
}

/// `teams`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Team {
    /// Firestore doc id (injected by the web layer from the snapshot —
    /// users reference teams by doc id, `users.teamId`).
    pub id: Option<String>,
    pub name: Option<String>,
    pub member_ids: Option<Vec<String>>,
    pub team_monthly_points: Option<i64>,
    pub group_id: Option<String>,
    pub created_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_round_trips_live_shape() {
        let json = r##"{
            "id": "chorus_11",
            "name": "الخورس الحادي عشر",
            "code": "chorus_11",
            "order": 11,
            "description": "خورس الحادي عشر — خدمة القداسات والألحان والتسبحة",
            "color": "#3B82F6",
            "icon": "🕊️",
            "active": true,
            "createdAt": "2026-01-01T00:00:00.000Z",
            "createdBy": "uid",
            "adminIds": ["u1"],
            "adminNames": ["مدير"],
            "servantIds": [],
            "servantNames": [],
            "settings": {
                "monthlySubscriptionAmount": 30,
                "subscriptionPoints": 300,
                "afteqadCallPoints": 50,
                "enableInterGroupCompetitions": true
            },
            "unknownFutureField": {"ignored": true}
        }"##;
        let g: Group = serde_json::from_str(json).ok().unwrap_or_default();
        assert_eq!(g.id.as_deref(), Some("chorus_11"));
        assert_eq!(g.name.as_deref(), Some("الخورس الحادي عشر"));
        assert_eq!(g.order, Some(11));
        assert_eq!(g.color.as_deref(), Some("#3B82F6"));
        let s = g.settings.clone().unwrap_or_default();
        assert_eq!(s.monthly_subscription_amount, Some(30));
        assert_eq!(s.subscription_points, Some(300));
        assert_eq!(s.afteqad_call_points, Some(50));
        assert_eq!(s.enable_inter_group_competitions, Some(true));
        assert_eq!(s.default_audience, None); // lazy default not written (§6)
                                              // Re-serialize keeps camelCase byte-compat.
        let out = serde_json::to_string(&g).ok().unwrap_or_default();
        assert!(out.contains("\"monthlySubscriptionAmount\":30"));
        assert!(out.contains("\"adminIds\":[\"u1\"]"));
    }

    #[test]
    fn empty_group_doc_is_tolerated() {
        let g: Group = serde_json::from_str("{}").ok().unwrap_or_default();
        assert_eq!(g, Group::default());
        let s: GroupSettings = serde_json::from_str("{}").ok().unwrap_or_default();
        assert_eq!(s, GroupSettings::default());
    }

    #[test]
    fn system_settings_legacy_doc() {
        let ss: SystemSettings = serde_json::from_str(
            r#"{"subscriptionPoints":300,"afteqadCallPoints":50,"subscriptionAmount":30,"updatedAt":"t","updatedBy":"u"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(ss.subscription_points, Some(300));
        assert_eq!(ss.subscription_amount, Some(30));
        assert_eq!(ss.afteqad_call_points, Some(50));
    }

    #[test]
    fn areas_and_teams() {
        let t: Team = serde_json::from_str(
            r#"{"name":"فريق","memberIds":["a","b"],"teamMonthlyPoints":120,"groupId":"chorus_11"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(t.member_ids, Some(vec!["a".to_string(), "b".to_string()]));
        assert_eq!(t.team_monthly_points, Some(120));
        let a: Area = serde_json::from_str(r#"{"name":"العاصمة","description":""}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(a.name.as_deref(), Some("العاصمة"));
    }
}
