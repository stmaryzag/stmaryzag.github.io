//! BottomNav — mobile 5-item bottom nav (home, notifications w/ badge,
//! role-aware middle item, profile, المزيد) + safe-area aware (plan §7 shell
//! row / §8.4).

use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::ui::icon::{Icon, IconName};
use crate::ui::nav_items::badge_label;
use leptos::prelude::*;
use stmary_core::roles::Role;

struct BottomItem {
    label: &'static str,
    icon: IconName,
    path: &'static str,
    badge: bool,
}

fn middle_item(role: Option<Role>) -> Option<BottomItem> {
    match role {
        Some(Role::Deacon) | Some(Role::Parent) => Some(BottomItem {
            label: "الاختبارات",
            icon: IconName::Clipboard,
            path: "/quizzes",
            badge: false,
        }),
        Some(Role::Admin) | Some(Role::ChorusAdmin) | Some(Role::Assistant) => Some(BottomItem {
            label: "الحضور",
            icon: IconName::CalendarCheck,
            path: "/admin/attendance",
            badge: false,
        }),
        None => None,
    }
}

#[component]
pub fn BottomNav(
    unread: RwSignal<u32>,
    #[prop(optional)] on_more: Option<Box<dyn Fn()>>,
) -> impl IntoView {
    let ctx: RouterCtx = expect_context();
    let auth: AuthStore = expect_context();
    let more = on_more;
    view! {
        <nav class="bottom-nav" aria-label="التنقل السفلي">
            <div class="bottom-nav-inner">
                {move || {
                    let role = auth.user.get().and_then(|u| u.role);
                    let mut items: Vec<BottomItem> = vec![
                        BottomItem { label: "الرئيسية", icon: IconName::Home, path: "/", badge: false },
                        BottomItem {
                            label: "الإشعارات",
                            icon: IconName::Bell,
                            path: "/notifications",
                            badge: true,
                        },
                    ];
                    if let Some(m) = middle_item(role) {
                        items.push(m);
                    }
                    items.push(BottomItem {
                        label: "حسابي",
                        icon: IconName::User,
                        path: "/profile",
                        badge: false,
                    });
                    items
                        .into_iter()
                        .map(|item| {
                            let path = item.path;
                            let ctx_class = ctx.clone();
                            let ctx_click = ctx.clone();
                            let ctx_aria = ctx.clone();
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if ctx_class.is_active(path) {
                                            "bottom-item bottom-item-active"
                                        } else {
                                            "bottom-item"
                                        }
                                    }
                                    aria-current=move || {
                                        if ctx_aria.is_active(path) { "page" } else { "false" }
                                    }
                                    on:click=move |_| ctx_click.navigate(path)
                                >
                                    <span class="bottom-icon">
                                        <Icon name=item.icon/>
                                        {item.badge.then(|| {
                                            view! {
                                                <span class="bottom-badge pop">
                                                    {move || badge_label(unread.get())}
                                                </span>
                                            }
                                        })}
                                    </span>
                                    <span class="bottom-label">{item.label}</span>
                                </button>
                            }
                        })
                        .collect_view()
                }}
                <button
                    type="button"
                    class="bottom-item"
                    aria-label="المزيد"
                    on:click=move |_| {
                        if let Some(m) = &more {
                            m();
                        }
                    }
                >
                    <span class="bottom-icon"><Icon name=IconName::Menu/></span>
                    <span class="bottom-label">"المزيد"</span>
                </button>
            </div>
        </nav>
    }
}
