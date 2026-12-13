//! Afetqad (weekly calling) computations (plan §7 `/admin/afetqad`): the
//! Friday weekKey math + Arabic week-range label, the absentees auto-import
//! and the algorithmic 3-per-caller distribution (pure, injected randomness →
//! deterministic tests) + the distribution write. The week bookkeeping and
//! reward writes live in `weeks.rs` / `reward.rs` (budget split).

use leptos::prelude::*;

use stmary_core::model::afteqad::AfetqadAssignment;
use stmary_core::model::user::User;
use stmary_core::timeutil::{add_days, liturgical_week_key, MONTH_NAMES_AR};

use crate::interop::{self, InteropError};

use super::weeks::clear_week;

/// Default call reward (system-settings fallback — live helper).
pub(crate) const DEFAULT_CALL_POINTS: i64 = 50;

/// The per-khorus afteqad call points (group settings → default 50).
pub(crate) fn afq_points(groups: &crate::store::group::GroupStore) -> i64 {
    let gid = groups.active_group_id.get_untracked();
    groups
        .find_untracked(&gid)
        .and_then(|g| g.settings)
        .and_then(|s| s.afteqad_call_points)
        .filter(|p| *p > 0)
        .unwrap_or(DEFAULT_CALL_POINTS)
}

/// Today's Friday-based liturgical week key (the only clock the web layer has).
pub(crate) fn current_week_key() -> String {
    let d = js_sys::Date::new_0();
    let today = format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    );
    liturgical_week_key(&today).unwrap_or(today)
}

/// Previous liturgical week key (Friday − 7 days).
pub(crate) fn previous_week_key(week_key: &str) -> String {
    add_days(week_key, -7).unwrap_or_else(|| week_key.to_string())
}

/// Arabic day-month label of a "YYYY-MM-DD" (e.g. "4 سبتمبر 2026") — the
/// live `toLocaleDateString` shape (`day: 'numeric'` — NO leading zero).
fn day_month_ar(date: &str) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    let (d, m, y) = match parts.as_slice() {
        [y, m, d] => (*d, *m, *y),
        _ => return date.to_string(),
    };
    let month = m
        .parse::<usize>()
        .ok()
        .and_then(|i| MONTH_NAMES_AR.get(i.saturating_sub(1)))
        .copied()
        .unwrap_or(m);
    // `day: 'numeric'` — strip the zero padding of the stored key.
    let day = d
        .parse::<u32>()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| d.to_string());
    format!("{day} {month} {y}")
}

/// «دورة الافتقاد» range label (live `getLiturgicalWeekRange` wording).
pub(crate) fn week_range_label(week_key: &str) -> String {
    let end = add_days(week_key, 7).unwrap_or_else(|| week_key.to_string());
    format!(
        "دورة الافتقاد: الجمعة {} ⬅️ الجمعة {}",
        day_month_ar(week_key),
        day_month_ar(&end)
    )
}

/// The caller id of an assignment (binding `deaconId` first, legacy
/// `callerId` tolerated — APP_INVENTORY §4).
pub(crate) fn caller_of(a: &AfetqadAssignment) -> String {
    a.deacon_id
        .clone()
        .or_else(|| a.caller_id.clone())
        .unwrap_or_default()
}

/// Auto-imports the absentees: the deacons missing from the latest recorded
/// attendance date of the khorus (live `handleAutoImportAbsentees`).
pub(crate) async fn auto_import_absentees(
    gid: &str,
    deacons: &[User],
) -> Result<Vec<String>, InteropError> {
    let records = interop::get(
        "attendance_records",
        serde_json::json!({
            "wheres": [["groupId", "==", gid]],
            "orderBy": ["date", "desc"],
            "limit": 200
        }),
    )
    .await?;
    let latest_date = records
        .first()
        .and_then(|d| d.data.get("date"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.get(0..10))
        .unwrap_or_default()
        .to_string();
    if latest_date.is_empty() {
        return Err(InteropError::new(
            "afetqad/no-attendance",
            "لم يتم العثور على سجلات حضور سابقة للاستيراد منها في هذا الخورس.",
        ));
    }
    let attended: Vec<String> = records
        .iter()
        .filter_map(|d| {
            let same_day = d
                .data
                .get("date")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.starts_with(&latest_date));
            if same_day {
                d.data
                    .get("deaconId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            } else {
                None
            }
        })
        .collect();
    Ok(deacons
        .iter()
        .filter_map(|d| d.id.clone())
        .filter(|id| !attended.contains(id))
        .collect())
}

/// The pure distribution planner (live `runAlgorithm` port): every caller
/// gets `min(3, N-1)` targets; absent targets receive up to `min(6, N-1)`
/// calls (priority); the best attempt (lowest penalty) wins. `rand01` is the
/// injected shuffle randomness (web supplies real entropy; tests fix it).
pub(crate) fn plan_distribution(
    deacon_ids: &[String],
    absent_ids: &[String],
    rand01: &mut dyn FnMut() -> f64,
) -> Vec<(String, String, bool)> {
    let n = deacon_ids.len();
    if n < 2 {
        return Vec::new();
    }
    let tasks_per_caller = 3.min(n - 1);
    let absent: Vec<String> = deacon_ids
        .iter()
        .filter(|id| absent_ids.contains(*id))
        .cloned()
        .collect();
    let capacity = |id: &str| {
        if absent.iter().any(|a| a == id) {
            6.min(n - 1)
        } else {
            3.min(n - 1)
        }
    };
    // Best attempt so far: caller → targets.
    let mut best: Option<Vec<(String, Vec<String>)>> = None;
    let mut best_penalty = i64::MAX;
    for _ in 0..200 {
        let mut shuffled_callers: Vec<String> = deacon_ids.to_vec();
        shuffle(&mut shuffled_callers, rand01);
        let mut absent_shuffled = absent.clone();
        shuffle(&mut absent_shuffled, rand01);
        let mut assignments: Vec<(String, Vec<String>)> = deacon_ids
            .iter()
            .map(|id| (id.clone(), Vec::new()))
            .collect();
        let mut incoming: Vec<(String, i64)> =
            deacon_ids.iter().map(|id| (id.clone(), 0)).collect();
        let assigned_of = |asg: &[(String, Vec<String>)], caller: &str| {
            asg.iter()
                .find(|(c, _)| c == caller)
                .map(|(_, list)| list.clone())
                .unwrap_or_default()
        };
        let incoming_of = |inc: &[(String, i64)], target: &str| {
            inc.iter()
                .find(|(t, _)| t == target)
                .map(|(_, c)| *c)
                .unwrap_or(0)
        };
        // Phase 1: fill absent targets first (priority capacity).
        for target in absent_shuffled.iter() {
            let needed = capacity(target);
            let mut callers = shuffled_callers.clone();
            callers.sort_by_key(|c| assigned_of(&assignments, c).len());
            for caller in callers {
                if incoming_of(&incoming, target) >= needed as i64 {
                    break;
                }
                let list = assigned_of(&assignments, &caller);
                if caller.as_str() != target.as_str()
                    && list.len() < tasks_per_caller
                    && !list.contains(target)
                {
                    push_assignment(&mut assignments, &caller, target);
                    bump_incoming(&mut incoming, target);
                }
            }
        }
        // Phase 2: top up every caller to tasks_per_caller (under-capacity
        // targets first).
        for caller in shuffled_callers.iter() {
            while assigned_of(&assignments, caller).len() < tasks_per_caller {
                let candidates: Vec<String> = deacon_ids
                    .iter()
                    .filter(|t| *t != caller && !assigned_of(&assignments, caller).contains(t))
                    .cloned()
                    .collect();
                let chosen = candidates
                    .iter()
                    .min_by_key(|t| incoming_of(&incoming, t) - capacity(t) as i64);
                let Some(chosen) = chosen.cloned() else {
                    break;
                };
                push_assignment(&mut assignments, caller, &chosen);
                bump_incoming(&mut incoming, &chosen);
            }
        }
        // Penalty: caller shortages + target capacity misses.
        let mut penalty = 0i64;
        for id in deacon_ids {
            let count = assigned_of(&assignments, id).len() as i64;
            penalty += (tasks_per_caller as i64 - count) * 100;
            let target_diff = (incoming_of(&incoming, id) - capacity(id) as i64).abs();
            penalty += target_diff * 5;
        }
        if penalty < best_penalty {
            best_penalty = penalty;
            best = Some(assignments);
            if penalty == 0 {
                break;
            }
        }
    }
    // Flatten AFTER the loop (the `capacity` borrow of `absent` ends here)
    // tagging each target with its priority flag.
    let mut out: Vec<(String, String, bool)> = Vec::new();
    for (caller, targets) in best.unwrap_or_default() {
        for target in targets {
            let is_absent = absent.contains(&target);
            out.push((caller.clone(), target, is_absent));
        }
    }
    out
}

fn push_assignment(assignments: &mut [(String, Vec<String>)], caller: &str, target: &str) {
    if let Some((_, list)) = assignments.iter_mut().find(|(c, _)| c == caller) {
        list.push(target.to_string());
    }
}

fn bump_incoming(incoming: &mut [(String, i64)], target: &str) {
    if let Some((_, c)) = incoming.iter_mut().find(|(t, _)| t == target) {
        *c += 1;
    }
}

/// Fisher-Yates with an injected `rand01`.
fn shuffle(list: &mut [String], rand01: &mut dyn FnMut() -> f64) {
    for i in (1..list.len()).rev() {
        let j = (rand01() * (i + 1) as f64) as usize;
        list.swap(i, j.min(i));
    }
}

/// Runs the distribution: plan → replace the week's assignments.
pub(crate) async fn run_distribution(
    gid: &str,
    week_key: &str,
    deacons: &[User],
    absent_ids: &[String],
    rand01: &mut dyn FnMut() -> f64,
) -> Result<usize, InteropError> {
    let ids: Vec<String> = deacons.iter().filter_map(|d| d.id.clone()).collect();
    let plan = plan_distribution(&ids, absent_ids, rand01);
    if plan.is_empty() {
        return Err(InteropError::new(
            "afetqad/no-solution",
            "تعذر إيجاد حل توزيع متوازن",
        ));
    }
    clear_week(gid, week_key).await?;
    let now = interop::now_iso();
    for (caller, target, priority) in plan.iter() {
        interop::add_doc(
            "afetqad_assignments",
            serde_json::json!({
                "deaconId": caller,
                "callerId": caller,
                "targetId": target,
                "weekKey": week_key,
                "priority": priority,
                "status": "pending",
                "completed": false,
                "completedAt": null,
                "callNotes": null,
                "groupId": gid,
                "createdAt": now,
            }),
        )
        .await?;
    }
    Ok(plan.len())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn week_key_math() {
        assert_eq!(previous_week_key("2026-01-02"), "2025-12-26");
        assert_eq!(previous_week_key("2025-12-26"), "2025-12-19");
        // Year boundary + malformed input pass-through.
        assert_eq!(previous_week_key("2026-01-01"), "2025-12-25");
        assert_eq!(previous_week_key("bad"), "bad");
    }

    #[test]
    fn week_range_label_arabic() {
        let label = week_range_label("2026-01-02");
        assert!(label.contains("دورة الافتقاد"));
        assert!(label.contains("الجمعة 2 يناير 2026"));
        assert!(label.contains("الجمعة 9 يناير 2026"));
    }

    #[test]
    fn caller_resolution_prefers_binding_field() {
        let a = AfetqadAssignment {
            deacon_id: Some("binding".into()),
            caller_id: Some("legacy".into()),
            ..Default::default()
        };
        assert_eq!(caller_of(&a), "binding");
        let b = AfetqadAssignment {
            caller_id: Some("legacy".into()),
            ..Default::default()
        };
        assert_eq!(caller_of(&b), "legacy");
        assert_eq!(caller_of(&AfetqadAssignment::default()), "");
    }

    #[test]
    fn plan_distribution_balanced() {
        // 4 deacons, one absent → every caller gets 3 targets; the absent
        // target receives up to min(6, N-1)=3 calls.
        let ids: Vec<String> = (0..4).map(|i| format!("d{i}")).collect();
        let absent = vec!["d3".to_string()];
        let mut rand = || 0.42; // fixed entropy — deterministic
        let plan = plan_distribution(&ids, &absent, &mut rand);
        assert!(!plan.is_empty());
        // Exactly one caller per task and no self-calls.
        for (caller, target, _) in plan.iter() {
            assert_ne!(caller, target);
            assert!(ids.contains(caller));
            assert!(ids.contains(target));
        }
        // Every caller has exactly min(3, N-1) = 3 tasks.
        for id in ids.iter() {
            let count = plan.iter().filter(|(c, _, _)| c == id).count();
            assert_eq!(count, 3);
        }
        // The absent deacon is a PRIORITY target (flagged).
        assert!(plan.iter().any(|(_, t, p)| t == "d3" && *p));
        // Each pair appears at most once.
        let mut pairs: Vec<(String, String)> = plan
            .iter()
            .map(|(c, t, _)| (c.clone(), t.clone()))
            .collect();
        pairs.sort();
        pairs.dedup();
        assert_eq!(pairs.len(), plan.len());
    }

    #[test]
    fn plan_distribution_needs_two_deacons() {
        let ids = vec!["only".to_string()];
        assert!(plan_distribution(&ids, &[], &mut || 0.5).is_empty());
    }
}
