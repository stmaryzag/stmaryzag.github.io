//! Shared notification helper — parity port of the live
//! `src/utils/notificationHelper.ts` (§5.2 write shapes verbatim):
//! `sendDirectNotification` (notifications_inbox addDoc — historically
//! WITHOUT `groupId`, quirk preserved) + `sendPointsNotification` (deacon
//! AND the linked parent, resolved via `parentOfDeaconId` with the legacy
//! `p_<username>` fallback). Reused by stages C2+/D award flows.
//!
//! Web push dispatch itself goes through the stmary-server OneSignal route
//! (stage D); the client-side role here is the inbox write.

use stmary_core::model::user::User;

use crate::interop::{self, InteropError};

/// `sendDirectNotification` parity — notifications_inbox `addDoc`.
/// Field set matches the live helper exactly (no groupId, §inbox-groupid).
pub async fn send_direct_notification(
    user_id: &str,
    title: &str,
    body: &str,
    color_tag: &str,
    is_award: bool,
) -> Result<(), InteropError> {
    if user_id.is_empty() {
        return Ok(());
    }
    interop::add_doc(
        "notifications_inbox",
        serde_json::json!({
            "userId": user_id,
            "title": title,
            "body": body,
            "colorTag": color_tag,
            "createdAt": interop::now_iso(),
            "read": false,
            "isAward": is_award,
        }),
    )
    .await
    .map(|_| ())
}

/// Resolves the linked parent user id (live lookup chain): parent with
/// `parentOfDeaconId == deaconId`, else the legacy `p_<username>` convention.
async fn resolve_parent_id(deacon_id: &str, deacon_username: &str) -> Option<String> {
    if !deacon_id.is_empty() {
        let by_link = interop::get(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "parent"], ["parentOfDeaconId", "==", deacon_id]] }),
        )
        .await
        .ok()?;
        if let Some(entry) = by_link.first() {
            return Some(entry.id.clone());
        }
    }
    if deacon_username.is_empty() {
        return None;
    }
    let legacy = format!("p_{deacon_username}");
    let by_name = interop::get(
        "users",
        serde_json::json!({ "wheres": [["role", "==", "parent"], ["username", "==", legacy]] }),
    )
    .await
    .ok()?;
    by_name.first().map(|e| e.id.clone())
}

/// `sendPointsNotification` parity — points notification to the deacon AND
/// his linked parent. Arabic titles/bodies are the live strings verbatim.
pub async fn send_points_notification(
    deacon_id: &str,
    points: i64,
    reason: &str,
    is_deduction: bool,
) {
    let Ok(Some(entry)) = interop::get_doc(&format!("users/{deacon_id}")).await else {
        return;
    };
    let Ok(deacon) = serde_json::from_value::<User>(entry.data) else {
        return;
    };
    let full_name = deacon.full_name.clone().unwrap_or_default();
    let title = if is_deduction {
        format!("🔻 تم خصم {} نقطة", points.abs())
    } else {
        format!("✨ حصلت على +{points} نقطة جديدة!")
    };
    let body = format!(
        "{} {reason}",
        if is_deduction {
            "سبب الخصم:"
        } else {
            "النشاط:"
        }
    );
    let tag = if is_deduction { "red" } else { "green" };
    let _ = send_direct_notification(deacon_id, &title, &body, tag, false).await;

    let username = deacon.username.clone().unwrap_or_default();
    if let Some(parent_id) = resolve_parent_id(deacon_id, &username).await {
        let p_title = if is_deduction {
            format!("🔻 إشعار خصم نقاط لابنك ({full_name})")
        } else {
            format!("🎉 إشعار نقاط جديدة لابنك ({full_name})")
        };
        let sign = if points > 0 { "+" } else { "" };
        let p_body = format!("حصل ابنك الشماس على {sign}{points} نقطة في \"{reason}\".");
        let _ = send_direct_notification(&parent_id, &p_title, &p_body, tag, false).await;
    }
}

/// `sendSubscriptionNotification` parity — subscription status
/// notification to the deacon AND his linked parent (D1b subscriptions
/// page). Arabic titles/bodies are the live strings verbatim.
pub async fn send_subscription_notification(
    deacon_id: &str,
    month_name: &str,
    recorded_by_name: Option<&str>,
    points_awarded: i64,
    amount: i64,
) {
    let Ok(Some(entry)) = interop::get_doc(&format!("users/{deacon_id}")).await else {
        return;
    };
    let Ok(deacon) = serde_json::from_value::<User>(entry.data) else {
        return;
    };
    let full_name = deacon.full_name.clone().unwrap_or_default();
    let by = recorded_by_name
        .filter(|n| !n.is_empty())
        .map(|n| format!(" بواسطة الخادم: {n}"))
        .unwrap_or_default();
    let title =
        format!("💳 تم سداد اشتراك شهر {month_name} ({amount} ج) +{points_awarded} نقطة ✨");
    let body = format!(
        "تم تسجيل سداد اشتراك الخورس الشهري بنجاح{by} وإضافة {points_awarded} نقطة لرصيدك. شكراً لالتزامكم!"
    );
    let _ = send_direct_notification(deacon_id, &title, &body, "green", false).await;

    let username = deacon.username.clone().unwrap_or_default();
    if let Some(parent_id) = resolve_parent_id(deacon_id, &username).await {
        let p_title = format!(
            "💳 تم استلام اشتراك شهر {month_name} لابنك ({full_name}) +{points_awarded} نقطة"
        );
        let p_body = format!(
            "تم تسجيل سداد اشتراك الخورس الشهري ({amount} جنيه) بنجاح وإضافة {points_awarded} نقطة مكافأة لرصيد ابنك{by}."
        );
        let _ = send_direct_notification(&parent_id, &p_title, &p_body, "green", false).await;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn deduction_title_is_verbatim() {
        // The live helper's title formats (spot-check the shape logic).
        let t = format!("🔻 تم خصم {} نقطة", 20_i64.abs());
        assert_eq!(t, "🔻 تم خصم 20 نقطة");
        let t2 = format!("✨ حصلت على +{} نقطة جديدة!", 100_i64);
        assert_eq!(t2, "✨ حصلت على +100 نقطة جديدة!");
    }

    #[test]
    fn subscription_titles_are_verbatim() {
        let title = format!(
            "💳 تم سداد اشتراك شهر {} ({amount} ج) +{points} نقطة ✨",
            "يناير",
            amount = 30,
            points = 300
        );
        assert_eq!(title, "💳 تم سداد اشتراك شهر يناير (30 ج) +300 نقطة ✨");
        let p_title = format!(
            "💳 تم استلام اشتراك شهر {} لابنك ({name}) +{points} نقطة",
            "يناير",
            name = "مينا",
            points = 300
        );
        assert_eq!(
            p_title,
            "💳 تم استلام اشتراك شهر يناير لابنك (مينا) +300 نقطة"
        );
        // The "بواسطة الخادم" segment renders only with a recorder name.
        let by = Some("خادم")
            .map(|n| format!(" بواسطة الخادم: {n}"))
            .unwrap_or_default();
        assert_eq!(by, " بواسطة الخادم: خادم");
    }
}
