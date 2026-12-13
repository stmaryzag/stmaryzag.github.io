//! ManageSubscriptions actions — the §5.2 write-path semantics:
//! - toggle paid → subscription doc `${deaconId}_${monthKey}` (setDoc merge,
//!   `paid:true` + `paidAt` + `recordedBy`(uid) + `recordedByName`) + the
//!   deterministic points award `sub_points_${deaconId}_${monthKey}`
//!   (`sub_points_id`, group-scoped amount/points) + the deacon/parent
//!   subscription notification;
//! - toggle unpaid → `paid:false` + the pure points revert (doc deletion) +
//!   the legacy `sub_pt_`/`type:'subscription_reward'` cleanup;
//! - the group-scoped amount/points editor (writes the group `settings` +
//!   mirrors to `system_settings/general_config`).

use stmary_core::ids::subscription_points_id;
use stmary_core::model::group::{Group, GroupSettings};
use stmary_core::model::user::User;

use crate::interop::{self, InteropError};
use crate::pages::dashboard::notify::send_subscription_notification;

/// Defaults (system_settings / group preset).
pub(crate) const DEFAULT_AMOUNT: i64 = 30;
pub(crate) const DEFAULT_POINTS: i64 = 300;

/// Group-scoped amount + points (group settings → system settings → defaults).
pub(crate) fn scoped_amount_points(group: &Group, system_points: Option<i64>) -> (i64, i64) {
    let settings = group.settings.clone().unwrap_or_default();
    let amount = settings
        .monthly_subscription_amount
        .unwrap_or(DEFAULT_AMOUNT);
    let points = settings
        .subscription_points
        .or(system_points)
        .unwrap_or(DEFAULT_POINTS);
    (amount, points)
}

/// One toggle outcome for the Arabic toast.
pub(crate) enum ToggleOutcome {
    MarkedPaid,
    MarkedUnpaid,
    PointsRevertFailed,
}

/// Toggles a deacon's payment for `month_key` (group-scoped amount/points).
#[allow(clippy::too_many_arguments)] // one write path, live parameter set
pub(crate) async fn toggle_payment(
    deacon: &User,
    month_key: &str,
    year: i64,
    month: i64,
    amount: i64,
    points: i64,
    currently_paid: bool,
    recorder_id: &str,
    recorder_name: &str,
    group_id: &str,
) -> Result<ToggleOutcome, InteropError> {
    let deacon_id = deacon.id.clone().unwrap_or_default();
    let deacon_name = deacon
        .full_name
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| deacon.username.clone())
        .unwrap_or_else(|| "شماس".into());
    let sub_doc = format!("subscriptions/{}_{}", deacon_id, month_key);
    let points_doc_id = subscription_points_id(&deacon_id, month_key);
    let now = interop::now_iso();

    if currently_paid {
        // Mark unpaid (merge keeps history fields) + pure points revert.
        interop::set_doc(
            &sub_doc,
            serde_json::json!({
                "deaconId": deacon_id,
                "deaconName": deacon_name,
                "groupId": group_id,
                "monthKey": month_key,
                "year": year,
                "month": month,
                "amount": amount,
                "paid": false,
                "updatedAt": now,
                "recordedBy": recorder_id,
                "recordedByName": recorder_name,
            }),
            true,
        )
        .await?;
        let mut outcome = ToggleOutcome::MarkedUnpaid;
        if let Err(e) = interop::del_doc(&format!("points_log/{points_doc_id}")).await {
            leptos::logging::error!("تعذر حذف سجل النقاط: {e}");
            outcome = ToggleOutcome::PointsRevertFailed;
        }
        // Legacy cleanup: `sub_pt_`-era / `type:'subscription_reward'` docs of
        // this deacon+month (warn-only, never blocks the unmark flow).
        if let Ok(legacy) = interop::get(
            "points_log",
            serde_json::json!({ "wheres": [["deaconId", "==", deacon_id], ["type", "==", "subscription_reward"]] }),
        )
        .await
        {
            for doc in legacy {
                if doc.id == points_doc_id {
                    continue;
                }
                if doc.data.get("monthKey").and_then(|v| v.as_str()) == Some(month_key) {
                    let _ = interop::del_doc(&format!("points_log/{}", doc.id)).await;
                }
            }
        }
        Ok(outcome)
    } else {
        // Mark paid + award the deterministic subscription points +
        // notify the deacon and his linked parent.
        interop::set_doc(
            &sub_doc,
            serde_json::json!({
                "deaconId": deacon_id,
                "deaconName": deacon_name,
                "groupId": group_id,
                "monthKey": month_key,
                "year": year,
                "month": month,
                "amount": amount,
                "paid": true,
                "paidAt": now,
                "recordedBy": recorder_id,
                "recordedByName": recorder_name,
            }),
            true,
        )
        .await?;
        let month_name = month_label(month);
        interop::set_doc(
            &format!("points_log/{points_doc_id}"),
            serde_json::json!({
                "deaconId": deacon_id,
                "reason": format!("سداد اشتراك خورس الشمامسة الشهري ({month_name} {year})"),
                "points": points,
                "date": now,
                "addedBy": recorder_id,
                "monthKey": month_key,
                "groupId": group_id,
                "isSubscription": true,
            }),
            false,
        )
        .await?;
        send_subscription_notification(
            &deacon_id,
            &format!("{month_name} {year}"),
            Some(recorder_name),
            points,
            amount,
        )
        .await;
        Ok(ToggleOutcome::MarkedPaid)
    }
}

/// Arabic month label with the live numbering ("يناير (1)"; out-of-range
/// months fall back to the generic "شهر N" like the live `||` fallback).
pub(crate) fn month_label(month: i64) -> String {
    match stmary_core::timeutil::month_name_ar(month.unsigned_abs() as u32) {
        Some(name) => format!("{name} ({month})"),
        None => format!("شهر {month}"),
    }
}

/// Saves the group-scoped subscription points (settings + legacy mirror).
/// `updateDoc({'settings.subscriptionPoints': x})` semantics are achieved by
/// a read-merge-write of the whole `settings` map (field-path safe in both
/// the live and demo shims).
pub(crate) async fn save_points_setting(
    group: &Group,
    points: i64,
    updated_by: &str,
) -> Result<(), InteropError> {
    let gid = group.id.clone().unwrap_or_default();
    let current: GroupSettings = interop::get_doc(&format!("groups/{gid}"))
        .await
        .ok()
        .flatten()
        .and_then(|d| serde_json::from_value(d.data).ok())
        .or_else(|| group.settings.clone())
        .unwrap_or_default();
    let mut settings = current.clone();
    settings.subscription_points = Some(points);
    interop::set_doc(
        &format!("groups/{gid}"),
        serde_json::json!({
            "settings": serde_json::to_value(&settings).unwrap_or_default(),
        }),
        true,
    )
    .await?;
    // Legacy mirror (system_settings/general_config).
    interop::set_doc(
        "system_settings/general_config",
        serde_json::json!({
            "subscriptionPoints": points,
            "updatedAt": interop::now_iso(),
            "updatedBy": updated_by,
        }),
        true,
    )
    .await
}

/// The month CSV export (BOM + Arabic filename, column مسجل الدفع).
pub(crate) fn subscriptions_csv(
    deacons: &[User],
    paid_of: &dyn Fn(&str) -> Option<stmary_core::model::activity::Subscription>,
    amount: i64,
) -> String {
    let mut rows = vec![vec![
        "م".to_string(),
        "اسم الشماس".to_string(),
        "اسم الدخول".to_string(),
        "رقم الهاتف".to_string(),
        "هاتف الوالد".to_string(),
        "حالة اشتراك الشهر".to_string(),
        "المبلغ المسدد".to_string(),
        "تاريخ السداد".to_string(),
        "مسجل الدفع".to_string(),
    ]];
    for (i, d) in deacons.iter().enumerate() {
        let sub = paid_of(d.id.as_deref().unwrap_or_default());
        let is_paid = sub
            .as_ref()
            .map(|s| s.paid.unwrap_or(false))
            .unwrap_or(false);
        let status = if is_paid {
            format!("تم الدفع ({amount} ج)")
        } else {
            "غير مدفوع".into()
        };
        rows.push(vec![
            (i + 1).to_string(),
            d.full_name.clone().unwrap_or_default(),
            d.username.clone().unwrap_or_default(),
            d.own_phone.clone().unwrap_or_default(),
            d.parent_phone
                .clone()
                .or(d.dad_phone.clone())
                .unwrap_or_default(),
            status,
            if is_paid {
                amount.to_string()
            } else {
                "0".to_string()
            },
            sub.as_ref()
                .and_then(|s| s.paid_at.clone())
                .unwrap_or_else(|| "-".into()),
            sub.as_ref()
                .and_then(|s| s.recorded_by_name.clone())
                .unwrap_or_else(|| "-".to_string()),
        ]);
    }
    stmary_core::csv::to_csv_bom(&rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deacon(id: &str, name: &str) -> User {
        User {
            id: Some(id.into()),
            full_name: Some(name.into()),
            username: Some(id.into()),
            ..User::default()
        }
    }

    #[test]
    fn month_labels_live_shape() {
        assert_eq!(month_label(1), "يناير (1)");
        assert_eq!(month_label(12), "ديسمبر (12)");
        assert_eq!(month_label(0), "شهر 0");
        assert_eq!(month_label(13), "شهر 13");
    }

    #[test]
    fn scoped_amount_points_fallbacks() {
        let mut g = Group::default();
        assert_eq!(scoped_amount_points(&g, None), (30, 300));
        // System-settings fallback for points.
        assert_eq!(scoped_amount_points(&g, Some(450)), (30, 450));
        // Group settings win.
        g.settings = Some(GroupSettings {
            monthly_subscription_amount: Some(50),
            subscription_points: Some(400),
            ..GroupSettings::default()
        });
        assert_eq!(scoped_amount_points(&g, Some(450)), (50, 400));
    }

    #[test]
    fn csv_contains_recorder_column() {
        let deacons = vec![deacon("u1", "مينا")];
        let paid = |_id: &str| None;
        let csv = subscriptions_csv(&deacons, &paid, 30);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("مسجل الدفع"));
        // RFC-4180 export quotes only the cells that need it — a plain
        // Arabic name round-trips unquoted.
        assert!(csv.contains("مينا"));
        assert!(csv.contains("غير مدفوع"));
    }
}
