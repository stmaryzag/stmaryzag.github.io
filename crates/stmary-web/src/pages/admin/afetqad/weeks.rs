//! Afetqad week bookkeeping (split from `acts.rs`, plan §7 `/admin/afetqad`):
//! the week-scoped assignment writes — clear/clone/reset week, the call-done
//! toggle and the call-notes save.

use super::acts::previous_week_key;
use crate::interop::{self, InteropError};

/// Deletes every assignment of one week (inside the khorus only).
pub(crate) async fn clear_week(gid: &str, week_key: &str) -> Result<usize, InteropError> {
    let docs = interop::get(
        "afetqad_assignments",
        serde_json::json!({
            "wheres": [["weekKey", "==", week_key], ["groupId", "==", gid]]
        }),
    )
    .await?;
    for d in docs.iter() {
        interop::del_doc(&format!("afetqad_assignments/{}", d.id)).await?;
    }
    Ok(docs.len())
}

/// Clones last week's distribution into the current week (new ids, reset
/// completion + reward state) — live `handleCloneLastWeek`.
pub(crate) async fn clone_last_week(gid: &str, week_key: &str) -> Result<usize, InteropError> {
    let prev = previous_week_key(week_key);
    let docs = interop::get(
        "afetqad_assignments",
        serde_json::json!({
            "wheres": [["weekKey", "==", prev], ["groupId", "==", gid]]
        }),
    )
    .await?;
    if docs.is_empty() {
        return Err(InteropError::new(
            "afetqad/no-prev-week",
            "لا يوجد جدول افتقاد للأسبوع الماضي في هذا الخورس.",
        ));
    }
    clear_week(gid, week_key).await?;
    let now = interop::now_iso();
    let mut cloned = 0usize;
    for d in docs.iter() {
        let data = &d.data;
        let caller = data
            .get("callerId")
            .and_then(|v| v.as_str())
            .or_else(|| data.get("deaconId").and_then(|v| v.as_str()))
            .unwrap_or_default();
        let target = data
            .get("targetId")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        interop::add_doc(
            "afetqad_assignments",
            serde_json::json!({
                "deaconId": caller,
                "callerId": caller,
                "targetId": target,
                "weekKey": week_key,
                "priority": data.get("priority").and_then(|v| v.as_bool()).unwrap_or(false),
                "status": "pending",
                "completed": false,
                "completedAt": null,
                "callNotes": null,
                "pointsAwarded": false,
                "pointsAwardedAt": null,
                "pointsLogId": null,
                "awardedPoints": null,
                "attendanceDate": null,
                "groupId": gid,
                "clonedFrom": d.id,
                "createdAt": now,
            }),
        )
        .await?;
        cloned += 1;
    }
    Ok(cloned)
}

/// Resets the week: every assignment back to pending + cleared notes/awards.
pub(crate) async fn reset_week(gid: &str, week_key: &str) -> Result<usize, InteropError> {
    let docs = interop::get(
        "afetqad_assignments",
        serde_json::json!({
            "wheres": [["weekKey", "==", week_key], ["groupId", "==", gid]]
        }),
    )
    .await?;
    let mut reset = 0usize;
    for d in docs.iter() {
        interop::update_fields(
            &format!("afetqad_assignments/{}", d.id),
            serde_json::json!({
                "status": "pending",
                "completed": false,
                "completedAt": null,
                "callNotes": null,
                "pointsAwarded": false,
                "pointsAwardedAt": null,
                "pointsLogId": null,
                "awardedPoints": null,
                "attendanceDate": null,
            }),
        )
        .await?;
        reset += 1;
    }
    Ok(reset)
}

/// Toggles call-done: `status` completed/pending + `completedAt` (now/null).
pub(crate) async fn toggle_call(assignment_id: &str, completed: bool) -> Result<(), InteropError> {
    interop::update_fields(
        &format!("afetqad_assignments/{assignment_id}"),
        serde_json::json!({
            "status": if completed { "completed" } else { "pending" },
            "completed": completed,
            "completedAt": if completed { Some(interop::now_iso()) } else { None::<String> },
        }),
    )
    .await
}

/// Saves the call notes of one assignment.
pub(crate) async fn save_call_notes(assignment_id: &str, notes: &str) -> Result<(), InteropError> {
    interop::update_fields(
        &format!("afetqad_assignments/{assignment_id}"),
        serde_json::json!({ "callNotes": if notes.is_empty() { serde_json::Value::Null } else { serde_json::json!(notes) } }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    use stmary_core::timeutil::add_days;

    #[test]
    fn week_key_math_via_acts() {
        // The clone/reset week helpers consume the acts week math — sanity
        // check of the shared boundary (previous_week_key).
        assert_eq!(previous_week_key("2026-01-02"), "2025-12-26");
        assert_eq!(add_days("2026-01-02", -7).as_deref(), Some("2025-12-26"));
    }
}
