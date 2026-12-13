//! # stmary-core
//!
//! Pure domain core for **تطبيق الشمامسة** (StMary Deacons Choir Management
//! System) — the Rust rebuild per `docs/RUST_REBUILD_PLAN.md` (v2.1-FINAL §1.2).
//!
//! Contract:
//! - pure functions + data only: **no I/O, no async, no clock, no platform deps**
//!   (compiles on host **and** `wasm32-unknown-unknown`);
//! - Firestore conventions are byte-compatible with the live React app
//!   (`docs/APP_INVENTORY.md` §4): camelCase fields, `#[serde(default)]` +
//!   `Option` everywhere so legacy documents never fail a read;
//! - the gamification catalog (12 levels / 12 badges / ranks / streaks) is a
//!   **verbatim port** of the live `src/lib/gamification.ts` (§9.1);
//! - `ids.rs` builds ONLY the five deterministic doc-id conventions (§5.1).
//!
//! Module map:
//! - [`roles`] — `Role`/`Action` enums + the `can(role, action)` permission matrix.
//! - [`gamification`] — levels, badges, ranks, streaks, XP math.
//! - [`timeutil`] — pure date/week/month keys + Coptic seasonal theming.
//! - [`ids`] — the five deterministic Firestore doc-id builders.
//! - [`assign`] — khorus staff-assignment planning (§6 `assign_khorus_staff`).
//! - [`points`] — pure award/revert planning (`AwardPlan`/`RevertPlan`, §5.2).
//! - [`translit`] — ported Arabic→ASCII dictionary (~80 Coptic names) + fallback.
//! - [`passwords`] — seeded random readable passwords (10-char alnum / 6-digit).
//! - [`csv`] — UTF-8 BOM CSV + tab-separated paste parsing (quote handling).
//! - [`strings`] — shared Arabic UI strings (months, weekdays, roles, verbs).
//! - [`validate`] — username/email/phone/name sanity (`@deacons-app.local`).
//! - [`model`] — typed Firestore document shapes for every collection.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::todo,
        clippy::unimplemented
    )
)]

pub mod assign;
pub mod csv;
pub mod gamification;
pub mod ids;
pub mod model;
pub mod passwords;
pub mod points;
pub mod roles;
pub mod strings;
pub mod timeutil;
pub mod translit;
pub mod validate;
