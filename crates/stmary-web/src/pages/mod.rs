//! Page views (plan §7 route map) — C1 shipped login + home dispatch +
//! DeaconDashboard; C2 adds the ParentDashboard + notifications + profile;
//! D1 the admin management pages; D2 the assistant/chorus dashboards,
//! FastAttendance, notifications management, the khorus editor and the
//! activities/levels/teams/areas tools. `acts/` is the shared D2 write-path
//! layer (attendance toggle + afteqad reward + push send).

pub mod acts;
pub mod admin;
pub mod dashboard;
pub mod demo_kit;
pub mod demo_kit_extra;
pub mod demo_login;
pub mod home;
pub mod login;
pub mod not_found;
pub mod notifications;
pub mod profile;
pub mod quiz;
pub mod stub;
pub mod study;
