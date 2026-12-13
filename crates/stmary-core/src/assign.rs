//! Khorus staff assignment — plan §6: ONE pure planning fn
//! (`assign_khorus_staff`) used by BOTH UIs (ManageGroups editor + the
//! ChorusAdminDashboard servants tab). Given the group's current doc + the
//! full staff user docs, it computes the atomic batch: the group's
//! `adminIds/servantIds` + denormalized `adminNames/servantNames`, and every
//! affected user's `assignedGroupIds` / `adminOfGroupIds`. The web layer
//! executes the returned ops through `interop::batch` (unification of the
//! live divergent paths — DIFFERENCES.md §staff-assign).

use serde::{Deserialize, Serialize};

use crate::model::group::Group;
use crate::model::user::User;

/// One batch write of the plan (the §3.1 shim `batch` op shape).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignOp {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub path: String,
    pub data: serde_json::Value,
    pub merge: bool,
}

/// The full assignment plan: the group doc update + per-user updates.
#[derive(Debug, Clone, PartialEq)]
pub struct AssignPlan {
    /// `groups/{gid}` field set (merge).
    pub group: AssignOp,
    /// `users/{uid}` field sets (merge) — empty when membership unchanged.
    pub users: Vec<AssignOp>,
}

fn names_of(ids: &[String], users: &[User]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| {
            users
                .iter()
                .find(|u| u.id.as_deref() == Some(id.as_str()))
                .map(|u| {
                    u.full_name
                        .clone()
                        .filter(|n| !n.is_empty())
                        .or_else(|| u.username.clone())
                        .unwrap_or_else(|| id.clone())
                })
        })
        .collect()
}

fn toggle(list: &[String], id: &str, add: bool) -> Vec<String> {
    let mut out: Vec<String> = list.to_vec();
    if add {
        if !out.iter().any(|x| x == id) {
            out.push(id.to_string());
        }
    } else {
        out.retain(|x| x != id);
    }
    out
}

/// Plans the assignment of `admin_ids` + `servant_ids` (the DESIRED complete
/// lists) to `group`. `users` must contain every current or desired staff
/// member's doc (the caller loads the staff role docs once).
pub fn assign_khorus_staff(
    group: &Group,
    admin_ids: &[String],
    servant_ids: &[String],
    users: &[User],
) -> AssignPlan {
    let gid = group.id.clone().unwrap_or_default();
    let admin_names = names_of(admin_ids, users);
    let servant_names = names_of(servant_ids, users);
    let group_op = AssignOp {
        kind: "set",
        path: format!("groups/{gid}"),
        data: serde_json::json!({
            "adminIds": admin_ids,
            "servantIds": servant_ids,
            "adminNames": admin_names,
            "servantNames": servant_names,
        }),
        merge: true,
    };

    let old_admins = group.admin_ids.clone().unwrap_or_default();
    let old_servants = group.servant_ids.clone().unwrap_or_default();
    let mut ops = Vec::new();
    for user in users {
        let Some(uid) = user.id.clone() else {
            continue;
        };
        let is_admin_now = admin_ids.iter().any(|x| x == &uid);
        let is_servant_now = servant_ids.iter().any(|x| x == &uid);
        let was_admin = old_admins.iter().any(|x| x == &uid);
        let was_servant = old_servants.iter().any(|x| x == &uid);
        if is_admin_now == was_admin && is_servant_now == was_servant {
            continue;
        }
        let assigned = toggle(
            &user.assigned_group_ids.clone().unwrap_or_default(),
            &gid,
            is_admin_now || is_servant_now,
        );
        let admin_of = toggle(
            &user.admin_of_group_ids.clone().unwrap_or_default(),
            &gid,
            is_admin_now,
        );
        ops.push(AssignOp {
            kind: "set",
            path: format!("users/{uid}"),
            data: serde_json::json!({
                "assignedGroupIds": assigned,
                "adminOfGroupIds": admin_of,
            }),
            merge: true,
        });
    }
    AssignPlan {
        group: group_op,
        users: ops,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, name: &str) -> User {
        User {
            id: Some(id.into()),
            full_name: Some(name.into()),
            ..User::default()
        }
    }

    fn group(admins: Vec<String>, servants: Vec<String>) -> Group {
        Group {
            id: Some("chorus_11".into()),
            admin_ids: Some(admins),
            servant_ids: Some(servants),
            ..Group::default()
        }
    }

    #[test]
    fn adds_admin_with_name_and_user_arrays() {
        let u = user("u1", "أندرو");
        let plan = assign_khorus_staff(
            &group(vec![], vec![]),
            &["u1".into()],
            &[],
            std::slice::from_ref(&u),
        );
        assert_eq!(plan.group.path, "groups/chorus_11");
        assert_eq!(plan.group.data["adminIds"], serde_json::json!(["u1"]));
        assert_eq!(plan.group.data["adminNames"], serde_json::json!(["أندرو"]));
        assert_eq!(plan.users.len(), 1);
        assert_eq!(plan.users[0].path, "users/u1");
        assert_eq!(
            plan.users[0].data["assignedGroupIds"],
            serde_json::json!(["chorus_11"])
        );
        assert_eq!(
            plan.users[0].data["adminOfGroupIds"],
            serde_json::json!(["chorus_11"])
        );
    }

    #[test]
    fn removes_servant_and_admin_membership() {
        // u1 currently servant, desired: none.
        let u = user("u1", "بيتر");
        let plan = assign_khorus_staff(
            &group(vec![], vec!["u1".into()]),
            &[],
            &[],
            std::slice::from_ref(&u),
        );
        assert_eq!(plan.group.data["servantIds"], serde_json::json!([]));
        assert_eq!(plan.users.len(), 1);
        assert_eq!(
            plan.users[0].data["assignedGroupIds"],
            serde_json::json!([])
        );
    }

    #[test]
    fn unchanged_membership_has_no_user_ops() {
        let u = user("u1", "مينا");
        let plan =
            assign_khorus_staff(&group(vec!["u1".into()], vec![]), &["u1".into()], &[], &[u]);
        assert!(plan.users.is_empty());
    }

    #[test]
    fn user_without_id_is_skipped() {
        let u = User::default();
        let plan = assign_khorus_staff(&group(vec![], vec![]), &[], &[], &[u]);
        assert!(plan.users.is_empty());
    }

    #[test]
    fn missing_user_name_falls_back_to_username() {
        let mut u = user("u9", "");
        u.username = Some("jo".into());
        let plan = assign_khorus_staff(&group(vec![], vec![]), &["u9".into()], &[], &[u]);
        assert_eq!(plan.group.data["adminNames"], serde_json::json!(["jo"]));
    }
}
