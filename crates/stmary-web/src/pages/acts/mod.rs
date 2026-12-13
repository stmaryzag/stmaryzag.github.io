//! Shared D2 action layer: the ONE attendance write path (mark/unmark with
//! the afetqad caller reward semantics — plan §5.2 / APP_INVENTORY §7) and
//! the push-send interop (server route `/api/onesignal/push` with graceful
//! Arabic degradation — plan §3.3 / §2 #6). Used by the AssistantDashboard,
//! ChorusAdminDashboard and the FastAttendance page.

pub mod afetqad;
pub mod attendance;
pub mod push;
