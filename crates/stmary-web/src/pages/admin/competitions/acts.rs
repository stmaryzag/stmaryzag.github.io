//! Competitions computations + write paths (plan §7 `/admin/competitions`):
//! the live leaderboard computation (`points_log` in the inclusive date range,
//! participating-group + optional category filter, optional category weights,
//! `average_per_deacon` division), dense ranking, the participant-doc
//! persistence (`group_competition_participants/{compId}_{gid}`), the
//! finalize write (`finalizedRankings` + `finalizedAt` + `active:false`) and
//! the delete cleanup.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;

use stmary_core::model::activity::ActivityType;
use stmary_core::model::competition::GroupCompetition;

use crate::interop::{self, InteropError};
use crate::store::group::GroupStore;

/// The five scoring categories (live `CATEGORIES` verbatim).
pub(crate) const CATEGORIES: [(&str, &str); 5] = [
    ("liturgy", "قداس إلهي"),
    ("confession", "سر اعتراف"),
    ("hymns", "حصة ألحان"),
    ("service", "خدمة خورس"),
    ("other", "نشاط آخر"),
];

/// Arabic label of a category id (falls back to the raw id).
pub(crate) fn category_label(id: &str) -> &str {
    CATEGORIES
        .iter()
        .find(|(k, _)| *k == id)
        .map(|(_, label)| *label)
        .unwrap_or(id)
}

/// One leaderboard row (dense-ranked).
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RankedGroup {
    pub group_id: String,
    pub group_name: String,
    pub score: f64,
    pub rank: i64,
}

/// `Math.round(x * 100) / 100` (live two-decimal rounding).
fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Dense ranks on a score-descending sort: ties share a rank, the next
/// distinct score gets the count-based rank (live `assignDenseRanks`).
pub(crate) fn assign_dense_ranks(mut rows: Vec<RankedGroup>) -> Vec<RankedGroup> {
    rows.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut last: Option<f64> = None;
    let mut current = 0i64;
    for (i, row) in rows.iter_mut().enumerate() {
        let score = row.score;
        if last != Some(score) {
            current = (i + 1) as i64;
            last = Some(score);
        }
        row.rank = current;
    }
    rows
}

/// The `activityTypeId → category` map of the whole activity list.
pub(crate) fn cats_map(activities: &[ActivityType]) -> HashMap<String, String> {
    activities
        .iter()
        .filter_map(|a| {
            let id = a.id.clone()?;
            let cat = a.category.clone()?;
            Some((id, cat))
        })
        .collect()
}

/// Participating ids of a competition (an empty list = every khorus — live
/// fallback to all group ids).
pub(crate) fn participating_ids(comp: &GroupCompetition, groups: &GroupStore) -> Vec<String> {
    let parts = comp.participating_group_ids.clone().unwrap_or_default();
    if !parts.is_empty() {
        parts
    } else {
        groups
            .groups
            .get()
            .into_iter()
            .filter_map(|g| g.id)
            .collect()
    }
}

/// Form validation (live messages verbatim).
pub(crate) fn validate_form(name: &str, start: &str, end: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() || start.is_empty() || end.is_empty() {
        return Err("الاسم وتاريخ البداية والنهاية مطلوبة.");
    }
    if end < start {
        return Err("تاريخ النهاية يجب أن يكون بعد تاريخ البداية.");
    }
    Ok(())
}

/// The deacon count of one khorus (`average_per_deacon` divisor; 0 on failure
/// — the live `getDeaconCount` failure path).
async fn deacon_count(gid: &str) -> usize {
    interop::get(
        "users",
        serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", gid]] }),
    )
    .await
    .map(|docs| docs.len())
    .unwrap_or(0)
}

/// Computes the live leaderboard: `points_log` docs dated in
/// `[startDate, endDateT23:59:59]`, filtered by participating groups and
/// (optionally) activity category, weighted per category, summed per khorus
/// (divided by the deacon count under `average_per_deacon`).
pub(crate) async fn compute_leaderboard(
    comp: &GroupCompetition,
    groups: &GroupStore,
    cats: &HashMap<String, String>,
) -> Result<Vec<RankedGroup>, InteropError> {
    let start = comp.start_date.clone().unwrap_or_default();
    let end = comp.end_date.clone().unwrap_or_default();
    let end_inclusive = format!("{end}T23:59:59");
    let docs = interop::get(
        "points_log",
        serde_json::json!({
            "wheres": [["date", ">=", start], ["date", "<=", end_inclusive]]
        }),
    )
    .await?;
    let parts = participating_ids(comp, groups);
    let set: HashSet<String> = parts.iter().cloned().collect();
    let included: Option<HashSet<String>> = comp
        .included_categories
        .clone()
        .filter(|c| !c.is_empty())
        .map(|c| c.into_iter().collect());
    let weights = comp.category_weights.clone().unwrap_or_default();
    let mut sums: HashMap<String, f64> = HashMap::new();
    for doc in docs.iter() {
        let Some(gid) = doc.data.get("groupId").and_then(|v| v.as_str()) else {
            continue;
        };
        if !set.contains(gid) {
            continue;
        }
        // Category filter: uncategorised entries are skipped when a filter
        // is active (live behavior).
        let cat = doc
            .data
            .get("activityTypeId")
            .and_then(|v| v.as_str())
            .and_then(|a| cats.get(a).cloned());
        if let Some(inc) = &included {
            match cat.as_deref() {
                Some(c) if inc.contains(c) => {}
                _ => continue,
            }
        }
        let mut pts = doc
            .data
            .get("points")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if let Some(c) = cat.as_deref() {
            if let Some(w) = weights.get(c) {
                pts *= *w;
            }
        }
        *sums.entry(gid.to_string()).or_insert(0.0) += pts;
    }
    let mut rows: Vec<RankedGroup> = Vec::new();
    for gid in parts.iter() {
        let group_name = groups
            .find(gid)
            .and_then(|g| g.name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "خورس".into());
        let mut score = *sums.get(gid).unwrap_or(&0.0);
        if comp.scoring_mode.as_deref() == Some("average_per_deacon") {
            let count = deacon_count(gid).await;
            score = if count > 0 { score / count as f64 } else { 0.0 };
        }
        rows.push(RankedGroup {
            group_id: gid.clone(),
            group_name,
            score: round2(score),
            rank: 0,
        });
    }
    Ok(assign_dense_ranks(rows))
}

/// Persists the participant docs (`{compId}_{gid}`, merge) with the live score
/// + `lastUpdated` — the "تحديث النتيجة" write.
pub(crate) async fn persist_participants(
    comp_id: &str,
    rows: &[RankedGroup],
) -> Result<usize, InteropError> {
    let last_updated = interop::now_iso();
    for r in rows.iter() {
        interop::set_doc(
            &format!("group_competition_participants/{comp_id}_{}", r.group_id),
            serde_json::json!({
                "competitionId": comp_id,
                "groupId": r.group_id,
                "score": r.score,
                "lastUpdated": last_updated,
            }),
            true,
        )
        .await?;
    }
    Ok(rows.len())
}

/// The finalize write: `active:false` + `finalizedAt` + the
/// `finalizedRankings` snapshot.
pub(crate) async fn finalize_competition(
    comp_id: &str,
    rows: &[RankedGroup],
) -> Result<(), InteropError> {
    let rankings: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "groupId": r.group_id,
                "groupName": r.group_name,
                "score": r.score,
                "rank": r.rank,
            })
        })
        .collect();
    interop::update_fields(
        &format!("group_competitions/{comp_id}"),
        serde_json::json!({
            "active": false,
            "finalizedAt": interop::now_iso(),
            "finalizedRankings": rankings,
        }),
    )
    .await
}

/// Deletes a competition + its participant docs (best-effort cleanup).
pub(crate) async fn delete_competition(comp_id: &str) -> Result<(), InteropError> {
    if let Ok(parts) = interop::get(
        "group_competition_participants",
        serde_json::json!({ "wheres": [["competitionId", "==", comp_id]] }),
    )
    .await
    {
        for d in parts.iter() {
            let _ = interop::del_doc(&format!("group_competition_participants/{}", d.id)).await;
        }
    }
    interop::del_doc(&format!("group_competitions/{comp_id}")).await
}

/// The create payload (empty participating list = all khoruses; empty
/// categories/weights omitted — live field omission parity).
// Prop-bag pattern (§5.1): the live setDoc payload carries every competition
// field — same shape as the React form submit.
#[allow(clippy::too_many_arguments)]
pub(crate) fn competition_doc(
    name: &str,
    description: &str,
    start: &str,
    end: &str,
    parts: &[String],
    scoring: &str,
    cats: &[String],
    weights: &HashMap<String, f64>,
    active: bool,
) -> serde_json::Value {
    let mut v = serde_json::json!({
        "name": name.trim(),
        "description": description.trim(),
        "startDate": start,
        "endDate": end,
        "participatingGroupIds": parts,
        "scoringMode": scoring,
        "active": active,
    });
    if let Some(map) = v.as_object_mut() {
        if !cats.is_empty() {
            map.insert(
                "includedCategories".into(),
                serde_json::to_value(cats).unwrap_or_default(),
            );
        }
        if !weights.is_empty() {
            map.insert(
                "categoryWeights".into(),
                serde_json::to_value(weights).unwrap_or_default(),
            );
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(gid: &str, score: f64) -> RankedGroup {
        RankedGroup {
            group_id: gid.into(),
            group_name: format!("خورس {gid}"),
            score,
            rank: 0,
        }
    }

    #[test]
    fn dense_ranks_tie_and_gap() {
        let ranked = assign_dense_ranks(vec![row("a", 100.0), row("b", 100.0), row("c", 50.0)]);
        assert_eq!(ranked[0].rank, 1);
        assert_eq!(ranked[1].rank, 1); // tie shares the rank
        assert_eq!(ranked[2].rank, 3); // dense: next distinct = position
        assert!(ranked[0].score >= ranked[1].score);
    }

    #[test]
    fn round2_two_decimals() {
        assert_eq!(round2(450.333), 450.33);
        assert_eq!(round2(100.0), 100.0);
    }

    #[test]
    fn category_labels_verbatim() {
        assert_eq!(category_label("liturgy"), "قداس إلهي");
        assert_eq!(category_label("service"), "خدمة خورس");
        assert_eq!(category_label("unknown"), "unknown");
    }

    #[test]
    fn form_validation_messages() {
        assert_eq!(
            validate_form("", "", "").unwrap_err(),
            "الاسم وتاريخ البداية والنهاية مطلوبة."
        );
        assert_eq!(
            validate_form("م", "2026-02-01", "2026-01-01").unwrap_err(),
            "تاريخ النهاية يجب أن يكون بعد تاريخ البداية."
        );
        assert!(validate_form("مسابقة", "2026-01-01", "2026-01-31").is_ok());
    }

    #[test]
    fn competition_doc_omits_empty_optionals() {
        let doc = competition_doc(
            "مسابقة",
            "",
            "2026-01-01",
            "2026-01-31",
            &["chorus_11".into()],
            "sum",
            &[],
            &HashMap::new(),
            true,
        );
        assert_eq!(doc["name"], "مسابقة");
        assert!(doc.get("includedCategories").is_none());
        assert!(doc.get("categoryWeights").is_none());
        let mut w = HashMap::new();
        w.insert("liturgy".to_string(), 1.5);
        let doc2 = competition_doc(
            "م",
            "د",
            "2026-01-01",
            "2026-01-31",
            &[],
            "average_per_deacon",
            &["hymns".into()],
            &w,
            false,
        );
        assert_eq!(doc2["categoryWeights"]["liturgy"], 1.5);
        assert_eq!(doc2["includedCategories"][0], "hymns");
        assert_eq!(doc2["scoringMode"], "average_per_deacon");
        assert_eq!(doc["participatingGroupIds"][0], "chorus_11");
    }
}
