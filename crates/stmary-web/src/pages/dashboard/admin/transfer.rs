//! Member transfer — the owner's #1 ask (plan §7 transfer paragraph,
//! binding): one-click khorus `<select>` per members-table row, executed as
//! ONE atomic `interop::batch()` plus a transfer inbox notification.
//!
//! Exact write-map (the batch):
//! (1) `users/{id}` set-merge: `{ groupId: NEW, teamId: DEL, areaId: DEL,
//! assignedAssistantId: DEL }` and, when the member is staff, the rewritten
//! `assignedGroupIds` (drop OLD, add NEW);
//! (2) `users/{parent}` set-merge `{ groupId: NEW }` for every linked
//! parent (`parentOfDeaconId == member.id`, queried first, then batched);
//! (3) `groups/{OLD}` set-merge of `adminIds`/`adminNames`/`servantIds`/
//! `servantNames` minus the member (staff only, only when listed).
//! After the batch (auto-id collection): a `notifications_inbox` addDoc —
//! khorus-colored (`colorTag` = nearest tag to the khorus color), Arabic
//! welcome text with the khorus name, `groupId: NEW`, `type: 'transfer'`.
//!
//! History (`points_log` / attendance / subscriptions rows) intentionally
//! keeps the ORIGINAL groupId (documented plan decision). NO group-doc
//! count writes — counts are always derived (§7). `DEL` = the `__DELETE__`
//! sentinel the shim translates to Firestore `deleteField()` (§3.1; batch
//! support recorded in DIFFERENCES.md §batch-delete-sentinel).

use stmary_core::model::group::Group;
use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::interop::{self, InteropError};

/// The shim deleteField sentinel (§3.1).
const DEL: &str = "__DELETE__";

/// A transfer awaiting the ConfirmDialog.
#[derive(Clone, Debug)]
pub struct PendingTransfer {
    pub user: User,
    pub new_group_id: String,
}

/// Is the member khorus staff (arrays on the group doc + assignedGroupIds)?
fn is_staff(u: &User) -> bool {
    matches!(u.role, Some(Role::Assistant) | Some(Role::ChorusAdmin))
}

/// `assignedGroupIds` rewrite: drop OLD, add NEW (dedup, order kept).
fn rewrite_assigned(ids: Option<Vec<String>>, old: &str, new: &str) -> Vec<String> {
    let mut list = ids.unwrap_or_default();
    list.retain(|g| g != old);
    if !list.iter().any(|g| g == new) {
        list.push(new.to_string());
    }
    list
}

/// Old-group staff-array cleanup fields: only the arrays that actually
/// contain the member (denormalized names move with the same rule).
fn staff_group_fields(old_group: &Group, uid: &str, name: &str) -> serde_json::Value {
    let mut fields = serde_json::Map::new();
    if old_group
        .admin_ids
        .clone()
        .unwrap_or_default()
        .iter()
        .any(|i| i == uid)
    {
        fields.insert(
            "adminIds".into(),
            serde_json::json!(old_group
                .admin_ids
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|i| i != uid)
                .collect::<Vec<_>>()),
        );
        fields.insert(
            "adminNames".into(),
            serde_json::json!(old_group
                .admin_names
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|n| n != name)
                .collect::<Vec<_>>()),
        );
    }
    if old_group
        .servant_ids
        .clone()
        .unwrap_or_default()
        .iter()
        .any(|i| i == uid)
    {
        fields.insert(
            "servantIds".into(),
            serde_json::json!(old_group
                .servant_ids
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|i| i != uid)
                .collect::<Vec<_>>()),
        );
        fields.insert(
            "servantNames".into(),
            serde_json::json!(old_group
                .servant_names
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|n| n != name)
                .collect::<Vec<_>>()),
        );
    }
    serde_json::Value::Object(fields)
}

/// Khorus hex color → nearest inbox `colorTag` (blue/green/red/yellow).
pub fn color_tag_from_hex(hex: &str) -> &'static str {
    const TAGS: [(&str, [i32; 3]); 4] = [
        ("blue", [0x3B, 0x82, 0xF6]),
        ("green", [0x34, 0xD3, 0x99]),
        ("red", [0xF8, 0x71, 0x71]),
        ("yellow", [0xF5, 0xC2, 0x42]),
    ];
    let clean = hex.trim_start_matches('#');
    let channel = |i: usize| -> i32 {
        u32::from_str_radix(clean.get(i * 2..i * 2 + 2).unwrap_or(""), 16).unwrap_or(0) as i32
    };
    if clean.len() < 6 {
        return "blue";
    }
    let rgb = [channel(0), channel(1), channel(2)];
    let mut best = "blue";
    let mut best_d = i64::MAX;
    for (tag, trgb) in TAGS {
        let d = i64::from(
            (rgb[0] - trgb[0]).pow(2) + (rgb[1] - trgb[1]).pow(2) + (rgb[2] - trgb[2]).pow(2),
        );
        if d < best_d {
            best_d = d;
            best = tag;
        }
    }
    best
}

/// Executes the transfer (the ConfirmDialog "تأكيد" path). `old_group` /
/// `new_group` come from the live groups store; errors surface as Arabic
/// toasts (the caller).
pub async fn execute_transfer(
    pending: &PendingTransfer,
    old_group: Option<Group>,
    new_group: Option<Group>,
) -> Result<(), InteropError> {
    let uid = pending.user.id.clone().unwrap_or_default();
    let old_gid = pending.user.group_id.clone().unwrap_or_default();
    let new_gid = pending.new_group_id.clone();
    if uid.is_empty() || new_gid.is_empty() || new_gid == old_gid {
        return Ok(());
    }
    let now = interop::now_iso();

    // Linked parents move with the deacon (query, then batch — plan wording).
    let parents = interop::get(
        "users",
        serde_json::json!({ "wheres": [["parentOfDeaconId", "==", uid]] }),
    )
    .await?;

    // 1) member doc — groupId + deleteField clears (+ staff assignedGroupIds).
    let mut user_fields = serde_json::json!({
        "groupId": new_gid,
        "teamId": DEL,
        "areaId": DEL,
        "assignedAssistantId": DEL,
    });
    if is_staff(&pending.user) {
        user_fields["assignedGroupIds"] = serde_json::json!(rewrite_assigned(
            pending.user.assigned_group_ids.clone(),
            &old_gid,
            &new_gid,
        ));
    }
    let mut ops = vec![serde_json::json!({
        "type": "set", "path": format!("users/{uid}"), "data": user_fields, "merge": true,
    })];

    // 2) every linked parent.
    for p in &parents {
        ops.push(serde_json::json!({
            "type": "set", "path": format!("users/{}", p.id),
            "data": serde_json::json!({ "groupId": new_gid }), "merge": true,
        }));
    }

    // 3) old-group staff arrays (only when the member is listed there).
    let member_name = pending.user.full_name.clone().unwrap_or_default();
    if is_staff(&pending.user) && !old_gid.is_empty() {
        if let Some(old) = old_group
            .as_ref()
            .filter(|g| g.id.as_deref() == Some(old_gid.as_str()))
        {
            let fields = staff_group_fields(old, &uid, &member_name);
            if fields.as_object().is_some_and(|m| !m.is_empty()) {
                ops.push(serde_json::json!({
                    "type": "set", "path": format!("groups/{old_gid}"), "data": fields, "merge": true,
                }));
            }
        }
    }

    interop::batch(serde_json::json!(ops)).await?;

    // 4) transfer inbox notification (khorus-colored welcome, groupId NEW).
    let khorus_name = new_group
        .as_ref()
        .and_then(|g| g.name.clone())
        .unwrap_or_else(|| new_gid.clone());
    interop::add_doc(
        "notifications_inbox",
        serde_json::json!({
            "userId": uid,
            "title": format!("تم نقلك إلى خورس {khorus_name}"),
            "body": format!("أهلاً بك في خورس {khorus_name} 🎉 — نتمنى لك خدمة مباركة معنا."),
            "date": now,
            "createdAt": now,
            "read": false,
            "type": "transfer",
            "icon": "Users",
            "groupId": new_gid,
            "colorTag": color_tag_from_hex(
                new_group.as_ref().and_then(|g| g.color.clone()).as_deref().unwrap_or("#3B82F6"),
            ),
        }),
    )
    .await
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_tag_nearest_for_all_khorus_accents() {
        assert_eq!(color_tag_from_hex("#3B82F6"), "blue");
        assert_eq!(color_tag_from_hex("#34D399"), "green");
        assert_eq!(color_tag_from_hex("#F87171"), "red");
        assert_eq!(color_tag_from_hex("#F5C242"), "yellow");
        // chorus_12 violet → blue family; chorus_13 pink → red family.
        assert_eq!(color_tag_from_hex("#8B5CF6"), "blue");
        assert_eq!(color_tag_from_hex("#EC4899"), "red");
        // Junk falls back to blue.
        assert_eq!(color_tag_from_hex(""), "blue");
        assert_eq!(color_tag_from_hex("zz"), "blue");
    }

    #[test]
    fn assigned_rewrite_drops_old_adds_new_dedup() {
        let ids = Some(vec!["chorus_11".to_string(), "chorus_12".to_string()]);
        let out = rewrite_assigned(ids, "chorus_11", "chorus_13");
        assert_eq!(out, vec!["chorus_12".to_string(), "chorus_13".to_string()]);
        // New already present → no duplicate.
        let out2 = rewrite_assigned(Some(out), "chorus_12", "chorus_13");
        assert_eq!(out2, vec!["chorus_13".to_string()]);
        // Empty input → just the new id.
        assert_eq!(
            rewrite_assigned(None, "old", "new"),
            vec!["new".to_string()]
        );
    }

    #[test]
    fn staff_group_fields_only_when_listed() {
        let g = Group {
            id: Some("chorus_11".into()),
            admin_ids: Some(vec!["u1".into(), "u2".into()]),
            admin_names: Some(vec!["أ".into(), "ب".into()]),
            servant_ids: Some(vec!["u3".into()]),
            servant_names: Some(vec!["ج".into()]),
            ..Group::default()
        };
        // u1 is an admin (not a servant) → only admin fields rewrite.
        let f = staff_group_fields(&g, "u1", "أ");
        let map = f.as_object().unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map["adminIds"], serde_json::json!(["u2"]));
        assert_eq!(map["adminNames"], serde_json::json!(["ب"]));
        // u3 is a servant only.
        let f2 = staff_group_fields(&g, "u3", "ج");
        assert_eq!(f2.as_object().unwrap().len(), 2);
        // u4 is neither → empty (no group write at all).
        let f3 = staff_group_fields(&g, "u4", "د");
        assert!(f3.as_object().unwrap().is_empty());
    }

    #[test]
    fn staff_check_covers_assistant_and_chorus_admin_only() {
        let is_staff_of = |role| {
            is_staff(&User {
                role: Some(role),
                ..User::default()
            })
        };
        assert!(!is_staff_of(Role::Deacon));
        assert!(!is_staff_of(Role::Parent));
        assert!(!is_staff_of(Role::Admin));
        assert!(is_staff_of(Role::Assistant));
        assert!(is_staff_of(Role::ChorusAdmin));
    }
}
