//! ManageRequests actions — the §5.2 write-path semantics:
//! - signup approve: sanitized-ASCII username (else `deacon`+phone-suffix),
//!   6-digit temp password, secondary-app Auth + Firestore user doc, then
//!   the verbatim write-back `{status, approvedUserId, reviewedAt,
//!   reviewedBy, groupId}`;
//! - activity approve: write-back only (the requester is an existing deacon);
//! - reject: `{status, reviewNotes, reviewedAt, reviewedBy, groupId}` +
//!   optional `wa.me` deep-link message.

use stmary_core::model::request::RegistrationRequest;

use crate::interop::{self, InteropError};
use crate::pages::admin::open_whatsapp;

/// Live `sanitizeUsername`: ASCII of the name, else `deacon`+last-6 phone
/// digits, else `deacon`+now%1e6.
pub(crate) fn sanitize_username(full_name: &str, phone: &str) -> String {
    sanitize_username_at(full_name, phone, crate::platform::now_epoch_ms_i64())
}

/// [`sanitize_username`] with an injected clock (host-testable — the
/// `js_sys::Date::now()` fallback branch would panic off-wasm).
pub(crate) fn sanitize_username_at(full_name: &str, phone: &str, now_ms: i64) -> String {
    let base = full_name.trim();
    if !base.is_empty() {
        let ascii: String = base
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        if !ascii.is_empty() {
            return ascii;
        }
    }
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let tail: String = digits
            .chars()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return format!("deacon{tail}");
    }
    format!("deacon{}", now_ms.rem_euclid(1_000_000))
}

/// 6-digit temp password (easy to communicate over WhatsApp).
pub(crate) fn temp_password() -> String {
    stmary_core::passwords::random_password_6_digit(
        (js_sys::Math::random() * f64::from(u32::MAX)) as u64,
    )
}

/// Approve a JOIN (signup) request: provision the account then write back.
/// Returns the provisioned credentials for the banner.
pub(crate) async fn approve_signup(
    req: &RegistrationRequest,
    reviewer_id: &str,
    group_id: &str,
) -> Result<(String, String), InteropError> {
    let username = sanitize_username(
        req.full_name.as_deref().unwrap_or_default(),
        req.phone.as_deref().unwrap_or_default(),
    );
    let password = temp_password();
    let email = format!("{username}@deacons-app.local");
    let ident = interop::sign_up_secondary(&email, &password).await?;
    interop::set_doc(
        &format!("users/{}", ident.uid),
        serde_json::json!({
            "username": username,
            "role": "deacon",
            "fullName": req.full_name.clone().unwrap_or_default().trim(),
            "ownPhone": req.phone.clone().unwrap_or_default(),
            "parentPhone": req.phone.clone().unwrap_or_default(),
            "birthDate": req.birth_date.clone().unwrap_or_default(),
            "grade": req.grade.clone().unwrap_or_default(),
            "address": req.area.clone().unwrap_or_default(),
            "createdAt": interop::now_iso(),
            "photoUrl": "",
            "tempPassword": password,
            "groupId": group_id,
        }),
        false,
    )
    .await?;
    write_back(
        req,
        reviewer_id,
        group_id,
        "approved",
        &serde_json::json!({
            "approvedUserId": ident.uid,
        }),
    )
    .await?;
    Ok((username, password))
}

/// Approve an ACTIVITY request: write-back only (the deacon exists).
pub(crate) async fn approve_activity(
    req: &RegistrationRequest,
    reviewer_id: &str,
    group_id: &str,
) -> Result<(), InteropError> {
    write_back(
        req,
        reviewer_id,
        group_id,
        "approved",
        &serde_json::json!({}),
    )
    .await
}

/// Reject a request (either shape) with the optional reason.
pub(crate) async fn reject_request(
    req: &RegistrationRequest,
    reviewer_id: &str,
    group_id: &str,
    reason: &str,
) -> Result<(), InteropError> {
    write_back(
        req,
        reviewer_id,
        group_id,
        "rejected",
        &serde_json::json!({ "reviewNotes": reason }),
    )
    .await
}

/// The shared write-back (status + reviewedAt/By + groupId + extras).
async fn write_back(
    req: &RegistrationRequest,
    reviewer_id: &str,
    group_id: &str,
    status: &str,
    extra: &serde_json::Value,
) -> Result<(), InteropError> {
    let mut fields = serde_json::json!({
        "status": status,
        "reviewedBy": reviewer_id,
        "reviewedAt": interop::now_iso(),
        "groupId": group_id,
    });
    if let (Some(dst), Some(src)) = (fields.as_object_mut(), extra.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    interop::update_fields(
        &format!(
            "registration_requests/{}",
            req.id.clone().unwrap_or_default()
        ),
        fields,
    )
    .await
}

/// The rejection WhatsApp message (live wording verbatim, reason-aware).
pub(crate) fn reject_message(full_name: &str, khorus_name: &str, reason: &str) -> String {
    if reason.trim().is_empty() {
        format!(
            "عزيزي {full_name}،\nنشكر اهتمامك بالانضمام إلى {khorus_name}. تمت مراجعة طلبك ولسوء الحظ لم يُقبل هذه المرة. نتمنى لك كل التوفيق."
        )
    } else {
        format!(
            "عزيزي {full_name}،\nنشكر اهتمامك بالانضمام إلى {khorus_name}. تمت مراجعة طلبك ولسوء الحظ لم يُقبل هذه المرة.\nالسبب: {reason}\nنتمنى لك كل التوفيق."
        )
    }
}

/// The credentials WhatsApp message after a signup approval.
pub(crate) fn credentials_message(username: &str, password: &str, khorus_name: &str) -> String {
    format!("أهلاً بك في خورس {khorus_name} 🕊️\nاسم الدخول: {username}\nكلمة المرور: {password}")
}

/// Opens the rejection WhatsApp deep-link (no-op when there's no phone).
pub(crate) fn send_reject_whatsapp(phone: &str, msg: &str) {
    open_whatsapp(phone, msg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_username_ascii_first() {
        assert_eq!(sanitize_username("mina youssef", ""), "minayoussef");
        assert_eq!(sanitize_username("  Peter ", "x"), "peter");
    }

    #[test]
    fn sanitize_username_phone_suffix_fallback() {
        // Injected clock — the timestamp fallback branch is host-testable.
        assert_eq!(
            sanitize_username_at("مينا يوسف", "0100-123456", 1_767_225_600_000),
            "deacon123456"
        );
        assert_eq!(
            sanitize_username_at("", "0123456789", 1_767_225_600_000),
            "deacon456789"
        );
        // Arabic-only name with no phone → deacon + last-6 of the epoch ms.
        assert_eq!(
            sanitize_username_at("مينا", "", 1_767_225_600_123),
            "deacon600123"
        );
    }

    #[test]
    fn reject_message_reason_branches() {
        let with = reject_message("مينا", "الخورس الأول", "العمر");
        assert!(with.contains("السبب: العمر"));
        let without = reject_message("مينا", "الخورس الأول", "");
        assert!(!without.contains("السبب"));
        assert!(without.contains("نتمنى لك كل التوفيق"));
    }

    #[test]
    fn credentials_message_shape() {
        let msg = credentials_message("minayoussef", "123456", "الحادي عشر");
        assert!(msg.contains("اسم الدخول: minayoussef"));
        assert!(msg.contains("كلمة المرور: 123456"));
    }
}
