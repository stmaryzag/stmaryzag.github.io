//! CSV/paste bulk import — replaces the live Excel import per plan §14:
//! a textarea (paste from Excel/Sheets or a CSV file's text) parsed by
//! `stmary_core::csv` (BOM, TAB/comma/semicolon, quoted fields, flexible
//! header aliases, header-row heuristic) with usernames transliterated via
//! the ported Coptic dictionary (`stmary_core::translit`) and random 6-digit
//! passwords. Import loop parity: username-taken skip, auth-exists skip,
//! never a Firestore doc without a valid uid, auto parent accounts, live
//! import log + progress + credentials copy + BOM CSV download (the modal
//! itself lives in `users/import_modal.rs`).

use std::collections::HashSet;

use leptos::prelude::*;

use stmary_core::csv::{find_column, looks_like_header_row, parse_rows, DEACON_IMPORT_HEADERS};
use stmary_core::passwords::random_password_6_digit;
use stmary_core::translit::username_from_full_name;

use super::super::entropy_u64;
use super::parent_gen::create_and_link_parent_account;
use super::state::{ensure_parent_group_id, is_username_taken, UsersState};
use crate::interop;

/// One parsed import row (the live `ParsedDeaconRow`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImportRow {
    pub full_name: String,
    pub username: String,
    pub password: String,
    pub birth_date: String,
    pub own_phone: String,
    pub dad_phone: String,
    pub mom_phone: String,
    pub parent_phone: String,
    pub address: String,
    pub grade: String,
}

/// Parses the pasted table (header aliases when a header row is detected,
/// else positional `fullName, grade, phone [, birthDate, dadPhone, momPhone,
/// parentPhone, address]`), transliterating usernames + 6-digit passwords.
pub(crate) fn parse_paste_rows(paste: &str) -> Vec<ImportRow> {
    let rows = parse_rows(paste);
    if rows.is_empty() {
        return Vec::new();
    }
    let (headers, body): (Vec<String>, Vec<Vec<String>>) = if looks_like_header_row(&rows[0]) {
        (rows[0].clone(), rows[1..].to_vec())
    } else {
        // Positional paste: fullName, grade, phone (+ optional extras).
        (Vec::new(), rows)
    };
    let name_idx = if headers.is_empty() {
        Some(0)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[0])
    };
    let grade_idx = if headers.is_empty() {
        Some(1)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[7])
    };
    let phone_idx = if headers.is_empty() {
        Some(2)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[2])
    };
    let birth_idx = if headers.is_empty() {
        Some(3)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[1])
    };
    let dad_idx = if headers.is_empty() {
        Some(4)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[3])
    };
    let mom_idx = if headers.is_empty() {
        Some(5)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[4])
    };
    let parent_idx = if headers.is_empty() {
        Some(6)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[5])
    };
    let addr_idx = if headers.is_empty() {
        Some(7)
    } else {
        find_column(&headers, DEACON_IMPORT_HEADERS[6])
    };

    let mut used: HashSet<String> = HashSet::new();
    body.iter()
        .enumerate()
        .filter_map(|(i, cells)| {
            let cell = |idx: Option<usize>| -> String {
                idx.and_then(|i| cells.get(i)).cloned().unwrap_or_default()
            };
            let full_name = cell(name_idx);
            if full_name.trim().is_empty() {
                return None;
            }
            let base = username_from_full_name(&full_name, i);
            let mut username = base.clone();
            let mut suffix = 1;
            while used.contains(&username) {
                username = format!("{base}{suffix}");
                suffix += 1;
            }
            used.insert(username.clone());
            Some(ImportRow {
                full_name,
                username,
                password: random_password_6_digit(entropy_u64()),
                birth_date: cell(birth_idx),
                own_phone: cell(phone_idx),
                dad_phone: cell(dad_idx),
                mom_phone: cell(mom_idx),
                parent_phone: cell(parent_idx),
                address: cell(addr_idx),
                grade: cell(grade_idx),
            })
        })
        .collect()
}

/// The credentials text block (live copy format).
pub(crate) fn import_credentials_text(rows: &[ImportRow]) -> String {
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            format!(
                "{}. {}\n   - اسم الدخول: {}\n   - كلمة المرور: {}\n   - الهاتف: {}",
                i + 1,
                r.full_name,
                r.username,
                r.password,
                if r.own_phone.is_empty() {
                    "غير مسجل"
                } else {
                    &r.own_phone
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The BOM CSV export of the import credentials (live columns).
pub(crate) fn import_credentials_csv(rows: &[ImportRow]) -> String {
    let mut out = vec![vec![
        "الاسم".to_string(),
        "اسم الدخول".to_string(),
        "كلمة المرور المبدئية".to_string(),
        "رقم الشماس".to_string(),
        "رقم الاب".to_string(),
        "رقم الام".to_string(),
        "العنوان".to_string(),
        "الصف".to_string(),
    ]];
    for r in rows {
        out.push(vec![
            r.full_name.clone(),
            r.username.clone(),
            r.password.clone(),
            r.own_phone.clone(),
            r.dad_phone.clone(),
            r.mom_phone.clone(),
            r.address.clone(),
            r.grade.clone(),
        ]);
    }
    stmary_core::csv::to_csv_bom(&out)
}

/// Runs the bulk import over the parsed rows (live loop parity: skip-taken,
/// skip-auth-exists, uid-guard, Firestore doc, optional parent account).
pub(crate) async fn run_import(
    state: &UsersState,
    rows: &[ImportRow],
    auto_parents: bool,
) -> Vec<String> {
    let target_gid = state.active_gid.get_untracked();
    let mut logs: Vec<String> = Vec::new();
    for row in rows {
        let email = format!("{}@deacons-app.local", row.username);
        if is_username_taken(&row.username).await {
            logs.push(format!(
                "⚠️ {} (@{}): اسم المستخدم مسجل بالفعل، تم التخطي.",
                row.full_name, row.username
            ));
            continue;
        }
        let uid = match interop::sign_up_secondary(&email, &row.password).await {
            Ok(ident) => ident.uid,
            Err(e) if e.code == "auth/email-already-in-use" => {
                logs.push(format!(
                    "⚠️ {} (@{}): الحساب مسجل بالفعل في نظام المصادقة، تم التخطي.",
                    row.full_name, row.username
                ));
                continue;
            }
            Err(e) => {
                logs.push(format!("❌ {}: فشل الإنشاء ({})", row.full_name, e.arabic()));
                continue;
            }
        };
        if uid.is_empty() {
            logs.push(format!(
                "❌ {} (@{}): فشل إنشاء هوية المصادقة، تم التخطي.",
                row.full_name, row.username
            ));
            continue;
        }
        let now = interop::now_iso();
        let doc = serde_json::json!({
            "fullName": row.full_name,
            "username": row.username,
            "tempPassword": row.password,
            "birthDate": row.birth_date,
            "ownPhone": row.own_phone,
            "dadPhone": row.dad_phone,
            "momPhone": row.mom_phone,
            "parentPhone": if row.parent_phone.is_empty() {
                if !row.dad_phone.is_empty() { row.dad_phone.clone() } else { row.mom_phone.clone() }
            } else { row.parent_phone.clone() },
            "address": row.address,
            "grade": row.grade,
            "role": "deacon",
            "photoUrl": "",
            "areaId": "",
            "teamId": "",
            "assignedAssistantId": "",
            "groupId": target_gid,
            "createdAt": now,
        });
        if let Err(e) = interop::set_doc(&format!("users/{uid}"), doc.clone(), true).await {
            logs.push(format!("❌ {}: فشل الإنشاء ({})", row.full_name, e.arabic()));
            continue;
        }
        logs.push(format!(
            "✅ {} (@{}) → تم إنشاء حساب الشماس",
            row.full_name, row.username
        ));
        if auto_parents {
            let deacon = stmary_core::model::user::User {
                id: Some(uid.clone()),
                username: Some(row.username.clone()),
                role: Some(stmary_core::roles::Role::Deacon),
                full_name: Some(row.full_name.clone()),
                temp_password: Some(row.password.clone()),
                dad_phone: Some(row.dad_phone.clone()).filter(|p| !p.is_empty()),
                mom_phone: Some(row.mom_phone.clone()).filter(|p| !p.is_empty()),
                parent_phone: Some(row.parent_phone.clone()).filter(|p| !p.is_empty()),
                address: Some(row.address.clone()).filter(|p| !p.is_empty()),
                group_id: Some(target_gid.clone()),
                ..stmary_core::model::user::User::default()
            };
            match create_and_link_parent_account(&deacon, &state.merged(true)).await {
                Ok(res) => {
                    ensure_parent_group_id(&res.parent_username, &target_gid).await;
                    logs.push(format!("   👨‍👦 {} (@{})", res.message, res.parent_username));
                }
                Err(e) => logs.push(format!("   ⚠️ تعذر إنشاء حساب ولي الأمر: {}", e.arabic())),
            }
        }
    }
    logs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_headered_paste_with_dictionary_translit() {
        let paste = "الاسم الكامل\tرقم الهاتف\tالصف\nيوسف فايز\t01001234567\tالثاني\nبيشوي\t012\t";
        let rows = parse_paste_rows(paste);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].username, "youssef.faiez");
        assert_eq!(rows[0].own_phone, "01001234567");
        assert_eq!(rows[0].grade, "الثاني");
        // Passwords are 6-digit readable.
        assert_eq!(rows[0].password.chars().count(), 6);
        assert!(rows[0].password.chars().all(|c| c.is_ascii_digit()));
        // Duplicate names get a numeric suffix.
        assert_eq!(rows[1].username, "bishoy");
    }

    #[test]
    fn parse_positional_paste_name_grade_phone() {
        let paste = "مينا عبد الملك\tالثاني\t0100\nكيرلس سمير\tالأول\t0111";
        let rows = parse_paste_rows(paste);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].full_name, "مينا عبد الملك");
        assert_eq!(rows[0].grade, "الثاني");
        assert_eq!(rows[0].own_phone, "0100");
        // كيرلس → kyrillos, سمير → samir.
        assert_eq!(rows[1].username, "kyrillos.samir");
    }

    #[test]
    fn duplicate_names_get_suffixes() {
        // Data rows (with digits) — never mistaken for a header row.
        let paste = "بيشوي\t0100\nبيشوي\t0111";
        let rows = parse_paste_rows(paste);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].username, "bishoy");
        assert_eq!(rows[1].username, "bishoy1");
    }

    #[test]
    fn empty_rows_skipped() {
        assert!(parse_paste_rows("").is_empty());
        assert!(parse_paste_rows("   \n  \n").is_empty());
    }

    #[test]
    fn credentials_text_and_csv() {
        let rows = vec![ImportRow {
            full_name: "مينا".into(),
            username: "mina".into(),
            password: "123456".into(),
            birth_date: String::new(),
            own_phone: "0100".into(),
            dad_phone: "0111".into(),
            mom_phone: "0122".into(),
            parent_phone: String::new(),
            address: "القاهرة".into(),
            grade: "الثاني".into(),
        }];
        let text = import_credentials_text(&rows);
        assert!(text.contains("اسم الدخول: mina"));
        assert!(text.contains("الهاتف: 0100"));
        let csv = import_credentials_csv(&rows);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("كلمة المرور المبدئية"));
        // RFC-4180 export quotes only the cells that need it — a plain
        // Arabic address round-trips unquoted.
        assert!(csv.contains("القاهرة"));
    }
}
