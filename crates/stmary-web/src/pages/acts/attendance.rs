//! The ONE attendance write path (plan §5.2, APP_INVENTORY §7) — used by the
//! AssistantDashboard, the ChorusAdminDashboard and `/admin/attendance`.
//!
//! Toggle ON writes the deterministic `attendance_records` doc
//! (`${deaconId}_${activityTypeId}_${date}`) + the `att_pt_…` points_log doc
//! (activity defaultPoints) + awards the afteqad caller reward (50 pts,
//! once — revertable). Toggle OFF deletes both deterministic docs + reverts
//! the afteqad reward + sweeps legacy random-id duplicates. Compensating
//! negative entries are NEVER written (§5.2).

use stmary_core::ids::{attendance_points_id, attendance_record_id};

use super::afetqad::{award_afteqad_on_attendance, sweep_legacy_attendance, DEFAULT_CALL_POINTS};
use crate::interop::{self, InteropError};

/// Everything the write path needs about one toggle.
#[derive(Clone)]
pub struct AttendanceCtx {
    pub deacon_id: String,
    pub deacon_name: String,
    pub activity_id: String,
    pub activity_name: String,
    pub default_points: i64,
    /// "YYYY-MM-DD".
    pub date: String,
    pub recorded_by: String,
    pub recorded_by_name: String,
    pub group_id: String,
    /// Afteqad reward points (group/system settings → 50 default).
    pub call_points: i64,
}

impl AttendanceCtx {
    pub fn call_points_or_default(&self) -> i64 {
        if self.call_points > 0 {
            self.call_points
        } else {
            DEFAULT_CALL_POINTS
        }
    }
}

/// `YYYY-MM-DDTHH:mm:ssZ` — the live `recordDate` construction (local clock,
/// literal `Z` suffix).
pub(crate) fn record_date_time(date: &str) -> String {
    let d = js_sys::Date::new_0();
    format!(
        "{date}T{:02}:{:02}:{:02}Z",
        d.get_hours(),
        d.get_minutes(),
        d.get_seconds()
    )
}

fn month_key(date: &str) -> String {
    date.get(0..7).unwrap_or("1970-01").to_string()
}

/// Mark one deacon present (single or bulk reason string). Returns the
/// number of afteqad callers rewarded by this attendance.
pub async fn mark_attendance(ctx: &AttendanceCtx, bulk: bool) -> Result<usize, InteropError> {
    let record_date = record_date_time(&ctx.date);
    let mkey = month_key(&ctx.date);
    let now = interop::now_iso();
    interop::set_doc(
        &format!(
            "attendance_records/{}",
            attendance_record_id(&ctx.deacon_id, &ctx.activity_id, &ctx.date)
        ),
        serde_json::json!({
            "deaconId": ctx.deacon_id,
            "deaconName": ctx.deacon_name,
            "activityTypeId": ctx.activity_id,
            "activityName": ctx.activity_name,
            "date": record_date,
            "monthKey": mkey,
            "status": "confirmed",
            "recordedBy": ctx.recorded_by,
            "recordedByName": if ctx.recorded_by_name.is_empty() { "الخادم" } else { &ctx.recorded_by_name },
            "timestamp": now,
            "groupId": ctx.group_id,
        }),
        false,
    )
    .await?;
    let reason = if bulk {
        format!("حضور جماعي: {}", ctx.activity_name)
    } else {
        format!("حضور: {}", ctx.activity_name)
    };
    interop::set_doc(
        &format!(
            "points_log/{}",
            attendance_points_id(&ctx.deacon_id, &ctx.activity_id, &ctx.date)
        ),
        serde_json::json!({
            "deaconId": ctx.deacon_id,
            "activityTypeId": ctx.activity_id,
            "reason": reason,
            "points": ctx.default_points,
            "date": record_date,
            "addedBy": ctx.recorded_by,
            "monthKey": mkey,
            "groupId": ctx.group_id,
        }),
        false,
    )
    .await?;
    let rewarded = award_afteqad_on_attendance(
        &ctx.deacon_id,
        &ctx.deacon_name,
        &ctx.date,
        &ctx.recorded_by,
        &ctx.group_id,
        ctx.call_points_or_default(),
    )
    .await
    .unwrap_or_default();
    Ok(rewarded.len())
}

/// Unmark one deacon (delete the deterministic docs + afteqad revert +
/// legacy duplicate sweeps). Errors propagate to the caller's toast.
pub async fn unmark_attendance(ctx: &AttendanceCtx) -> Result<(), InteropError> {
    let record_id = attendance_record_id(&ctx.deacon_id, &ctx.activity_id, &ctx.date);
    let points_id = attendance_points_id(&ctx.deacon_id, &ctx.activity_id, &ctx.date);
    interop::del_doc(&format!("attendance_records/{record_id}")).await?;
    interop::del_doc(&format!("points_log/{points_id}")).await?;
    let _ = super::afetqad::revert_afteqad_on_cancel(&ctx.deacon_id).await;
    sweep_legacy_attendance(&ctx.deacon_id, &ctx.activity_id, &ctx.date, &record_id).await;
    sweep_legacy_points(ctx, &points_id).await;
    Ok(())
}

/// Legacy random-id points sweep: deacon's points_log docs matching the
/// activity (activityTypeId or reason-name) + date, other than the
/// deterministic id (live FastAttendance fallback loop).
async fn sweep_legacy_points(ctx: &AttendanceCtx, keep_id: &str) {
    let Ok(docs) = interop::get(
        "points_log",
        serde_json::json!({ "wheres": [["deaconId", "==", ctx.deacon_id]] }),
    )
    .await
    else {
        return;
    };
    for doc in docs.iter() {
        if doc.id == keep_id {
            continue;
        }
        let activity_match = doc.data.get("activityTypeId").and_then(|v| v.as_str())
            == Some(ctx.activity_id.as_str())
            || doc
                .data
                .get("reason")
                .and_then(|v| v.as_str())
                .is_some_and(|r| !ctx.activity_name.is_empty() && r.contains(&ctx.activity_name));
        let date_match = doc
            .data
            .get("date")
            .and_then(|v| v.as_str())
            .is_some_and(|d| d.starts_with(&ctx.date));
        if activity_match && date_match {
            let _ = interop::del_doc(&format!("points_log/{}", doc.id)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> AttendanceCtx {
        AttendanceCtx {
            deacon_id: "u1".into(),
            deacon_name: "مينا".into(),
            activity_id: "act1".into(),
            activity_name: "قداس الأحد".into(),
            default_points: 100,
            date: "2026-01-04".into(),
            recorded_by: "staff".into(),
            recorded_by_name: "خادم".into(),
            group_id: "chorus_11".into(),
            call_points: 0,
        }
    }

    // `record_date_time` reads the JS local clock — wasm-only test
    // (js_sys::Date panics off-wasm; the deterministic id math is pure).
    #[cfg(target_family = "wasm")]
    #[test]
    fn record_date_time_shape() {
        // Local clock HH:mm:ss between the date and the literal Z.
        let r = record_date_time("2026-01-04");
        assert_eq!(&r[0..10], "2026-01-04");
        assert_eq!(&r[10..11], "T");
        assert_eq!(&r[13..14], ":");
        assert!(r.ends_with('Z'));
        assert_eq!(r.len(), 19);
    }

    #[test]
    fn deterministic_ids_are_the_live_convention() {
        let c = ctx();
        assert_eq!(
            attendance_record_id(&c.deacon_id, &c.activity_id, &c.date),
            "u1_act1_2026-01-04"
        );
        assert_eq!(
            attendance_points_id(&c.deacon_id, &c.activity_id, &c.date),
            "att_pt_u1_act1_2026-01-04"
        );
    }

    #[test]
    fn call_points_falls_back_to_default() {
        assert_eq!(ctx().call_points_or_default(), 50);
        let mut c = ctx();
        c.call_points = 75;
        assert_eq!(c.call_points_or_default(), 75);
    }

    #[test]
    fn month_key_slices_date() {
        assert_eq!(month_key("2026-01-04"), "2026-01");
    }
}
