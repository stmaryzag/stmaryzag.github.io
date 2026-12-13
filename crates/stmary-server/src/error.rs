//! Arabic JSON error envelope `{success:false, error:"…"}` (plan §10.1) —
//! one type shared by every route failure path.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// A route error: status + Arabic message (§10.1 contract). `thiserror`
/// derives the `Display` used in error logs (never the message envelope).
#[derive(Debug, Clone, thiserror::Error)]
#[error("stmary-server error ({status}): {message}")]
pub struct ApiError {
    pub status: StatusCode,
    pub message: &'static str,
}

impl ApiError {
    /// No `Authorization: Bearer …` header at all.
    pub fn unauthorized_no_token() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: "غير مصرح: لا يوجد توكن للمصادقة.",
        }
    }

    /// Bearer token rejected by identitytoolkit (or lookup unusable).
    pub fn unauthorized_invalid() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: "غير مصرح: الجلسة غير صالحة أو منتهية — سجّل الدخول من جديد.",
        }
    }

    /// `ONESIGNAL_REST_API_KEY` unset — refuse to dispatch (live parity 503).
    pub fn misconfigured() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: "إعداد الخادم ناقص: متغيّر البيئة ONESIGNAL_REST_API_KEY غير مضبوط — اضبطه ثم أعد تشغيل الخادم.",
        }
    }

    /// Over the fixed-window per-IP push quota (20/دقيقة).
    pub fn rate_limited() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: "عدد كبير من طلبات الإشعارات من هذا الجهاز — حاول بعد دقيقة.",
        }
    }

    /// OneSignal upstream failing after retries (429/5xx) or unreachable.
    pub fn upstream() -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: "تعذر إرسال الإشعار عبر خدمة OneSignal — حاول مرة أخرى لاحقاً.",
        }
    }

    /// Body JSON unreadable (§10.1 parse failures degrade to Arabic 400).
    pub fn bad_request() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: "طلب غير صالح: تعذّر قراءة جسم الطلب.",
        }
    }

    /// Push body missing the required notification text.
    pub fn missing_content() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: "طلب غير صالح: نص الإشعار مطلوب.",
        }
    }

    /// Unknown API route (static SPA fallback excludes `/api`).
    pub fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: "المسار غير موجود.",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({ "success": false, "error": self.message });
        (self.status, Json(body)).into_response()
    }
}
