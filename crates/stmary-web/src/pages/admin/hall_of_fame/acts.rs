//! Hall of fame computations + write paths (plan §7 `/admin/hall-of-fame`):
//! the monthly top-3 computation (`points_log` of the active khorus +
//! monthKey, summed per deacon, group-membership re-verified per deacon), the
//! declare write (`monthly_winners/{groupId}_{monthKey}` — deterministic id,
//! re-declare overwrites) and the mass-congratulate OneSignal push (push-only
//! parity — plan row).

use std::collections::HashMap;

use crate::interop::{self, InteropError};
use crate::pages::acts::push::{send_push, PushParams};

/// One top-3 winner entry (the `top3[]` doc shape — camelCase fields,
/// matching the live HallOfFame docs).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Top3Entry {
    pub deacon_id: String,
    pub deacon_name: String,
    pub photo_url: String,
    pub team_id: String,
    pub total_points: i64,
    pub rank: i64,
}

/// The current monthKey ("YYYY-MM") from the JS clock.
pub(crate) fn current_month_key() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}", d.get_full_year(), d.get_month() + 1)
}

/// The previous monthKey of "YYYY-MM" (year rollover aware).
pub(crate) fn previous_month_key(month_key: &str) -> Option<String> {
    let mut parts = month_key.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: i32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let (y, m) = if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    };
    Some(format!("{y:04}-{m:02}"))
}

/// Computes the top-3 winners of one month: sums `points_log` per deacon,
/// sorts desc, verifies each top deacon actually belongs to the khorus (the
/// multi-group safety check) and re-assigns clean ranks.
pub(crate) async fn compute_top3(
    group_id: &str,
    month_key: &str,
) -> Result<Vec<Top3Entry>, InteropError> {
    let docs = interop::get(
        "points_log",
        serde_json::json!({
            "wheres": [["groupId", "==", group_id], ["monthKey", "==", month_key]]
        }),
    )
    .await?;
    let mut sums: HashMap<String, i64> = HashMap::new();
    for doc in docs.iter() {
        let Some(deacon_id) = doc.data.get("deaconId").and_then(|v| v.as_str()) else {
            continue;
        };
        let pts = doc.data.get("points").and_then(|v| v.as_i64()).unwrap_or(0);
        *sums.entry(deacon_id.to_string()).or_insert(0) += pts;
    }
    let mut ranked: Vec<(String, i64)> = sums.into_iter().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
    ranked.truncate(3);
    let mut out: Vec<Top3Entry> = Vec::new();
    for (deacon_id, total_points) in ranked {
        // Look up the deacon doc (name/photo/team) + group safety check.
        let user = interop::get_doc(&format!("users/{deacon_id}"))
            .await
            .ok()
            .flatten()
            .map(|d| d.data);
        let (name, photo, team, same_group) = match user {
            Some(data) => (
                data.get("fullName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("شماس")
                    .to_string(),
                data.get("photoUrl")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                data.get("teamId")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                data.get("groupId").and_then(|v| v.as_str()) == Some(group_id),
            ),
            None => ("شماس".into(), String::new(), String::new(), false),
        };
        if !same_group {
            // A deacon of another khorus whose points leaked → dropped.
            continue;
        }
        out.push(Top3Entry {
            deacon_id,
            deacon_name: name,
            photo_url: photo,
            team_id: team,
            total_points,
            rank: 0,
        });
    }
    // Re-assign clean ranks after any drops.
    for (i, entry) in out.iter_mut().enumerate() {
        entry.rank = (i + 1) as i64;
    }
    out.truncate(3);
    Ok(out)
}

/// The declare write: `monthly_winners/{groupId}_{monthKey}` (deterministic id
/// — re-declaring overwrites) with `{monthKey, groupId, top3[], declaredAt,
/// declaredBy = khorus name}`.
pub(crate) async fn declare_winners(
    group_id: &str,
    group_name: &str,
    month_key: &str,
    top3: &[Top3Entry],
) -> Result<(), InteropError> {
    let top3_json: Vec<serde_json::Value> = top3
        .iter()
        .map(|w| {
            serde_json::json!({
                "deaconId": w.deacon_id,
                "deaconName": w.deacon_name,
                "photoUrl": w.photo_url,
                "teamId": w.team_id,
                "totalPoints": w.total_points,
                "rank": w.rank,
            })
        })
        .collect();
    interop::set_doc(
        &format!("monthly_winners/{group_id}_{month_key}"),
        serde_json::json!({
            "monthKey": month_key,
            "groupId": group_id,
            "top3": top3_json,
            "declaredAt": interop::now_iso(),
            "declaredBy": group_name,
        }),
        false,
    )
    .await
}

/// The medal emoji of a top-3 rank (live congrats string).
pub(crate) fn medal_emoji(i: usize) -> &'static str {
    match i {
        0 => "🥇",
        1 => "🥈",
        2 => "🥉",
        _ => "🏅",
    }
}

/// «تهنئة جماعية» — the mass-congratulate push to the subscribed segment
/// (push-only parity, plan §7 row). `names` are the winners' display names.
/// Returns the recipient count (0 = nobody subscribed); `None` = transport/
/// auth failure.
pub(crate) async fn mass_congratulate(
    month_key: &str,
    names: &[String],
    group_id: &str,
) -> Option<i64> {
    let joined = names.join("، ");
    let params = PushParams {
        title: "🏆 إعلان الفائزين".into(),
        body: format!("مبروك للفائزين في {month_key}: {joined} 🎉"),
        included_segments: vec!["Subscribed Users".into()],
        url: Some("/#/admin/hall-of-fame".into()),
        data: Some(serde_json::json!({
            "type": "hall_of_fame",
            "monthKey": month_key,
            "groupId": group_id,
        })),
        ..PushParams::default()
    };
    match send_push(&params).await {
        Ok(Some(receipt)) => Some(receipt.recipients),
        Ok(None) => Some(0),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_month_rollover() {
        assert_eq!(previous_month_key("2026-01").as_deref(), Some("2025-12"));
        assert_eq!(previous_month_key("2026-03").as_deref(), Some("2026-02"));
        assert_eq!(previous_month_key("2026-12").as_deref(), Some("2026-11"));
        assert_eq!(previous_month_key("bad"), None);
        assert_eq!(previous_month_key("2026-13"), None);
    }

    #[test]
    fn medal_emoji_order() {
        assert_eq!(medal_emoji(0), "🥇");
        assert_eq!(medal_emoji(1), "🥈");
        assert_eq!(medal_emoji(2), "🥉");
        assert_eq!(medal_emoji(9), "🏅");
    }

    #[test]
    fn top3_entry_serializes_live_shape() {
        let w = Top3Entry {
            deacon_id: "u1".into(),
            deacon_name: "يوسف فايز".into(),
            photo_url: String::new(),
            team_id: "team1".into(),
            total_points: 1200,
            rank: 1,
        };
        let v = serde_json::to_value(&w).unwrap_or_default();
        assert_eq!(v["deaconId"], "u1");
        assert_eq!(v["deaconName"], "يوسف فايز");
        assert_eq!(v["totalPoints"], 1200);
        assert_eq!(v["rank"], 1);
    }
}
