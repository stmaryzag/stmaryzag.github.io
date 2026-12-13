//! Custom hash router (plan §3.4 fallback — MANDATORY per preflight note 1:
//! `leptos_router` 0.8 stable has no hash routing).
//!
//! `hashchange` → [`RwSignal<Route>`], with param/query extraction
//! (`/quizzes/:quizId`, `?add=1`, `?userId=`, `#/demo?role=`), route guard
//! helpers for stage C, an active-link helper, initial-load resolution and a
//! 404 fallback view. Route table = plan §7 / APP_INVENTORY §2.

use std::sync::Arc;

mod render;
use render::render;

use leptos::prelude::*;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::window;

use stmary_core::model::user::User;
use stmary_core::roles::{can, Action, Role};

/// All §7 routes + `#/demo` (demo login) + 404.
#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    Login,
    Home {
        add: bool,
    },
    Notifications,
    Profile {
        user_id: Option<String>,
    },
    Study,
    Quizzes,
    /// `/quizzes/create` (+ the live edit deep-link `?edit=<id>`).
    QuizCreate {
        edit: Option<String>,
    },
    QuizTake {
        quiz_id: String,
    },
    QuizResults {
        quiz_id: String,
    },
    AdminAttendance,
    /// `/admin/users` (+ the D1a deep-links `?add=1` / `?edit=<id>` — §3.4).
    AdminUsers {
        add: bool,
        edit: Option<String>,
    },
    AdminRequests,
    AdminSubscriptions,
    AdminPoints,
    AdminNotifications,
    AdminGroups,
    AdminActivities,
    AdminLevels,
    AdminTeams,
    AdminAreas,
    AdminCompetitions,
    AdminChorus,
    AdminHallOfFame,
    AdminAfetqad,
    AdminReports,
    DemoLogin {
        role: Option<String>,
    },
    /// Dev-only style guide (plan §12 B2) — NOT in nav, not route-guarded.
    DemoKit,
    NotFound,
}

/// `/admin/*` guard: admin | assistant | chorus_admin (core permission matrix).
pub fn admin_access(user: Option<&User>) -> bool {
    match user.map(|u| u.role) {
        Some(Some(role)) => can(role, Action::EnterAdminArea),
        _ => false,
    }
}

/// `/home` role dispatch (plan §4): which dashboard a role lands on.
pub fn dashboard_hint(role: Role) -> &'static str {
    match role {
        Role::Admin => "لوحة المدير (AdminDashboard)",
        Role::ChorusAdmin => "لوحة الخورس (ChorusAdminDashboard)",
        Role::Assistant => "لوحة الخادم (AssistantDashboard)",
        Role::Deacon => "لوحة الشماس (DeaconDashboard)",
        Role::Parent => "لوحة ولي الأمر (ParentDashboard)",
    }
}

fn current_hash() -> String {
    window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (k.to_string(), v.to_string()),
            None => (pair.to_string(), String::new()),
        })
        .collect()
}

fn query_val(query: &[(String, String)], key: &str) -> Option<String> {
    query.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// Parses a raw `location.hash` (e.g. `#/quizzes/q1/results?x=1`).
pub fn parse_hash(hash: &str) -> Route {
    let no_hash = hash.strip_prefix('#').unwrap_or(hash);
    let (path, query) = match no_hash.split_once('?') {
        Some((p, q)) => (p, q),
        None => (no_hash, ""),
    };
    let q = parse_query(query);
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match segs.as_slice() {
        [] => Route::Home {
            add: query_val(&q, "add").as_deref() == Some("1"),
        },
        ["login"] => Route::Login,
        ["demo"] => Route::DemoLogin {
            role: query_val(&q, "role"),
        },
        ["demo", "kit"] => Route::DemoKit,
        ["notifications"] => Route::Notifications,
        ["profile"] => Route::Profile {
            user_id: query_val(&q, "userId"),
        },
        ["study"] => Route::Study,
        ["quizzes"] => Route::Quizzes,
        ["quizzes", "create"] => Route::QuizCreate {
            edit: query_val(&q, "edit"),
        },
        ["quizzes", id] => Route::QuizTake {
            quiz_id: (*id).to_string(),
        },
        ["quizzes", id, "results"] => Route::QuizResults {
            quiz_id: (*id).to_string(),
        },
        ["admin", "attendance"] => Route::AdminAttendance,
        ["admin", "users"] => Route::AdminUsers {
            add: query_val(&q, "add").as_deref() == Some("1"),
            edit: query_val(&q, "edit"),
        },
        ["admin", "requests"] => Route::AdminRequests,
        ["admin", "subscriptions"] => Route::AdminSubscriptions,
        ["admin", "points"] => Route::AdminPoints,
        ["admin", "notifications"] => Route::AdminNotifications,
        ["admin", "groups"] => Route::AdminGroups,
        ["admin", "activities"] => Route::AdminActivities,
        ["admin", "levels"] => Route::AdminLevels,
        ["admin", "teams"] => Route::AdminTeams,
        ["admin", "areas"] => Route::AdminAreas,
        ["admin", "competitions"] => Route::AdminCompetitions,
        ["admin", "chorus"] => Route::AdminChorus,
        ["admin", "hall-of-fame"] => Route::AdminHallOfFame,
        ["admin", "afetqad"] => Route::AdminAfetqad,
        ["admin", "reports"] => Route::AdminReports,
        _ => Route::NotFound,
    }
}

impl Route {
    /// Canonical path (no query) — used for active-link comparison.
    pub fn path(&self) -> String {
        match self {
            Route::Login => "/login".into(),
            Route::Home { .. } => "/".into(),
            Route::Notifications => "/notifications".into(),
            Route::Profile { .. } => "/profile".into(),
            Route::Study => "/study".into(),
            Route::Quizzes => "/quizzes".into(),
            Route::QuizCreate { .. } => "/quizzes/create".into(),
            Route::QuizTake { quiz_id } => format!("/quizzes/{quiz_id}"),
            Route::QuizResults { quiz_id } => format!("/quizzes/{quiz_id}/results"),
            Route::AdminAttendance => "/admin/attendance".into(),
            Route::AdminUsers { .. } => "/admin/users".into(),
            Route::AdminRequests => "/admin/requests".into(),
            Route::AdminSubscriptions => "/admin/subscriptions".into(),
            Route::AdminPoints => "/admin/points".into(),
            Route::AdminNotifications => "/admin/notifications".into(),
            Route::AdminGroups => "/admin/groups".into(),
            Route::AdminActivities => "/admin/activities".into(),
            Route::AdminLevels => "/admin/levels".into(),
            Route::AdminTeams => "/admin/teams".into(),
            Route::AdminAreas => "/admin/areas".into(),
            Route::AdminCompetitions => "/admin/competitions".into(),
            Route::AdminChorus => "/admin/chorus".into(),
            Route::AdminHallOfFame => "/admin/hall-of-fame".into(),
            Route::AdminAfetqad => "/admin/afetqad".into(),
            Route::AdminReports => "/admin/reports".into(),
            Route::DemoLogin { .. } => "/demo".into(),
            Route::DemoKit => "/demo/kit".into(),
            Route::NotFound => "/404".into(),
        }
    }

    /// Arabic page title (AppLayout `PAGE_TITLES` verbatim).
    pub fn title(&self) -> &'static str {
        match self {
            Route::Login => "تسجيل الدخول",
            Route::Home { .. } => "الرئيسية",
            Route::Notifications => "الإشعارات",
            Route::Profile { .. } => "حسابي",
            Route::Study => "المواد الدراسية",
            Route::Quizzes
            | Route::QuizCreate { .. }
            | Route::QuizTake { .. }
            | Route::QuizResults { .. } => "الاختبارات",
            Route::AdminAttendance => "الحضور السريع",
            Route::AdminUsers { .. } => "الشمامسة",
            Route::AdminRequests => "الطلبات",
            Route::AdminSubscriptions => "الاشتراكات",
            Route::AdminPoints => "النقاط",
            Route::AdminNotifications => "إرسال الإشعارات",
            Route::AdminGroups => "الخوارس",
            Route::AdminActivities => "الأنشطة",
            Route::AdminLevels => "المستويات",
            Route::AdminTeams => "الفرق",
            Route::AdminAreas => "المناطق",
            Route::AdminCompetitions => "المسابقات",
            Route::AdminChorus => "لوحة الخورس",
            Route::AdminHallOfFame => "قاعة الشرف",
            Route::AdminAfetqad => "أفإقاد",
            Route::AdminReports => "التقارير",
            Route::DemoLogin { .. } => "وضع التجربة",
            Route::DemoKit => "دليل المكونات",
            Route::NotFound => "صفحة غير موجودة",
        }
    }

    /// True for the collapsible admin sub-section (not the two top-level
    /// admin items — AppLayout `ADMIN_TOP_PATHS`).
    pub fn admin_sub_active(&self) -> bool {
        matches!(
            self,
            Route::AdminUsers { .. }
                | Route::AdminRequests
                | Route::AdminSubscriptions
                | Route::AdminPoints
                | Route::AdminNotifications
                | Route::AdminGroups
                | Route::AdminActivities
                | Route::AdminLevels
                | Route::AdminTeams
                | Route::AdminAreas
                | Route::AdminCompetitions
                | Route::AdminAfetqad
                | Route::AdminHallOfFame
                | Route::AdminReports
        )
    }
}

/// Shared router context: the route signal + a `navigate(path)` helper.
/// `Send + Sync` so it can be captured inside reactive view closures.
#[derive(Clone)]
pub struct RouterCtx {
    pub route: RwSignal<Route>,
    go: Arc<dyn Fn(&str) + Send + Sync>,
}

impl RouterCtx {
    /// Creates the route signal, installs the `hashchange` listener
    /// (app-lifetime, preflight note 4) and resolves the initial load.
    pub fn install() -> Self {
        let route: RwSignal<Route> = RwSignal::new(parse_hash(&current_hash()));
        let sig = route;
        let cb: Closure<dyn Fn()> = Closure::new(move || sig.set(parse_hash(&current_hash())));
        if let Some(w) = window() {
            let _ = w.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
        }
        cb.forget();
        let go = Arc::new(move |path: &str| {
            if let Some(w) = window() {
                let _ = w.location().set_hash(path);
            }
        });
        RouterCtx { route, go }
    }

    /// Navigates to a path (e.g. `/login`) — sets `location.hash`.
    pub fn navigate(&self, path: &str) {
        (self.go)(path)
    }

    /// Active-link helper: `/` matches only the home route; other paths match
    /// exactly (live `isItemActive` semantics).
    pub fn is_active(&self, path: &str) -> bool {
        if path == "/" {
            matches!(self.route.get(), Route::Home { .. })
        } else {
            self.route.get().path() == path
        }
    }
}

/// The root router view: full-screen pages (login/demo/404) render bare; all
/// other §7 routes render inside the nav shell (stage C replaces the stubs).
#[component]
pub fn Router() -> impl IntoView {
    let ctx: RouterCtx = expect_context();
    let route = ctx.route;
    view! { <div class="router-root">{move || render(route.get())}</div> }
}
