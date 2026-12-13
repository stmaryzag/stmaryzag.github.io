//! Dashboard pages (plan §7 "dashboards" row). Stage C1: the deacon
//! dashboard (`deacon.rs` + `deacon/` sub-tab files) + the shared
//! notification helper. Stage C2: the parent dashboard (`parent.rs` +
//! `parent/` sub-files). Stage D1a: the simplified AdminDashboard
//! (`admin.rs` + `admin/` sub-files) including the member-transfer feature.
//! Assistant/ChorusAdmin dashboards land in D2.

pub mod admin;
pub mod assistant;
pub mod chorus_admin;
pub mod deacon;
pub mod notify;
pub mod parent;
