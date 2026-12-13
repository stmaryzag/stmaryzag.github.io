//! Reports actions (plan §7 `/admin/reports`): the two CSV exports (BOM +
//! Arabic headers, `stmary_core::csv::to_csv_bom` — Excel parity) and the
//! print hook (`window.print()` — the chrome carries `no-print` and the
//! global print stylesheet hides the shell).

use super::derive::{ActivityRow, DeaconRow};

/// The Arabic month label ("يناير (1)" — live shape; out-of-range months
/// fall back to the generic "شهر N" like the live `||` fallback).
pub(crate) fn month_label(month: i64) -> String {
    match stmary_core::timeutil::month_name_ar(month.unsigned_abs() as u32) {
        Some(name) => format!("{name} ({month})"),
        None => format!("شهر {month}"),
    }
}

/// Opens the browser print dialog (print stylesheet does the rest).
pub(crate) fn print_report() {
    if let Some(w) = web_sys::window() {
        let _ = w.print();
    }
}

/// The per-deacon monthly CSV: row per deacon with points, per-activity
/// attendance counts (dynamic columns) and the subscription flag.
pub(crate) fn deacons_csv(rows: &[DeaconRow], month_label: &str) -> String {
    let activity_names: Vec<String> = rows
        .first()
        .map(|r| r.per_activity.iter().map(|(n, _)| n.clone()).collect())
        .unwrap_or_default();
    let mut out = vec![vec![
        "م".to_string(),
        "اسم الشماس".to_string(),
        format!("إجمالي النقاط ({month_label})"),
        "إجمالي الحضور".to_string(),
    ]];
    out[0].extend(activity_names.iter().map(|n| format!("حضور: {n}")));
    out[0].push("الاشتراك الشهري".to_string());
    for (i, r) in rows.iter().enumerate() {
        let mut cells = vec![
            (i + 1).to_string(),
            r.user.full_name.clone().unwrap_or_default(),
            r.points.to_string(),
            r.total_attendance.to_string(),
        ];
        cells.extend(r.per_activity.iter().map(|(_, n)| n.to_string()));
        cells.push(if r.sub_paid {
            "مسدد".into()
        } else {
            "غير مسدد".into()
        });
        out.push(cells);
    }
    stmary_core::csv::to_csv_bom(&out)
}

/// The per-activity monthly CSV: attendance counts + points granted.
pub(crate) fn activities_csv(rows: &[ActivityRow], month_label: &str) -> String {
    let mut out = vec![vec![
        "م".to_string(),
        "النشاط".to_string(),
        "نقاط الحضور".to_string(),
        format!("عدد الحضور ({month_label})"),
        "إجمالي النقاط الممنوحة".to_string(),
    ]];
    for (i, r) in rows.iter().enumerate() {
        out.push(vec![
            (i + 1).to_string(),
            r.activity.name.clone().unwrap_or_default(),
            r.activity.default_points.unwrap_or(0).to_string(),
            r.present_count.to_string(),
            r.points_granted.to_string(),
        ]);
    }
    stmary_core::csv::to_csv_bom(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    use stmary_core::model::user::User;

    fn deacon_row(name: &str, points: i64, per: Vec<(&str, i64)>, paid: bool) -> DeaconRow {
        DeaconRow {
            user: User {
                id: Some("d1".into()),
                full_name: Some(name.into()),
                ..User::default()
            },
            points,
            per_activity: per.into_iter().map(|(n, c)| (n.to_string(), c)).collect(),
            total_attendance: 2,
            sub_paid: paid,
        }
    }

    #[test]
    fn month_labels_live_shape() {
        assert_eq!(month_label(1), "يناير (1)");
        assert_eq!(month_label(13), "شهر 13");
    }

    #[test]
    fn deacons_csv_bom_and_columns() {
        let rows = vec![deacon_row(
            "مينا",
            300,
            vec![("قداس الأحد", 2), ("العشية", 0)],
            true,
        )];
        let csv = deacons_csv(&rows, "يناير (1)");
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("اسم الشماس"));
        assert!(csv.contains("حضور: قداس الأحد"));
        assert!(csv.contains("مينا"));
        assert!(csv.contains("مسدد"));
        assert!(csv.contains("إجمالي النقاط (يناير (1))"));
    }

    #[test]
    fn activities_csv_bom_and_totals() {
        let row = ActivityRow {
            activity: stmary_core::model::activity::ActivityType {
                id: Some("a1".into()),
                name: Some("قداس الأحد".into()),
                default_points: Some(100),
                ..Default::default()
            },
            present_count: 7,
            points_granted: 700,
        };
        let csv = activities_csv(&[row], "ديسمبر (12)");
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("عدد الحضور (ديسمبر (12))"));
        assert!(csv.contains("قداس الأحد"));
        assert!(csv.contains("700"));
    }
}
