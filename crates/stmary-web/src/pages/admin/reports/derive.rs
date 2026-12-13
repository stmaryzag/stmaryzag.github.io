//! Reports derivations (plan §7 `/admin/reports`): the two monthly report
//! tables — per-deacon (points summed from `points_log`, attendance counts
//! per activity from `attendance_records`, subscription paid flag) and
//! per-activity monthly totals (present count + points granted).

use std::collections::HashMap;

use leptos::prelude::*;

use stmary_core::model::activity::ActivityType;
use stmary_core::model::user::User;

use super::state::RepState;

/// One per-deacon row of the monthly report.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DeaconRow {
    pub user: User,
    /// Summed `points_log` points of the month.
    pub points: i64,
    /// `(activity name, present count)` pairs (activity order).
    pub per_activity: Vec<(String, i64)>,
    /// Total attendance records of the month.
    pub total_attendance: i64,
    /// Subscription paid this month.
    pub sub_paid: bool,
}

/// One per-activity row of the monthly totals report.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActivityRow {
    pub activity: ActivityType,
    /// Attendance records of the month for this activity.
    pub present_count: i64,
    /// Points granted this month for this activity (points_log rows).
    pub points_granted: i64,
}

fn points_sum_by_deacon(state: &RepState) -> HashMap<String, i64> {
    let mut sums: HashMap<String, i64> = HashMap::new();
    for doc in state.points.get().iter() {
        let Some(deacon_id) = doc.get("deaconId").and_then(|v| v.as_str()) else {
            continue;
        };
        let pts = doc.get("points").and_then(|v| v.as_i64()).unwrap_or(0);
        *sums.entry(deacon_id.to_string()).or_insert(0) += pts;
    }
    sums
}

/// `(deacon_id, activity_id) -> count` from the month's attendance records.
fn attendance_counts(state: &RepState) -> HashMap<(String, String), i64> {
    let mut counts: HashMap<(String, String), i64> = HashMap::new();
    for doc in state.attendance.get().iter() {
        let (Some(deacon_id), Some(activity_id)) = (
            doc.get("deaconId").and_then(|v| v.as_str()),
            doc.get("activityTypeId").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        *counts
            .entry((deacon_id.to_string(), activity_id.to_string()))
            .or_insert(0) += 1;
    }
    counts
}

/// The per-deacon rows of the month (deacon order, attendance-count fallback
/// for missing ids — legacy docs tolerate).
pub(crate) fn deacon_rows(state: &RepState) -> Vec<DeaconRow> {
    let sums = points_sum_by_deacon(state);
    let counts = attendance_counts(state);
    let activities = state.activities.get();
    state
        .deacons
        .get()
        .into_iter()
        .map(|user| {
            let uid = user.id.clone().unwrap_or_default();
            let per_activity: Vec<(String, i64)> = activities
                .iter()
                .map(|a| {
                    let aid = a.id.clone().unwrap_or_default();
                    let n = counts.get(&(uid.clone(), aid)).copied().unwrap_or(0);
                    (a.name.clone().unwrap_or_else(|| "نشاط".into()), n)
                })
                .collect();
            let total_attendance: i64 = per_activity.iter().map(|(_, n)| n).sum();
            let sub_paid =
                state.subs.get().iter().any(|s| {
                    s.deacon_id.as_deref() == Some(uid.as_str()) && s.paid.unwrap_or(false)
                });
            DeaconRow {
                points: sums.get(&uid).copied().unwrap_or(0),
                user,
                per_activity,
                total_attendance,
                sub_paid,
            }
        })
        .collect()
}

/// The per-activity rows of the month (activity order). `points_granted` sums
/// the month's `points_log` rows of that activity.
pub(crate) fn activity_rows(state: &RepState) -> Vec<ActivityRow> {
    let mut granted: HashMap<String, i64> = HashMap::new();
    for doc in state.points.get().iter() {
        let Some(aid) = doc.get("activityTypeId").and_then(|v| v.as_str()) else {
            continue;
        };
        let pts = doc.get("points").and_then(|v| v.as_i64()).unwrap_or(0);
        *granted.entry(aid.to_string()).or_insert(0) += pts;
    }
    let counts = attendance_counts(state);
    state
        .activities
        .get()
        .into_iter()
        .map(|activity| {
            let aid = activity.id.clone().unwrap_or_default();
            let present_count: i64 = counts
                .iter()
                .filter(|((_, a2), _)| *a2 == aid)
                .map(|(_, n)| *n)
                .sum();
            ActivityRow {
                activity,
                present_count,
                points_granted: granted.get(&aid).copied().unwrap_or(0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig<T: Send + Sync + 'static>() -> RwSignal<Vec<T>> {
        RwSignal::new(Vec::new())
    }

    fn sample_state() -> (RepState, ActivityType, User) {
        let act = ActivityType {
            id: Some("act1".into()),
            name: Some("قداس الأحد".into()),
            default_points: Some(100),
            ..ActivityType::default()
        };
        let user = User {
            id: Some("d1".into()),
            full_name: Some("مينا".into()),
            ..User::default()
        };
        let state = RepState {
            deacons: RwSignal::new(vec![user.clone()]),
            activities: RwSignal::new(vec![act.clone()]),
            points: RwSignal::new(vec![serde_json::json!({
                "deaconId": "d1", "activityTypeId": "act1", "points": 100
            })]),
            attendance: RwSignal::new(vec![serde_json::json!({
                "deaconId": "d1", "activityTypeId": "act1", "monthKey": "2026-01"
            })]),
            subs: RwSignal::new(vec![stmary_core::model::activity::Subscription {
                deacon_id: Some("d1".into()),
                paid: Some(true),
                ..Default::default()
            }]),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(true),
        };
        (state, act, user)
    }

    #[test]
    fn deacon_row_sums_points_attendance_sub() {
        let (state, _act, user) = sample_state();
        let rows = deacon_rows(&state);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].points, 100);
        assert_eq!(rows[0].per_activity, vec![("قداس الأحد".to_string(), 1)]);
        assert_eq!(rows[0].total_attendance, 1);
        assert!(rows[0].sub_paid);
        assert_eq!(rows[0].user, user);
    }

    #[test]
    fn activity_row_totals() {
        let (state, act, _) = sample_state();
        let rows = activity_rows(&state);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].activity, act);
        assert_eq!(rows[0].present_count, 1);
        assert_eq!(rows[0].points_granted, 100);
    }

    #[test]
    fn empty_state_yields_nothing() {
        let state = RepState {
            deacons: sig(),
            activities: sig(),
            points: sig(),
            attendance: sig(),
            subs: sig(),
            error: RwSignal::new(String::new()),
            loaded: RwSignal::new(false),
        };
        assert!(deacon_rows(&state).is_empty());
        assert!(activity_rows(&state).is_empty());
    }
}
