//! The route → page view mapping (§7 route table).

use leptos::prelude::*;

use super::Route;

pub(super) fn render(route: Route) -> AnyView {
    match route {
        Route::Login => view! { <crate::pages::login::Login/> }.into_any(),
        Route::DemoLogin { role } => {
            view! { <crate::pages::demo_login::DemoLogin role=role/> }.into_any()
        }
        // Dev-only style guide — bare (no nav shell, no route guard).
        Route::DemoKit => view! { <crate::pages::demo_kit::DemoKit/> }.into_any(),
        Route::NotFound => view! { <crate::pages::not_found::NotFound/> }.into_any(),
        Route::Home { .. } => view! {
            <crate::layout::AppShell>
                <crate::pages::home::Home/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D2: FastAttendance (plan §7 row — one-tap optimistic grid).
        Route::AdminAttendance => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::attendance::AttendancePage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D2: notifications management (instant / scheduled / recurring).
        Route::AdminNotifications => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::notifications::NotificationsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D3: inter-khorus competitions manager (plan §7).
        Route::AdminCompetitions => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::competitions::CompetitionsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D3: hall of fame (monthly top-3).
        Route::AdminHallOfFame => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::hall_of_fame::HallOfFamePage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D3: afetqad weekly calling + home visits.
        Route::AdminAfetqad => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::afetqad::AfetqadPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D3: comprehensive monthly reports.
        Route::AdminReports => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::reports::ReportsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D2: the khorus editor (plan §6).
        Route::AdminActivities => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::activities::ActivitiesPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D2: levels / teams / areas tools (plan §7).
        Route::AdminLevels => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::levels::LevelsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminTeams => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::teams::TeamsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminAreas => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::areas::AreasPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminGroups => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::groups::GroupsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D1b: the users management page (deep-links `?add=1` / `?edit=<id>`
        // open the dialogs; the pages guard themselves — AdminRoute parity).
        Route::AdminUsers { add, edit } => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::users::UsersPage add=add edit=edit.clone()/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminRequests => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::requests::RequestsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminSubscriptions => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::subscriptions::SubscriptionsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::AdminPoints => view! {
            <crate::layout::AppShell>
                <crate::pages::admin::points::PointsPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::Notifications => view! {
            <crate::layout::AppShell>
                <crate::pages::notifications::Notifications/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // E1: the study-materials library (7 subjects + audio + CRUD).
        Route::Study => view! {
            <crate::layout::AppShell>
                <crate::pages::study::StudyPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // E1: quiz suite — manager list / builder / taker / results.
        Route::Quizzes => view! {
            <crate::layout::AppShell>
                <crate::pages::quiz::manager::QuizManagerPage/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::QuizCreate { edit } => view! {
            <crate::layout::AppShell>
                <crate::pages::quiz::builder::QuizBuilderPage edit=edit.clone()/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::QuizTake { quiz_id } => view! {
            <crate::layout::AppShell>
                <crate::pages::quiz::taker::QuizTakerPage quiz_id=quiz_id.clone()/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::QuizResults { quiz_id } => view! {
            <crate::layout::AppShell>
                <crate::pages::quiz::results::QuizResultsPage quiz_id=quiz_id.clone()/>
            </crate::layout::AppShell>
        }
        .into_any(),
        Route::Profile { user_id } => view! {
            <crate::layout::AppShell>
                <crate::pages::profile::Profile user_id=user_id/>
            </crate::layout::AppShell>
        }
        .into_any(),
        // D2: `/admin/chorus` — the 8-tab ChorusAdminDashboard (route-guarded
        // wrapper; parity-audit fix — was the `_` StubView fallback).
        Route::AdminChorus => view! {
            <crate::layout::AppShell>
                <crate::pages::dashboard::chorus_admin::ChorusAdminRoute/>
            </crate::layout::AppShell>
        }
        .into_any(),
    }
}
