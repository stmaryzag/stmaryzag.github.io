//! Inter-group competitions + monthly winners (APP_INVENTORY §4).

use serde::{Deserialize, Serialize};

/// `group_competitions.finalizedRankings[]` entry (§5.3 explicit struct).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FinalizedRanking {
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    /// Aggregate score (fractional under average_per_deacon / weights).
    pub score: Option<f64>,
    pub rank: Option<i64>,
}

/// `group_competitions.categoryWeights` — category name → weight (§5.3 typed;
/// f64 — the live form parses floats, e.g. step 0.1).
pub type CategoryWeights = std::collections::HashMap<String, f64>;

/// `group_competitions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupCompetition {
    /// Firestore doc id (injected by the web layer from the snapshot).
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// Empty = all groups.
    pub participating_group_ids: Option<Vec<String>>,
    /// 'sum' | 'average_per_deacon'.
    pub scoring_mode: Option<String>,
    pub included_categories: Option<Vec<String>>,
    pub category_weights: Option<CategoryWeights>,
    pub active: Option<bool>,
    pub finalized_rankings: Option<Vec<FinalizedRanking>>,
    pub finalized_at: Option<String>,
    pub created_at: Option<String>,
    pub created_by: Option<String>,
}

/// `group_competition_participants`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupCompetitionParticipant {
    pub competition_id: Option<String>,
    pub group_id: Option<String>,
    /// Aggregate score (fractional under average_per_deacon / weights).
    pub score: Option<f64>,
    pub last_updated: Option<String>,
}

/// `monthly_winners` — hall of fame top-3 (doc: top3[]… declared per group).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MonthlyWinner {
    /// "YYYY-MM".
    pub month_key: Option<String>,
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    pub group_id: Option<String>,
    pub total_points: Option<i64>,
    /// 1..=3.
    pub rank: Option<i64>,
    pub declared_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competition_round_trips_live_shape() {
        let json = r#"{
            "name": "مسابقة الخوارس",
            "description": "",
            "startDate": "2026-01-01",
            "endDate": "2026-01-31",
            "participatingGroupIds": ["chorus_11", "chorus_12", "chorus_13"],
            "scoringMode": "sum",
            "includedCategories": ["liturgy", "hymns"],
            "categoryWeights": {"liturgy": 2, "hymns": 1.5},
            "active": true,
            "finalizedRankings": [
                {"groupId": "chorus_11", "groupName": "الخورس الحادي عشر", "score": 5400, "rank": 1},
                {"groupId": "chorus_12", "groupName": "الخورس الثاني عشر", "score": 5100, "rank": 2}
            ],
            "finalizedAt": "2026-02-01T10:00:00Z",
            "createdAt": "2026-01-01T00:00:00Z",
            "createdBy": "uid"
        }"#;
        let c: GroupCompetition = serde_json::from_str(json).ok().unwrap_or_default();
        assert_eq!(c.scoring_mode.as_deref(), Some("sum"));
        assert_eq!(
            c.participating_group_ids,
            Some(vec![
                "chorus_11".to_string(),
                "chorus_12".to_string(),
                "chorus_13".to_string()
            ])
        );
        let w = c.category_weights.clone().unwrap_or_default();
        assert_eq!(w.get("liturgy"), Some(&2.0));
        assert_eq!(w.get("hymns"), Some(&1.5));
        let r = c.finalized_rankings.clone().unwrap_or_default();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].rank, Some(1));
        assert_eq!(r[0].group_name.as_deref(), Some("الخورس الحادي عشر"));
        // Fractional scores round-trip (average_per_deacon / weights parity).
        assert_eq!(r[1].score, Some(5100.0));
        let frac: GroupCompetition = serde_json::from_str(
            r#"{"finalizedRankings":[{"groupId":"g","groupName":"خ","score":450.33,"rank":1}]}"#,
        )
        .ok()
        .unwrap_or_default();
        let rows = frac.finalized_rankings.clone().unwrap_or_default();
        assert_eq!(rows[0].score, Some(450.33));
        // camelCase round trip.
        let out = serde_json::to_string(&c).ok().unwrap_or_default();
        assert!(out.contains("\"finalizedRankings\":["));
        assert!(out.contains("\"categoryWeights\":{"));
    }

    #[test]
    fn participant_shape() {
        let p: GroupCompetitionParticipant = serde_json::from_str(
            r#"{"competitionId":"c1","groupId":"chorus_13","score":4900,"lastUpdated":"2026-01-20T09:00:00Z"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(p.competition_id.as_deref(), Some("c1"));
        assert_eq!(p.score, Some(4900.0));
        // Fractional participant scores deserialize (live writes floats).
        let p2: GroupCompetitionParticipant =
            serde_json::from_str(r#"{"competitionId":"c1","groupId":"g","score":150.5}"#)
                .ok()
                .unwrap_or_default();
        assert_eq!(p2.score, Some(150.5));
    }

    #[test]
    fn monthly_winner_shape() {
        let w: MonthlyWinner = serde_json::from_str(
            r#"{"monthKey":"2026-01","deaconId":"uid9","deaconName":"يوسف فايز","groupId":"chorus_11","totalPoints":1200,"rank":1,"declaredAt":"2026-02-01T10:00:00Z"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(w.month_key.as_deref(), Some("2026-01"));
        assert_eq!(w.rank, Some(1));
        assert_eq!(w.total_points, Some(1200));
    }
}
