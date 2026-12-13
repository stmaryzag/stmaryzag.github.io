//! Afetqad reward + settings writes (split from `acts.rs`, plan §7
//! `/admin/afetqad`): the caller-reward award
//! (`afteqad_reward_{asgId}_{targetId}` + assignment bookkeeping) and revert
//! (points_log deletion + the five §5.1 field-nulls), home-visit logging
//! (doc + `users.lastHomeVisitDate`) and the per-khorus afteqad-points
//! settings write.

use stmary_core::ids::afteqad_reward_id;
use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::group::GroupSettings;
use stmary_core::model::user::User;
use stmary_core::timeutil::month_key_from_date;

use super::acts::caller_of;
use crate::interop::{self, InteropError};

/// Awards the caller reward for one assignment (manual trigger — same write
/// path as the attendance-time helper: points_log
/// `afteqad_reward_{asgId}_{targetId}` + the assignment bookkeeping).
#[allow(clippy::too_many_arguments)] // live parameter set, one write path
pub(crate) async fn award_call_points(
    assignment: &AfetqadAssignment,
    target_name: &str,
    call_points: i64,
    today: &str,
    added_by: &str,
    fallback_group_id: &str,
) -> Result<String, InteropError> {
    let asg_id = assignment.id.clone().unwrap_or_default();
    let target_id = assignment.target_id.clone().unwrap_or_default();
    let caller = caller_of(assignment);
    if asg_id.is_empty() || target_id.is_empty() || caller.is_empty() {
        return Err(InteropError::new(
            "afetqad/bad-assignment",
            "بيانات المهمة غير مكتملة",
        ));
    }
    // Caller's own group (leaderboard parity — live resolution chain).
    let caller_group = interop::get_doc(&format!("users/{caller}"))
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
    let reward_id = afteqad_reward_id(&asg_id, &target_id);
    let now = interop::now_iso();
    let month_key =
        month_key_from_date(today).unwrap_or_else(|| now.get(0..7).unwrap_or("1970-01").into());
    interop::set_doc(
        &format!("points_log/{reward_id}"),
        serde_json::json!({
            "deaconId": caller,
            "reason": format!("مكافأة نجح افتقاد الشماس ({target_name}) وحضوره القداس ✨"),
            "points": call_points,
            "date": now,
            "addedBy": if added_by.is_empty() { "system" } else { added_by },
            "monthKey": month_key,
            "source": "afteqad_reward",
            "afetqadAssignmentId": asg_id,
            "targetDeaconId": target_id,
            "attendanceDate": today,
            "groupId": caller_group,
        }),
        false,
    )
    .await?;
    interop::update_fields(
        &format!("afetqad_assignments/{asg_id}"),
        serde_json::json!({
            "pointsAwarded": true,
            "pointsAwardedAt": now,
            "pointsLogId": reward_id,
            "awardedPoints": call_points,
            "attendanceDate": today,
        }),
    )
    .await?;
    Ok(reward_id)
}

/// Reverts the caller reward: delete the stored points_log doc + null the five
/// §5.1 fields (`pointsAwarded:false` + 4 nulls).
pub(crate) async fn revert_call_points(assignment: &AfetqadAssignment) -> Result<(), InteropError> {
    let asg_id = assignment.id.clone().unwrap_or_default();
    if let Some(log_id) = assignment.points_log_id.clone() {
        let _ = interop::del_doc(&format!("points_log/{log_id}")).await;
    }
    interop::update_fields(
        &format!("afetqad_assignments/{asg_id}"),
        serde_json::json!({
            "pointsAwarded": false,
            "pointsAwardedAt": null,
            "pointsLogId": null,
            "awardedPoints": null,
            "attendanceDate": null,
        }),
    )
    .await
}

/// Logs a home visit: `home_visits` doc + the `users.lastHomeVisitDate`
/// write-back (stage-D3 spec).
pub(crate) async fn save_home_visit(
    deacon: &User,
    visit_date: &str,
    notes: &str,
    recorded_by: &str,
    gid: &str,
) -> Result<(), InteropError> {
    let deacon_id = deacon.id.clone().unwrap_or_default();
    let deacon_name = deacon.full_name.clone().unwrap_or_default();
    interop::add_doc(
        "home_visits",
        serde_json::json!({
            "deaconId": deacon_id,
            "deaconName": deacon_name,
            "visitDate": visit_date,
            "date": format!("{visit_date}T12:00:00Z"),
            "notes": notes,
            "visitorId": recorded_by,
            "recordedBy": recorded_by,
            "groupId": gid,
            "createdAt": interop::now_iso(),
        }),
    )
    .await?;
    // users.lastHomeVisitDate write-back.
    interop::update_fields(
        &format!("users/{deacon_id}"),
        serde_json::json!({ "lastHomeVisitDate": visit_date }),
    )
    .await
}

/// Saves the per-khorus afteqad call points (settings read-merge-write + the
/// legacy `system_settings` mirror — the subscriptions editor pattern).
pub(crate) async fn save_afteqad_points(
    gid: &str,
    points: i64,
    updated_by: &str,
) -> Result<(), InteropError> {
    let current: GroupSettings = interop::get_doc(&format!("groups/{gid}"))
        .await
        .ok()
        .flatten()
        .and_then(|d| serde_json::from_value(d.data).ok())
        .unwrap_or_default();
    let mut settings = current;
    settings.afteqad_call_points = Some(points);
    interop::set_doc(
        &format!("groups/{gid}"),
        serde_json::json!({ "settings": serde_json::to_value(&settings).unwrap_or_default() }),
        true,
    )
    .await?;
    interop::set_doc(
        "system_settings/general_config",
        serde_json::json!({
            "afteqadCallPoints": points,
            "updatedAt": interop::now_iso(),
            "updatedBy": updated_by,
        }),
        true,
    )
    .await
}
