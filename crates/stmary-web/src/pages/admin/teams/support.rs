//! Shared plumbing for `/admin/teams` (plan §7): the subscription guard
//! pool, the DocEntry → row-Value mapper and the member-relocation executor
//! of the delete-with-members flow.

use std::cell::RefCell;

use crate::interop::{self, DocEntry, SubGuard};

thread_local! {
    pub(super) static TEAM_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// Docs → row values (the doc id injected as `id` for the row actions).
pub(super) fn parse_teams(docs: &[DocEntry]) -> Vec<serde_json::Value> {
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

/// Executes the member relocation of a team delete (plan §7): destination
/// rewrite + `memberIds` union, or the unassign clear (best-effort per uid).
pub(super) async fn relocate_members(
    teams: &[serde_json::Value],
    team_id: &str,
    move_target: &str,
) -> usize {
    let Some(team) = teams
        .iter()
        .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(team_id))
    else {
        return 0;
    };
    let member_ids: Vec<String> = team
        .get("memberIds")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if member_ids.is_empty() {
        return 0;
    }
    let mut moved = 0usize;
    if move_target == "__unassign__" {
        for uid in member_ids {
            if interop::update_fields(&format!("users/{uid}"), serde_json::json!({ "teamId": "" }))
                .await
                .is_ok()
            {
                moved += 1;
            }
        }
    } else if !move_target.is_empty() && move_target != team_id {
        let existing: Vec<String> = teams
            .iter()
            .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(move_target))
            .and_then(|t| t.get("memberIds"))
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let mut failed = 0usize;
        let mut moved_ids: Vec<String> = Vec::new();
        for uid in member_ids {
            if interop::update_fields(
                &format!("users/{uid}"),
                serde_json::json!({ "teamId": move_target }),
            )
            .await
            .is_ok()
            {
                moved_ids.push(uid);
            } else {
                failed += 1;
            }
        }
        if failed > 0 {
            leptos::logging::warn!("تعذر نقل {failed} عضو (معرّفات قديمة).");
        }
        let mut dest = existing;
        for uid in moved_ids.iter() {
            if !dest.contains(uid) {
                dest.push(uid.clone());
            }
        }
        if interop::update_fields(
            &format!("teams/{move_target}"),
            serde_json::json!({ "memberIds": dest }),
        )
        .await
        .is_err()
        {
            leptos::logging::warn!("تعذر تحديث عضوات الفريق الهدف.");
        }
        moved = moved_ids.len();
    }
    moved
}
