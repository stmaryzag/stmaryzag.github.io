//! Parent generator — verbatim port of the live `src/utils/parentGenerator.ts`
//! (plan §4): `p_<username>` convention + `parentOfDeaconId` + the deacon's
//! `tempPassword` (default `123456`); links an existing unlinked parent; on
//! `auth/email-already-in-use` falls back to the synthetic `uid_<username>`
//! doc id (live hole preserved — DIFFERENCES §parent-gen-uid-fallback).
//! Also ships the "توليد وربط أولياء الأمور تلقائياً" results modal (ALL
//! deacons), the credentials copy and the BOM CSV export.

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::interop::{self, InteropError};
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::super::{copy_value, download_text_file};
use super::state::{ensure_parent_group_id, UsersState};

/// Status values of the live `ParentCreationResult.status`.
pub(crate) const STATUS_CREATED: &str = "created";
pub(crate) const STATUS_LINKED: &str = "linked";
pub(crate) const STATUS_SKIPPED: &str = "skipped";
pub(crate) const STATUS_FAILED: &str = "failed";

/// One row of the parent-generation results table (live shape).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ParentGenResult {
    pub deacon_id: String,
    pub deacon_name: String,
    pub parent_name: String,
    pub parent_username: String,
    pub parent_password: String,
    pub status: &'static str,
    pub message: String,
}

/// `extractParentName`: "أنطون عادل جرجس" → "عادل جرجس"; two parts → part 2;
/// one part → "ولي أمر <name>"; empty → "ولي أمر".
pub(crate) fn extract_parent_name(deacon_full_name: &str) -> String {
    if deacon_full_name.trim().is_empty() {
        return "ولي أمر".into();
    }
    let parts: Vec<&str> = deacon_full_name.split_whitespace().collect();
    match parts.len() {
        0 => "ولي أمر".into(),
        1 => format!("ولي أمر {}", deacon_full_name.trim()),
        2 => parts[1].to_string(),
        _ => parts[1..].join(" "),
    }
}

/// `generateParentUsername`: strips a leading `p_`/`parent.` then re-prefixes
/// `p_` (e.g. "anton.adel" → "p_anton.adel").
pub(crate) fn generate_parent_username(deacon_username: &str) -> String {
    let clean = deacon_username
        .trim()
        .trim_start_matches("p_")
        .trim_start_matches("parent.");
    let base = if clean.is_empty() { "deacon" } else { clean };
    format!("p_{base}")
}

/// The synthetic doc-id fallback when the Auth account already exists
/// (live hole preserved: `uid_<sanitized-username>`).
fn synthetic_parent_uid(parent_username: &str) -> String {
    let safe: String = parent_username
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("uid_{safe}")
}

/// `createAndLinkParentAccount` — creates (or links/skips) the parent account
/// of one deacon. `existing_users` is the rendered list the live call passes.
pub(crate) async fn create_and_link_parent_account(
    deacon: &User,
    existing_users: &[User],
) -> Result<ParentGenResult, InteropError> {
    let deacon_id = deacon.id.clone().unwrap_or_default();
    let deacon_name = deacon.full_name.clone().unwrap_or_default();
    let parent_name = extract_parent_name(&deacon_name);
    let parent_username = generate_parent_username(deacon.username.as_deref().unwrap_or_default());
    let parent_password = deacon
        .temp_password
        .clone()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "123456".into());
    let parent_email = format!("{parent_username}@deacons-app.local");
    let now = interop::now_iso();

    // Existing (linked or legacy-named) parent?
    let existing = existing_users.iter().find(|u| {
        u.role == Some(stmary_core::roles::Role::Parent)
            && (u.parent_of_deacon_id.as_deref() == Some(deacon_id.as_str())
                || u.username.as_deref() == Some(parent_username.as_str()))
    });
    if let Some(existing) = existing {
        if existing.parent_of_deacon_id.as_deref() != Some(deacon_id.as_str()) {
            interop::set_doc(
                &format!("users/{}", existing.id.clone().unwrap_or_default()),
                serde_json::json!({
                    "parentOfDeaconId": deacon_id,
                    "fullName": existing.full_name.clone().unwrap_or_default(),
                }),
                true,
            )
            .await?;
            return Ok(ParentGenResult {
                deacon_id,
                deacon_name,
                parent_name: existing.full_name.clone().unwrap_or(parent_name),
                parent_username: existing.username.clone().unwrap_or(parent_username),
                parent_password: "(كلمة المرور الحالية)".into(),
                status: STATUS_LINKED,
                message: "تم ربط حساب ولي الأمر الموجود مسبقاً".into(),
            });
        }
        return Ok(ParentGenResult {
            deacon_id,
            deacon_name,
            parent_name: existing.full_name.clone().unwrap_or_default(),
            parent_username: existing.username.clone().unwrap_or(parent_username),
            parent_password: "(موجود مسبقاً)".into(),
            status: STATUS_SKIPPED,
            message: "حساب ولي الأمر مرتبط بالفعل مسبقاً".into(),
        });
    }

    // Create the Auth account (secondary app); the live email-in-use
    // fallback keeps a Firestore-only doc under the synthetic uid.
    let uid = match interop::sign_up_secondary(&parent_email, &parent_password).await {
        Ok(ident) => ident.uid,
        Err(e) if e.code == "auth/email-already-in-use" => synthetic_parent_uid(&parent_username),
        Err(e) => return Err(e),
    };

    interop::set_doc(
        &format!("users/{uid}"),
        serde_json::json!({
            "fullName": parent_name,
            "username": parent_username,
            "role": "parent",
            "parentOfDeaconId": deacon_id,
            "ownPhone": deacon.dad_phone.clone()
                .or(deacon.parent_phone.clone())
                .or(deacon.mom_phone.clone())
                .unwrap_or_default(),
            "address": deacon.address.clone().unwrap_or_default(),
            "tempPassword": parent_password,
            "createdAt": now,
        }),
        true,
    )
    .await?;

    Ok(ParentGenResult {
        deacon_id,
        deacon_name,
        parent_name: parent_name.clone(),
        parent_password,
        status: STATUS_CREATED,
        message: format!("تم إنشاء حساب ولي الأمر بنجاح ({parent_name})"),
        parent_username,
    })
}

/// Arabic status chip label (live mapping verbatim).
fn status_label(status: &str) -> (&'static str, &'static str) {
    match status {
        STATUS_CREATED => ("تم الإنشاء", "gen-chip created"),
        STATUS_LINKED => ("تم الربط", "gen-chip linked"),
        STATUS_SKIPPED => ("مرتبط مسبقاً", "gen-chip skipped"),
        _ => ("فشل", "gen-chip failed"),
    }
}

/// The credentials text block copied to the clipboard (live format).
pub(crate) fn parent_credentials_text(results: &[ParentGenResult]) -> String {
    results
        .iter()
        .enumerate()
        .map(|(i, r)| {
            format!(
                "{}. ولي أمر الشماس: {}\n   - اسم ولي الأمر: {}\n   - اسم الدخول: {}\n   - كلمة المرور: {}\n   - الحالة: {}",
                i + 1,
                r.deacon_name,
                r.parent_name,
                r.parent_username,
                r.parent_password,
                r.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The BOM CSV export of the results (`حسابات_أولياء_الأمور_<date>.csv`).
/// `today` is unused by the content but kept for the filename caller.
pub(crate) fn parent_credentials_csv(results: &[ParentGenResult], _today: &str) -> String {
    let mut rows = vec![vec![
        "اسم الشماس".to_string(),
        "اسم ولي الامر".to_string(),
        "اسم الدخول".to_string(),
        "كلمة المرور".to_string(),
        "الحالة".to_string(),
    ]];
    for r in results {
        rows.push(vec![
            r.deacon_name.clone(),
            r.parent_name.clone(),
            r.parent_username.clone(),
            r.parent_password.clone(),
            r.message.clone(),
        ]);
    }
    let _ = _today;
    stmary_core::csv::to_csv_bom(&rows)
}

/// The generation results modal (copy + CSV + table + status chips).
#[component]
pub(crate) fn ParentGenModal(
    open: RwSignal<bool>,
    generating: RwSignal<bool>,
    results: RwSignal<Vec<ParentGenResult>>,
    toasts: Toasts,
) -> impl IntoView {
    let copied: RwSignal<bool> = RwSignal::new(false);
    let copy_handler = move |_: leptos::ev::MouseEvent| {
        let text = parent_credentials_text(&results.get());
        leptos::task::spawn_local(async move {
            if copy_value(&text, "بيانات أولياء الأمور", toasts).await {
                copied.set(true);
                let clear = copied;
                gloo_timers::callback::Timeout::new(3000, move || clear.set(false)).forget();
            }
        });
    };
    let csv_handler = move |_: leptos::ev::MouseEvent| {
        let today = super::today_str();
        let filename = format!("حسابات_أولياء_الأمور_{today}.csv");
        let csv = parent_credentials_csv(&results.get(), &today);
        match download_text_file(&filename, "text/csv;charset=utf-8;", &csv) {
            Ok(()) => toasts.success("تم تنزيل ملف بيانات أولياء الأمور."),
            Err(_) => toasts.error("تعذّر تنزيل ملف البيانات."),
        }
    };
    view! {
        <crate::ui::modal::Modal open=open title="توليد وربط حسابات أولياء الأمور تلقائياً".to_string()>
            {move || {
                if generating.get() {
                    return view! {
                        <div class="gen-loading">
                            <Icon name=IconName::Sparkles size=32/>
                            <p>"جاري فحص وتوليد حسابات أولياء الأمور لجميع الشمامسة…"</p>
                            <span class="adm-note">"يرجى الانتظار ثوانٍ قليلة"</span>
                        </div>
                    }.into_any();
                }
                let rows = results.get();
                if rows.is_empty() {
                    return view! { <p class="adm-note">"لا توجد نتائج بعد."</p> }.into_any();
                }
                view! {
                    <div class="gen-toolbar">
                        <span class="adm-section-title">
                            "نتائج العملية"
                            <span class="adm-count">{format!("({} حساب)", rows.len())}</span>
                        </span>
                        <span class="gen-actions">
                            <button type="button" class="btn btn-soft" on:click=copy_handler>
                                {move || if copied.get() { "تم النسخ!" } else { "نسخ البيانات" }}
                            </button>
                            <button type="button" class="btn btn-primary" on:click=csv_handler>
                                <Icon name=IconName::Download size=14/>
                                "تصدير CSV"
                            </button>
                        </span>
                    </div>
                    <div class="table-wrap gen-table-scroll">
                        <table class="table">
                            <thead>
                                <tr>
                                    <th>"#"</th>
                                    <th>"الشماس"</th>
                                    <th>"ولي الأمر المستخرج"</th>
                                    <th>"اسم الدخول"</th>
                                    <th>"كلمة المرور"</th>
                                    <th>"الحالة"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, r)| {
                                        let (label, cls) = status_label(r.status);
                                        view! {
                                            <tr class="table-row">
                                                <td class="adm-muted">{i + 1}</td>
                                                <td class="gen-name">{r.deacon_name}</td>
                                                <td>{r.parent_name}</td>
                                                <td class="ltr-token" dir="ltr">{r.parent_username}</td>
                                                <td class="ltr-token gen-pwd" dir="ltr">{r.parent_password}</td>
                                                <td><span class=cls>{label}</span></td>
                                            </tr>
                                        }
                                    })
                                    .collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any()
            }}
        </crate::ui::modal::Modal>
    }
}

/// Generates parents for EVERY deacon in the rendered list (live
/// `handleAutoGenerateAllParents`), patching each parent doc's groupId.
pub(crate) async fn generate_all_parents(state: &UsersState) -> Vec<ParentGenResult> {
    let deacons: Vec<User> = state
        .merged(true)
        .into_iter()
        .filter(|u| u.role == Some(stmary_core::roles::Role::Deacon))
        .collect();
    let existing = state.merged(true);
    let active_gid = state.active_gid.get_untracked();
    let mut results = Vec::new();
    for deacon in &deacons {
        let row = match create_and_link_parent_account(deacon, &existing).await {
            Ok(res) => {
                let gid = deacon
                    .group_id
                    .clone()
                    .filter(|g| !g.is_empty())
                    .unwrap_or_else(|| active_gid.clone());
                ensure_parent_group_id(&res.parent_username, &gid).await;
                res
            }
            Err(e) => ParentGenResult {
                deacon_id: deacon.id.clone().unwrap_or_default(),
                deacon_name: deacon.full_name.clone().unwrap_or_default(),
                parent_name: extract_parent_name(deacon.full_name.as_deref().unwrap_or_default()),
                parent_username: generate_parent_username(
                    deacon.username.as_deref().unwrap_or_default(),
                ),
                parent_password: "---".into(),
                status: STATUS_FAILED,
                message: e.message,
            },
        };
        results.push(row);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_parent_name_live_examples() {
        assert_eq!(extract_parent_name("أنطون عادل جرجس"), "عادل جرجس");
        assert_eq!(
            extract_parent_name("بيشوي عماد جرجس فهمي"),
            "عماد جرجس فهمي"
        );
        assert_eq!(extract_parent_name("مينا سامح"), "سامح");
        assert_eq!(extract_parent_name("مينا"), "ولي أمر مينا");
        assert_eq!(extract_parent_name(""), "ولي أمر");
        assert_eq!(extract_parent_name("   "), "ولي أمر");
    }

    #[test]
    fn parent_username_convention() {
        assert_eq!(generate_parent_username("anton.adel"), "p_anton.adel");
        assert_eq!(generate_parent_username("p_anton"), "p_anton");
        assert_eq!(generate_parent_username("parent.john"), "p_john");
        assert_eq!(generate_parent_username(""), "p_deacon");
    }

    #[test]
    fn synthetic_uid_sanitizes() {
        assert_eq!(synthetic_parent_uid("p_anton.adel"), "uid_p_anton_adel");
    }

    #[test]
    fn credentials_text_and_csv_shapes() {
        let rows = vec![ParentGenResult {
            deacon_id: "u1".into(),
            deacon_name: "مينا سامح".into(),
            parent_name: "سامح".into(),
            parent_username: "p_mina.s7".into(),
            parent_password: "123456".into(),
            status: STATUS_CREATED,
            message: "تم الإنشاء".into(),
        }];
        let text = parent_credentials_text(&rows);
        assert!(text.contains("اسم الدخول: p_mina.s7"));
        assert!(text.contains("كلمة المرور: 123456"));
        let csv = parent_credentials_csv(&rows, "2026-01-05");
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("اسم ولي الامر"));
    }

    #[test]
    fn status_labels() {
        assert_eq!(status_label(STATUS_CREATED).0, "تم الإنشاء");
        assert_eq!(status_label(STATUS_LINKED).0, "تم الربط");
        assert_eq!(status_label(STATUS_SKIPPED).0, "مرتبط مسبقاً");
        assert_eq!(status_label(STATUS_FAILED).0, "فشل");
        assert_eq!(status_label("other").0, "فشل");
    }
}
