//! One requests-page card — unified rendering of BOTH live shapes
//! (APP_INVENTORY §13): activity requests (deacon + activity + date) and
//! join requests (fullName + phone + grade + birthDate + area), with the
//! status badge, relative age, contact chips, notes/reason blocks and the
//! pending approve/reject actions.

use leptos::prelude::*;

use stmary_core::model::request::{RegistrationRequest, RequestKind};
use stmary_core::timeutil::relative_time_ar;

use crate::ui::icon::{Icon, IconName};

use super::super::open_whatsapp;
use super::RequestUi;

/// Arabic status badge (label + class).
pub(super) fn status_badge(status: &str) -> (&'static str, &'static str) {
    match status {
        "approved" => ("تمت الموافقة", "req-chip approved"),
        "rejected" => ("مرفوض", "req-chip rejected"),
        _ => ("قيد المراجعة", "req-chip pending"),
    }
}

/// Age of the request (Arabic, live `formatRequestAge` wording).
pub(super) fn request_age(created_at: Option<&str>, now_ms: i64) -> String {
    created_at
        .and_then(iso_to_epoch_ms)
        .map(|then| {
            if then <= 0 {
                String::new()
            } else {
                relative_time_ar(now_ms - then, "")
            }
        })
        .unwrap_or_default()
}

/// ISO string → epoch ms — pure civil-calendar math (tz-free UTC read of
/// "YYYY-MM-DD[THH:mm[:ss]][Z]") via `core::timeutil`, replacing the
/// `js_sys::Date` parse (which aborts host tests off-wasm).
fn iso_to_epoch_ms(iso: &str) -> Option<i64> {
    let s = iso.trim();
    let date = s.get(0..10)?;
    let days = stmary_core::timeutil::parse_date_days(date)?;
    let ms = days * 86_400_000;
    // Optional time-of-day HH:mm[:ss] (local-clock dates without a zone
    // still parse like JS `new Date` — close enough for relative ages).
    let time: Option<&str> = if s.len() >= 16 {
        s.get(11..19).or_else(|| s.get(11..16))
    } else {
        None
    };
    let (h, m, sec) = match time {
        Some(t) => {
            let h: i64 = t.get(0..2)?.parse().ok()?;
            let m: i64 = t.get(3..5)?.parse().ok()?;
            let sec: i64 = if t.len() == 8 {
                t.get(6..8)?.parse().ok()?
            } else {
                0
            };
            (h, m, sec)
        }
        None => (0, 0, 0),
    };
    if !(0..24).contains(&h) || !(0..60).contains(&m) || !(0..60).contains(&sec) {
        return None;
    }
    Some(ms + h * 3_600_000 + m * 60_000 + sec * 1000)
}

/// The display name of either shape.
fn display_name(req: &RegistrationRequest) -> String {
    match req.kind() {
        RequestKind::Activity => req.deacon_name.clone().unwrap_or_default(),
        RequestKind::Signup => req.full_name.clone().unwrap_or_default(),
    }
}

/// The request phone (join shape only).
pub(super) fn phone_of(req: &RegistrationRequest) -> Option<String> {
    req.phone.clone().filter(|p| !p.trim().is_empty())
}

#[component]
pub(super) fn RequestCard(req: RegistrationRequest, ui: RequestUi, now_ms: i64) -> impl IntoView {
    let id = req.id.clone().unwrap_or_default();
    let status = req.status.clone().unwrap_or_else(|| "pending".into());
    let (badge_label, badge_cls) = status_badge(&status);
    let pending = status == "pending";
    let age = request_age(req.created_at.as_deref(), now_ms);
    let name = display_name(&req);
    let initial = name.chars().next().unwrap_or('؟');
    let phone = phone_of(&req);
    // Static per-card values (the reactive kind/fields never change for a doc).
    let is_activity = req.kind() == RequestKind::Activity;
    let activity_name = req.activity_name.clone().unwrap_or_default();
    let date_v = req.date.clone().unwrap_or_else(|| "—".into());
    let grade = req.grade.clone().filter(|g| !g.is_empty());
    let birth = req.birth_date.clone().filter(|b| !b.is_empty());
    let area = req.area.clone().filter(|a| !a.is_empty());
    let notes = req.notes.clone().filter(|n| !n.is_empty());
    let review_notes = req.review_notes.clone().unwrap_or_default();

    let approve = {
        let req = req.clone();
        let ui = ui.clone();
        let name = name.clone();
        let id = id.clone();
        move |_: leptos::ev::MouseEvent| {
            let req = req.clone();
            let name = name.clone();
            let ui = ui.clone();
            let id = id.clone();
            leptos::task::spawn_local(async move {
                ui.processing.push(&id);
                match req.kind() {
                    RequestKind::Signup => {
                        match super::acts::approve_signup(&req, &ui.reviewer_id, &ui.group_id).await
                        {
                            Ok((username, password)) => {
                                ui.creds.set(Some((
                                    username.clone(),
                                    password.clone(),
                                    phone_of(&req).unwrap_or_default(),
                                )));
                                ui.banner.set(Some(format!(
                                    "✅ تمت الموافقة على \"{name}\" — اسم المستخدم: {username} | كلمة المرور: {password}"
                                )));
                                ui.toasts.success(format!(
                                    "تمت الموافقة على \"{name}\" — اسم المستخدم: {username} | كلمة المرور: {password}"
                                ));
                                let banner = ui.banner;
                                let creds = ui.creds;
                                gloo_timers::callback::Timeout::new(10_000, move || {
                                    banner.set(None);
                                    creds.set(None);
                                })
                                .forget();
                            }
                            Err(e) => ui.toasts.error(e.arabic()),
                        }
                    }
                    RequestKind::Activity => {
                        match super::acts::approve_activity(&req, &ui.reviewer_id, &ui.group_id)
                            .await
                        {
                            Ok(()) => ui.toasts.success(format!(
                                "تمت الموافقة على طلب \"{}\" للشماس {}",
                                req.activity_name.clone().unwrap_or_default(),
                                name
                            )),
                            Err(e) => ui.toasts.error(e.arabic()),
                        }
                    }
                }
                ui.processing.remove(&id);
            });
        }
    };

    let reject = {
        let req = req.clone();
        let ui = ui.clone();
        move |_: leptos::ev::MouseEvent| {
            ui.reject_target.set(Some(req.clone()));
            ui.reject_reason.set(String::new());
            ui.reject_whatsapp.set(phone_of(&req).is_some());
            ui.reject_bulk.set(false);
            ui.reject_open.set(true);
        }
    };

    let toggle = {
        let ui = ui.clone();
        let id = id.clone();
        move |_: leptos::ev::MouseEvent| ui.selected.toggle(&id)
    };

    let selected_set = ui.selected;
    let processing_set = ui.processing;
    // Fresh clones for the reactive/owning closures below (the outer `id`
    // stays borrowable for the static title/disabled checks).
    let id_sel = id.clone();
    let id_disp = id.clone();
    view! {
        <div class="dd-card reveal req-card">
            <div class="req-card-head">
                <button type="button" class="req-check" aria-label="تحديد الطلب"
                    title=if selected_set.contains(&id_disp) { "إلغاء التحديد" } else { "تحديد" }
                    on:click=toggle>
                    {move || if selected_set.contains(&id_sel) {
                        view! { <Icon name=IconName::Check size=16/> }.into_any()
                    } else {
                        view! { <span class="req-check-empty"/> }.into_any()
                    }}
                </button>
                <span class="req-avatar">{initial}</span>
                <span class="req-title">
                    <span class="req-name">{name.clone()}
                        {move || {
                            is_activity.then(|| view! {
                                <span class="req-activity">
                                    {activity_name.clone()}
                                </span>
                            }.into_any())
                        }}
                    </span>
                    <span class="req-meta">
                        <span class=badge_cls>{badge_label}</span>
                        {(!age.is_empty()).then(|| view! { <span class="req-age">{format!("⏳ {age}")}</span> })}
                    </span>
                </span>
                {pending.then(|| view! {
                    <span class="req-actions">
                        <button type="button" class="btn btn-danger"
                            disabled=processing_set.contains(&id) on:click=reject>
                            <Icon name=IconName::X size=14/>"رفض"
                        </button>
                        <button type="button" class="btn btn-primary"
                            disabled=processing_set.contains(&id) on:click=approve>
                            <Icon name=IconName::Check size=14/>"موافقة"
                        </button>
                    </span>
                })}
            </div>
            <div class="req-detail">
                {move || {
                    if is_activity {
                        view! {
                            <span class="req-detail-row">
                                <Icon name=IconName::CalendarCheck size=14/>
                                {date_v.clone()}
                            </span>
                        }.into_any()
                    } else {
                        view! {
                            <span class="req-detail-chips">
                                {grade.clone().map(|g| view! {
                                    <span class="req-detail-row"><Icon name=IconName::BookOpen size=14/>{g}</span>
                                })}
                                {birth.clone().map(|b| view! {
                                    <span class="req-detail-row ltr-token" dir="ltr">
                                        <Icon name=IconName::Cake size=14/>{b}
                                    </span>
                                })}
                                {area.clone().map(|a| view! {
                                    <span class="req-detail-row"><Icon name=IconName::MapPin size=14/>{a}</span>
                                })}
                            </span>
                        }.into_any()
                    }
                }}
                {phone.clone().map(|p| {
                    // Display copy + a separate owned copy for the WhatsApp
                    // button handler (the text interpolation moves the value).
                    let p_disp = p.clone();
                    view! {
                        <span class="req-detail-row ltr-token" dir="ltr">
                            <Icon name=IconName::Phone size=14/>{p_disp}
                            {pending.then(move || view! {
                                <button type="button" class="req-wa" title="واتساب"
                                    on:click=move |_: leptos::ev::MouseEvent| open_whatsapp(&p, "")>
                                    <Icon name=IconName::Send size=14/>
                                </button>
                            })}
                        </span>
                    }
                })}
            </div>
            {notes.map(|n| view! {
                <p class="req-notes"><Icon name=IconName::Clipboard size=14/><span>{n}</span></p>
            })}
            {(status == "rejected").then(|| view! {
                <p class="req-reason">
                    "سبب الرفض: "
                    {review_notes.clone()}
                </p>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_badges() {
        assert_eq!(status_badge("pending").0, "قيد المراجعة");
        assert_eq!(status_badge("approved").0, "تمت الموافقة");
        assert_eq!(status_badge("rejected").0, "مرفوض");
        assert_eq!(status_badge("").0, "قيد المراجعة");
    }

    #[test]
    fn age_handles_junk_and_none() {
        let now = 1_767_225_600_000i64; // 2026-01-01
        assert_eq!(request_age(None, now), "");
        // Unparseable → None → empty string.
        assert_eq!(request_age(Some("junk"), now), "");
        // A real ISO timestamp yields an Arabic relative label.
        let age = request_age(Some("2026-01-01T00:00:00Z"), now + 3_600_000);
        assert!(age.contains("ساعة"));
        // Time-of-day is honored (minutes granularity): created 00:05, read
        // at 00:10 → 5 minutes elapsed. (The original draft read at `now`
        // — i.e. BEFORE the stamp — and a follow-up at 00:05, both wrong.)
        let mins = request_age(Some("2026-01-01T00:05:00Z"), now + 10 * 60_000);
        assert!(mins.contains("5 دقيقة"));
        // Date-only stamp → day granularity.
        let day = request_age(Some("2026-01-01"), now + 2 * 86_400_000);
        assert!(day.contains("يوم"));
        // Future/negative stays "الآن" (JS Math.floor parity).
        assert_eq!(request_age(Some("2026-01-01T00:00:00Z"), now - 1), "الآن");
    }

    #[test]
    fn phone_of_filters_empty() {
        let req = RegistrationRequest {
            phone: Some("  ".into()),
            ..RegistrationRequest::default()
        };
        assert!(phone_of(&req).is_none());
        let req = RegistrationRequest {
            phone: Some("0100".into()),
            ..RegistrationRequest::default()
        };
        assert_eq!(phone_of(&req).as_deref(), Some("0100"));
    }
}
