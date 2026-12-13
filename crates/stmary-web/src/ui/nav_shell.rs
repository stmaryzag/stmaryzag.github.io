//! NavShell — the §7 shell row: desktop 260px sidebar (brand, profile card,
//! role-aware nav, 3 collapsible admin groups, logout) + sticky top bar with
//! bell badge; mobile sticky header + 5-item bottom nav + slide-up full-nav
//! sheet (≤80vh) — AppLayout parity.

use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::notifications::NotificationsStore;
use crate::ui::action_sheet::ActionSheet;
use crate::ui::bell_badge::BellBadge;
use crate::ui::bottom_nav::BottomNav;
use crate::ui::icon::{Icon, IconName};
use crate::ui::nav_items::{badge_label, main_nav_items, ADMIN_SUB_GROUPS};
use leptos::prelude::*;
use stmary_core::roles::Role;

fn role_class(role: Role) -> &'static str {
    match role {
        Role::Admin => "role-admin",
        Role::ChorusAdmin => "role-chorus-admin",
        Role::Assistant => "role-assistant",
        Role::Deacon => "role-deacon",
        Role::Parent => "role-parent",
    }
}

/// Single nav button (sidebar + sheet): active state from the router.
#[component]
fn NavButton(
    path: &'static str,
    label: &'static str,
    icon: IconName,
    unread: RwSignal<u32>,
) -> impl IntoView {
    let ctx: RouterCtx = expect_context();
    let ctx_class = ctx.clone();
    let ctx_click = ctx.clone();
    let ctx_aria = ctx.clone();
    view! {
        <button
            type="button"
            class=move || {
                if ctx_class.is_active(path) { "nav-item nav-item-active" } else { "nav-item" }
            }
            aria-current=move || { if ctx_aria.is_active(path) { "page" } else { "false" } }
            on:click=move |_| ctx_click.navigate(path)
        >
            <Icon name=icon/>
            <span class="nav-label">{label}</span>
            {move || {
                (unread.get() > 0 && path == "/notifications").then(|| {
                    view! { <span class="nav-badge pop">{move || badge_label(unread.get())}</span> }
                })
            }}
        </button>
    }
}

/// Collapsible admin section (auto-open when an admin sub-route is active).
#[component]
fn AdminSection(open: RwSignal<bool>) -> impl IntoView {
    view! {
        <div class="admin-section">
            <button
                type="button"
                class=move || if open.get() { "admin-toggle open" } else { "admin-toggle" }
                aria-expanded=move || open.get()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name=IconName::Shield/>
                <span class="nav-label">"لوحة الإدارة"</span>
                <span class=move || if open.get() { "admin-chevron open" } else { "admin-chevron" }>
                    <Icon name=IconName::ChevronDown/>
                </span>
            </button>
            {move || {
                open.get().then(|| {
                    let ctx: RouterCtx = expect_context();
                    view! {
                        <div class="admin-groups">
                            {ADMIN_SUB_GROUPS.iter().map(|group| {
                                let ctx = ctx.clone();
                                view! {
                                    <div class="admin-group">
                                        <p class="admin-group-title">{group.title}</p>
                                        {group.items.iter().map(|sub| {
                                            let ctx = ctx.clone();
                                            let ctx_click = ctx.clone();
                                            let path = sub.path;
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || {
                                                        if ctx.is_active(path) { "admin-sub active" } else { "admin-sub" }
                                                    }
                                                    on:click=move |_| ctx_click.navigate(path)
                                                >
                                                    <Icon name=sub.icon/>
                                                    <span class="nav-label">{sub.label}</span>
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }
                })
            }}
        </div>
    }
}

/// The full nav list (sidebar + mobile sheet share it).
#[component]
fn FullNav(admin_open: RwSignal<bool>, unread: RwSignal<u32>) -> impl IntoView {
    let auth: AuthStore = expect_context();
    view! {
        <nav class="full-nav">
            {move || {
                let role = auth.user.get().and_then(|u| u.role);
                let admin_like = matches!(
                    role,
                    Some(Role::Admin) | Some(Role::ChorusAdmin) | Some(Role::Assistant)
                );
                let mut views: Vec<AnyView> = main_nav_items(role)
                    .into_iter()
                    .map(|item| {
                        view! {
                            <NavButton path=item.path label=item.label icon=item.icon unread=unread/>
                        }
                        .into_any()
                    })
                    .collect();
                if admin_like {
                    views.push(view! { <AdminSection open=admin_open/> }.into_any());
                }
                views
            }}
        </nav>
    }
}

/// Profile card: avatar (photo/initials), name, @username, role badge and
/// effective-group chip (khorus accent).
#[component]
fn ProfileCard(#[prop(default = false)] compact: bool) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let class = if compact {
        "profile-card compact"
    } else {
        "profile-card"
    };
    view! {
        <div class=class>
            {move || {
                let user = auth.user.get();
                let name = user.as_ref().and_then(|u| u.full_name.clone()).unwrap_or_else(|| "مستخدم".into());
                let username = user.as_ref().and_then(|u| u.username.clone()).unwrap_or_else(|| "user".into());
                let role = user.as_ref().and_then(|u| u.role).unwrap_or(Role::Deacon);
                let group = groups.effective_group(user.as_ref());
                let group_name = group.name.clone().unwrap_or_default();
                let group_color = group.color.clone().unwrap_or_else(|| "#8B5CF6".into());
                let initial = name.chars().next().unwrap_or('ش');
                view! {
                    <span class=format!("avatar {}", role_class(role))>{initial}</span>
                    <span class="profile-meta">
                        <p class="profile-name">{name}</p>
                        <p class="profile-username" dir="ltr">"@"{username}</p>
                        <span class="profile-badges">
                            <span class=format!("role-badge {}", role_class(role))>{role.label_ar()}</span>
                            <span class="group-chip" style=format!("background: {group_color}")>{group_name}</span>
                        </span>
                    </span>
                }
            }}
        </div>
    }
}

#[component]
fn LogoutButton(#[prop(default = false)] full: bool) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let router: RouterCtx = expect_context();
    let label: &str = "تسجيل الخروج";
    view! {
        <button
            type="button"
            class=if full { "logout-btn full" } else { "logout-btn" }
            aria-label=label
            on:click=move |_| {
                auth.logout();
                router.navigate("/login");
            }
        >
            <Icon name=IconName::LogOut/>
            {full.then(|| view! { <span class="nav-label">{label}</span> })}
        </button>
    }
}

/// The shell itself (desktop sidebar + top bar; mobile header + bottom nav
/// + sheet). The unread count comes from the app-lifetime
/// [`NotificationsStore`] (userId + read==false sub — plan §5.2).
#[component]
pub fn NavShell(children: Children) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let router: RouterCtx = expect_context();
    let route = router.route;
    let sheet_open: RwSignal<bool> = RwSignal::new(false);
    let admin_open: RwSignal<bool> = RwSignal::new(route.get_untracked().admin_sub_active());
    // Auto-open the admin section on admin sub-routes; close the sheet on
    // every route change (AppLayout parity).
    Effect::new(move || {
        if route.get().admin_sub_active() {
            admin_open.set(true);
        }
        sheet_open.set(false);
    });
    let unread: RwSignal<u32> = expect_context::<NotificationsStore>().unread;
    view! {
        <div class="shell">
            <aside class="shell-sidebar">
                <div class="shell-brand">
                    <span class="brand-orb" aria-hidden="true">"🕊️"</span>
                    <div>
                        <h1 class="brand-title">"تطبيق الشمامسة"</h1>
                        <p class="brand-sub">"خدمة الكنيسة الرقمية"</p>
                    </div>
                </div>
                <ProfileCard/>
                <FullNav admin_open=admin_open unread=unread/>
                <LogoutButton full=true/>
                <p class="shell-version" dir="ltr">"v0.1 · rust"</p>
            </aside>
            <div class="shell-main">
                <header class="shell-topbar">
                    <div class="topbar-title">
                        <h2>{move || route.get().title()}</h2>
                        <p class="topbar-greeting">
                            {move || greeting(auth.user.get().as_ref())}
                            {topbar_season_chip().map(|(icon, label)| {
                                view! { <span class="topbar-season">{format!("{icon} {label}")}</span> }
                            })}
                        </p>
                    </div>
                    <BellBadge count=unread/>
                </header>
                <header class="shell-mobile-header">
                    <ProfileCard compact=true/>
                    <BellBadge count=unread/>
                    <LogoutButton/>
                </header>
                <main class="shell-content">{children()}</main>
            </div>
            <BottomNav unread=unread on_more=Box::new(move || sheet_open.set(true)) />
            <ActionSheet open=sheet_open title="القائمة">
                <ProfileCard compact=true/>
                <FullNav admin_open=admin_open unread=unread/>
                <LogoutButton full=true/>
            </ActionSheet>
        </div>
    }
}

fn greeting(user: Option<&stmary_core::model::user::User>) -> String {
    user.and_then(|u| u.full_name.as_ref())
        .and_then(|n| n.split(' ').next().map(str::to_string))
        .map(|first| format!("أهلاً، {first} 👋"))
        .unwrap_or_else(|| "أهلاً 👋".into())
}

/// Seasonal feast/fast chip beside the greeting (plan §8.1 — tasteful:
/// icon + ceremonial label during seasons, nothing in ordinary time).
fn topbar_season_chip() -> Option<(&'static str, &'static str)> {
    crate::ui::season::greeting_chip(&crate::pages::dashboard::deacon::now_local_date())
}
