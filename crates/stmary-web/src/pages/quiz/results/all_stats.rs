//! QuizResults stats/CSV plumbing (split from `all.rs`): the sort keys, the
//! row display model + filter/sort pipeline (pure — host-testable), the CSV
//! export rows (UTF-8 BOM + Arabic filename — the subscriptions/reports
//! convention) and the blob download helper.

use wasm_bindgen::JsCast;

use stmary_core::model::quiz::QuizSubmission;

use crate::store::group::GroupStore;

/// Sort keys (live SortKey set).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SortKey {
    Name,
    Group,
    Score,
    Percentage,
    Submitted,
}

/// One row's display cells.
pub(super) struct Row {
    pub(super) name: String,
    pub(super) group: String,
    pub(super) score: i64,
    pub(super) total: i64,
    pub(super) pct: i64,
    pub(super) awarded: i64,
    pub(super) passed: bool,
    pub(super) submitted: String,
}

pub(super) fn row_of(sub: &QuizSubmission, groups: &GroupStore) -> Row {
    let group = match sub.group_id.as_deref() {
        None | Some("all") => "عام".to_string(),
        Some(gid) => groups
            .find(gid)
            .and_then(|g| g.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| gid.to_string()),
    };
    let submitted = sub
        .submitted_at
        .as_deref()
        .map(|s| {
            let date = super::super::date_ar(s);
            let time = s.get(11..16).map(|t| format!(" {t}")).unwrap_or_default();
            format!("{date}{time}")
        })
        .unwrap_or_default();
    Row {
        name: sub.deacon_name.clone().unwrap_or_default(),
        group,
        score: sub.score.unwrap_or(0),
        total: sub.total_points.unwrap_or(0),
        pct: sub.percentage.unwrap_or(0),
        awarded: sub.points_awarded.unwrap_or(0),
        passed: sub.passed == Some(true),
        submitted,
    }
}

/// Filter + sort pipeline (pure — host-testable).
pub(super) fn pipeline(
    subs: &[QuizSubmission],
    groups: &GroupStore,
    group: &str,
    search: &str,
    key: SortKey,
    asc: bool,
) -> Vec<QuizSubmission> {
    let q = search.trim().to_lowercase();
    let mut list: Vec<QuizSubmission> = subs
        .iter()
        .filter(|s| {
            if group != "all" && s.group_id.as_deref() != Some(group) {
                return false;
            }
            if !q.is_empty() {
                let hay = s.deacon_name.clone().unwrap_or_default().to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    let name = |s: &QuizSubmission| s.deacon_name.clone().unwrap_or_default();
    let gid = |s: &QuizSubmission| s.group_id.clone().unwrap_or_default();
    let date_key = |s: &QuizSubmission| s.submitted_at.clone().unwrap_or_default();
    list.sort_by(|a, b| {
        let cmp = match key {
            SortKey::Name => name(a).cmp(&name(b)),
            SortKey::Group => gid(a).cmp(&gid(b)),
            SortKey::Score => a.score.unwrap_or(0).cmp(&b.score.unwrap_or(0)),
            SortKey::Percentage => a.percentage.unwrap_or(0).cmp(&b.percentage.unwrap_or(0)),
            SortKey::Submitted => date_key(a).cmp(&date_key(b)),
        };
        if asc {
            cmp
        } else {
            cmp.reverse()
        }
    });
    let _ = groups;
    list
}

/// The CSV export rows (BOM + Arabic filename — the subscriptions parity).
pub(super) fn csv_rows(subs: &[QuizSubmission], groups: &GroupStore) -> String {
    let mut rows: Vec<Vec<String>> = vec![vec![
        "#".into(),
        "اسم الشماس".into(),
        "الخورس".into(),
        "الدرجة".into(),
        "إجمالي الدرجات".into(),
        "النسبة المئوية".into(),
        "النقاط المضافة".into(),
        "النتيجة".into(),
        "تاريخ التسليم".into(),
    ]];
    for (i, s) in subs.iter().enumerate() {
        let r = row_of(s, groups);
        rows.push(vec![
            (i + 1).to_string(),
            r.name,
            r.group,
            r.score.to_string(),
            r.total.to_string(),
            format!("{}%", r.pct),
            r.awarded.to_string(),
            if r.passed {
                "ناجح".into()
            } else {
                "راسب".into()
            },
            r.submitted,
        ]);
    }
    stmary_core::csv::to_csv_bom(&rows)
}

/// Downloads a text file as a browser blob (CSV here).
pub(super) fn download_text(filename: &str, mime: &str, text: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else { return };
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(text));
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts.into(), &opts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    let link = doc
        .create_element("a")
        .ok()
        .and_then(|l| l.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    if let Some(a) = link {
        a.set_href(url.as_str());
        a.set_download(filename);
        a.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

/// The chosen answer as display text (option texts joined / text answer).
pub(super) fn answer_text(
    ans: &serde_json::Value,
    opts: &[stmary_core::model::quiz::QuizOption],
) -> String {
    if let Some(t) = ans.get("textAnswer").and_then(|v| v.as_str()) {
        if !t.is_empty() {
            return t.to_string();
        }
    }
    let ids: Vec<String> = ans
        .get("selectedOptionIds")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let joined: Vec<&str> = ids
        .iter()
        .filter_map(|id| {
            opts.iter()
                .find(|o| o.id.as_deref() == Some(id.as_str()))
                .and_then(|o| o.text.as_deref())
        })
        .collect();
    if joined.is_empty() {
        "—".into()
    } else {
        joined.join("، ")
    }
}
