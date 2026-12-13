//! Shared plumbing for `/admin/activities` (plan §7): the subscription
//! guard pool, the seed-defaults list (live `STANDARD_CHURCH_ACTIVITIES`
//! verbatim), the category tables and the DocEntry → row-Value mapper.

use std::cell::RefCell;

use leptos::prelude::*;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;

thread_local! {
    pub(super) static ACT_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The seed list (live `STANDARD_CHURCH_ACTIVITIES` verbatim).
pub(crate) const SEED: &[(&str, i64, &str, bool)] = &[
    ("القداس", 100, "liturgy", false),
    ("الحصة", 80, "hymns", false),
    ("العشية", 50, "liturgy", false),
    ("التسبحة", 50, "hymns", false),
    ("نشاط اخر (يحتاج موافقة)", 10, "other", true),
];

/// (key, Arabic label, emoji).
pub(super) const CATEGORIES: &[(&str, &str, &str)] = &[
    ("liturgy", "قداسات", "⛪"),
    ("hymns", "ألحان", "🎵"),
    ("confession", "اعتراف", "🕊️"),
    ("service", "خدمة", "🤝"),
    ("other", "أخرى", "📋"),
];

/// Select options for the category dropdown (`emoji label` pairs).
pub(super) fn category_opts() -> Vec<(String, String)> {
    CATEGORIES
        .iter()
        .map(|(k, l, e)| (k.to_string(), format!("{e} {l}")))
        .collect()
}

/// The Arabic label of a category key (falls back to the raw key).
pub(super) fn category_label(key: &str) -> String {
    CATEGORIES
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, l, e)| format!("{e} {l}"))
        .unwrap_or_else(|| key.to_string())
}

/// Docs → row values (the doc id injected as `id` for the row actions).
pub(super) fn parse_acts(docs: &[DocEntry]) -> Vec<serde_json::Value> {
    docs.iter()
        .map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            v
        })
        .collect()
}

/// Seeds the default activity pack into `gid` (same-name entries skipped) —
/// the shared body of the activities-page button and the `/admin/attendance`
/// empty-state action (stage-g polish: one seed-defaults flow, two entries).
pub(crate) fn seed_default_activities(gid: String, toasts: Toasts, busy: RwSignal<bool>) {
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    leptos::task::spawn_local(async move {
        let existing: Vec<String> = interop::get(
            "activity_types",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
        )
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|d| {
            d.data
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .map(str::to_string)
        })
        .collect();
        let mut added = 0usize;
        for (sname, spts, scat, sapproval) in SEED.iter() {
            if existing.iter().any(|e| e == sname) {
                continue;
            }
            let doc = serde_json::json!({
                "name": sname,
                "defaultPoints": spts,
                "requiresApproval": sapproval,
                "active": true,
                "category": scat,
                "groupId": gid,
            });
            if interop::add_doc("activity_types", doc).await.is_ok() {
                added += 1;
            }
        }
        match added {
            0 => toasts.info("جميع أنشطة الحزمة الافتراضية موجودة بالفعل."),
            n => toasts.success(format!("تمت إضافة {n} نشاط بنجاح!")),
        }
        busy.set(false);
    });
}

/// Builds the copy-from-another-khorus action (same-name skipped): reads the
/// source khorus's `activity_types`, skips names already present in the
/// active khorus, re-adds each rest and closes the modal when done.
pub(super) fn copy_acts(
    busy: RwSignal<bool>,
    copy_open: RwSignal<bool>,
    copy_target: RwSignal<String>,
    groups: GroupStore,
    toasts: Toasts,
) -> impl Fn(leptos::ev::MouseEvent) + Copy + 'static {
    move |_: leptos::ev::MouseEvent| {
        if busy.get() || copy_target.get_untracked().is_empty() {
            return;
        }
        busy.set(true);
        let src = copy_target.get_untracked();
        let gid = groups.active_group_id.get_untracked();
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            let current = interop::get(
                "activity_types",
                serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            )
            .await;
            let existing: Vec<String> = current
                .unwrap_or_default()
                .iter()
                .filter_map(|d| {
                    d.data
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .map(str::to_string)
                })
                .collect();
            let Ok(source_docs) = interop::get(
                "activity_types",
                serde_json::json!({ "wheres": [["groupId", "==", src]] }),
            )
            .await
            else {
                toasts2.error("تعذر قراءة أنشطة الخورس المختار.");
                busy.set(false);
                return;
            };
            if source_docs.is_empty() {
                toasts2.error("لا توجد أنشطة في الخورس المختار.");
                busy.set(false);
                return;
            }
            let mut added = 0usize;
            for d in source_docs.iter() {
                let dname = d
                    .data
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if dname.is_empty() || existing.iter().any(|e| e == dname) {
                    continue;
                }
                let doc = serde_json::json!({
                    "name": d.data.get("name").cloned().unwrap_or_default(),
                    "defaultPoints": d.data.get("defaultPoints").cloned().unwrap_or(serde_json::json!(0)),
                    "category": d.data.get("category").cloned().unwrap_or(serde_json::json!("other")),
                    "active": d.data.get("active").cloned().unwrap_or(serde_json::json!(true)),
                    "requiresApproval": d.data.get("requiresApproval").cloned().unwrap_or(serde_json::json!(false)),
                    "groupId": gid,
                });
                if interop::add_doc("activity_types", doc).await.is_ok() {
                    added += 1;
                }
            }
            toasts2.success(format!("تم نسخ {added} نشاط من الخورس المختار!"));
            copy_open.set(false);
            copy_target.set(String::new());
            busy.set(false);
        });
    }
}
