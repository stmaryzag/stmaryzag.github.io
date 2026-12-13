//! ManageSubscriptions derivations (split from `subscriptions.rs` for the
//! ≤400-line budget): pure helpers over the page store — sub lookup, paid
//! status, month key, filtered list, paid/total/pct stats and the
//! group-scoped amount/points pair.

use leptos::prelude::*;

use stmary_core::model::activity::Subscription;
use stmary_core::model::user::User;

use crate::store::group::GroupStore;

use super::acts;
use super::SubsState;

/// `&Option<String>` → `&str` (empty when unset) — the search haystack
/// helper (a fn, not a closure: closure return lifetimes don't elide).
pub(crate) fn hay(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or_default()
}

/// sub lookup keyed by deaconId (live `subscriptions` map parity).
pub(crate) fn sub_of(subs: &[Subscription], deacon_id: &str) -> Option<Subscription> {
    subs.iter()
        .find(|s| s.deacon_id.as_deref() == Some(deacon_id))
        .cloned()
}

/// monthKey "YYYY-MM" of the current year/month selection.
pub(crate) fn month_key(year: i64, month: i64) -> String {
    format!("{year:04}-{month:02}")
}

/// Group-scoped amount + points (group settings → system → defaults).
pub(crate) fn amount_points(state: SubsState, groups: GroupStore) -> (i64, i64) {
    let g = groups
        .find(&groups.active_group_id.get())
        .unwrap_or_default();
    acts::scoped_amount_points(&g, state.system_points.get())
}

/// Paid status of one deacon in the loaded month docs.
pub(crate) fn is_paid(state: SubsState, deacon_id: &str) -> bool {
    sub_of(&state.subs.get(), deacon_id)
        .map(|s| s.paid.unwrap_or(false))
        .unwrap_or(false)
}

/// Paid deacons count (search-independent).
pub(crate) fn paid_count(state: SubsState) -> usize {
    state
        .deacons
        .get()
        .iter()
        .filter(|d| {
            d.id.as_deref()
                .map(|id| is_paid(state, id))
                .unwrap_or(false)
        })
        .count()
}

/// Total deacons of the active khorus.
pub(crate) fn total_deacons(state: SubsState) -> usize {
    state.deacons.get().len()
}

/// Collection percentage (0 when no deacons — paid is a subset of total).
pub(crate) fn pct(state: SubsState) -> i64 {
    let t = total_deacons(state);
    let p = paid_count(state);
    ((p * 100) / t.max(1)) as i64
}

/// Search (name / username / phones) + paid/unpaid filter.
pub(crate) fn filtered_deacons(
    state: SubsState,
    search: RwSignal<String>,
    status: RwSignal<String>,
) -> Vec<User> {
    let term = search.get().trim().to_lowercase();
    let filter = status.get();
    state
        .deacons
        .get()
        .into_iter()
        .filter(|d| {
            let paid =
                d.id.as_deref()
                    .map(|id| is_paid(state, id))
                    .unwrap_or(false);
            match filter.as_str() {
                "paid" => paid,
                "unpaid" => !paid,
                _ => true,
            }
        })
        .filter(|d| {
            if term.is_empty() {
                return true;
            }
            hay(&d.full_name).to_lowercase().contains(&term)
                || hay(&d.username).to_lowercase().contains(&term)
                || hay(&d.own_phone).contains(&term)
                || hay(&d.parent_phone).contains(&term)
        })
        .collect()
}
