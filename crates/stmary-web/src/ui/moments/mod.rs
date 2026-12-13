//! Moment overlays (plan §9.3 emotional scripts, shipped as kit parts):
//! `RankUpMoment` (§9.2 a — 2.5s golden ceremony) + `WelcomeMoment`
//! (first-login hero + first-badge teaser).

pub mod rank_up;
pub mod welcome;

pub use rank_up::RankUpMoment;
pub use welcome::WelcomeMoment;
