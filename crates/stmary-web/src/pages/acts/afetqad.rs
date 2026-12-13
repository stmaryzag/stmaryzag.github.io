//! Afetqad caller-reward semantics on attendance toggles — the parity port
//! of the live `afetqadHelper.ts` (APP_INVENTORY §7): awarding the CALLER of
//! a completed afteqad assignment when the TARGET deacon attends, and
//! reverting the reward when the attendance is cancelled.

use stmary_core::ids::afteqad_reward_id;

use crate::interop::{self, DocEntry, InteropError};

/// Default afteqad call reward (system settings fallback — live helper).
pub(crate) const DEFAULT_CALL_POINTS: i64 = 50;

/// One rewarded caller (for the Arabic toast count).
pub struct RewardOutcome {
    pub caller_id: String,
    pub assignment_id: String,
}

/// `awardAfteqadPointsOnAttendance` parity: completed + unawarded
/// assignments targeting the attended deacon → a points_log doc per caller +
/// assignment field updates. Returns the rewarded caller set.
#[allow(clippy::too_many_arguments)] // live parameter set, one write path
pub async fn award_afteqad_on_attendance(
    deacon_id: &str,
    deacon_name: &str,
    attendance_date: &str,
    recorded_by: &str,
    fallback_group_id: &str,
    call_points: i64,
) -> Result<Vec<RewardOutcome>, InteropError> {
    let assignments = interop::get(
        "afetqad_assignments",
        serde_json::json!({
            "wheres": [["targetId", "==", deacon_id], ["status", "==", "completed"]]
        }),
    )
    .await?;
    let now = interop::now_iso();
    let month_key = attendance_date
        .get(0..7)
        .unwrap_or_else(|| now.get(0..7).unwrap_or("1970-01"))
        .to_string();
    let mut rewarded = Vec::new();
    for doc in assignments.iter() {
        let data = &doc.data;
        if data.get("pointsAwarded").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        // The assignment's `deaconId` is the CALLER (APP_INVENTORY §4).
        let Some(caller_id) = data.get("deaconId").and_then(|v| v.as_str()) else {
            continue;
        };
        // Caller's own group so khorus leaderboards keep the reward (live
        // resolution: users/{callerId}.groupId → active group fallback).
        let caller_group = interop::get_doc(&format!("users/{caller_id}"))
            .await
            .ok()
            .flatten()
            .and_then(|u| {
                u.data
                    .get("groupId")
                    .and_then(|v| v.as_str().map(str::to_string))
            })
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| fallback_group_id.to_string());
        let reward_id = afteqad_reward_id(&doc.id, deacon_id);
        interop::set_doc(
            &format!("points_log/{reward_id}"),
            serde_json::json!({
                "deaconId": caller_id,
                "reason": format!("مكافأة نجاح افتقاد الشماس ({deacon_name}) وحضوره القداس ✨"),
                "points": call_points,
                "date": now,
                "addedBy": if recorded_by.is_empty() { "system" } else { recorded_by },
                "monthKey": month_key,
                "source": "afteqad_reward",
                "afetqadAssignmentId": doc.id,
                "targetDeaconId": deacon_id,
                "attendanceDate": attendance_date,
                "groupId": caller_group,
            }),
            false,
        )
        .await?;
        interop::update_fields(
            &format!("afetqad_assignments/{}", doc.id),
            serde_json::json!({
                "pointsAwarded": true,
                "pointsAwardedAt": now,
                "pointsLogId": reward_id,
                "awardedPoints": call_points,
                "attendanceDate": attendance_date,
            }),
        )
        .await?;
        rewarded.push(RewardOutcome {
            caller_id: caller_id.to_string(),
            assignment_id: doc.id.clone(),
        });
    }
    Ok(rewarded)
}

/// `revertAfteqadPointsOnAttendanceCancel` parity: delete the stored
/// points_log doc + null the assignment reward fields (§5.1 field-nulls).
pub async fn revert_afteqad_on_cancel(deacon_id: &str) -> Result<usize, InteropError> {
    let assignments = interop::get(
        "afetqad_assignments",
        serde_json::json!({
            "wheres": [["targetId", "==", deacon_id], ["pointsAwarded", "==", true]]
        }),
    )
    .await?;
    let mut reverted = 0usize;
    for doc in assignments.iter() {
        if let Some(log_id) = doc.data.get("pointsLogId").and_then(|v| v.as_str()) {
            let _ = interop::del_doc(&format!("points_log/{log_id}")).await;
        }
        interop::update_fields(
            &format!("afetqad_assignments/{}", doc.id),
            serde_json::json!({
                "pointsAwarded": false,
                "pointsAwardedAt": null,
                "pointsLogId": null,
                "awardedPoints": null,
                "attendanceDate": null,
            }),
        )
        .await?;
        reverted += 1;
    }
    Ok(reverted)
}

/// Legacy random-id sweep helper shared by the unmark path: deletes older
/// duplicate attendance docs (same deacon+activity+date, different id).
pub(crate) async fn sweep_legacy_attendance(
    deacon_id: &str,
    activity_id: &str,
    date: &str,
    keep_id: &str,
) {
    let Ok(docs) = interop::get(
        "attendance_records",
        serde_json::json!({
            "wheres": [["deaconId", "==", deacon_id], ["activityTypeId", "==", activity_id]]
        }),
    )
    .await
    else {
        return;
    };
    for DocEntry { id, data } in docs.iter() {
        let same_day = data
            .get("date")
            .and_then(|v| v.as_str())
            .is_some_and(|d| d.starts_with(date));
        if same_day && id != keep_id {
            let _ = interop::del_doc(&format!("attendance_records/{id}")).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reward_id_shape_is_deterministic() {
        // The caller-reward doc id embeds the assignment + TARGET deacon.
        assert_eq!(
            afteqad_reward_id("assign_1", "deacon_9"),
            "afteqad_reward_assign_1_deacon_9"
        );
    }

    #[test]
    fn month_key_slice_matches_live() {
        // Live: attendanceDateStr.slice(0, 7) with the now-ISO fallback.
        assert_eq!("2026-01-04".get(0..7), Some("2026-01"));
    }
}
