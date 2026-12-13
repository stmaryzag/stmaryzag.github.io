//! Nav item tables shared by the sidebar, mobile sheet and bottom nav —
//! the §7 shell row (AppLayout parity: main nav + 3 collapsible admin
//! groups الخدمة اليومية / إعداد الخورس / أدوات إضافية).

use crate::ui::icon::IconName;
use stmary_core::roles::Role;

pub(crate) struct NavItem {
    pub label: &'static str,
    pub icon: IconName,
    pub path: &'static str,
    pub badge: bool,
}

pub(crate) struct AdminSub {
    pub label: &'static str,
    pub icon: IconName,
    pub path: &'static str,
}

pub(crate) struct AdminGroupDef {
    pub title: &'static str,
    pub items: &'static [AdminSub],
}

pub(crate) const ADMIN_SUB_GROUPS: [AdminGroupDef; 3] = [
    AdminGroupDef {
        title: "الخدمة اليومية",
        items: &[
            AdminSub {
                label: "الشمامسة",
                icon: IconName::Users,
                path: "/admin/users",
            },
            AdminSub {
                label: "الطلبات",
                icon: IconName::Clipboard,
                path: "/admin/requests",
            },
            AdminSub {
                label: "الاشتراكات",
                icon: IconName::BookOpen,
                path: "/admin/subscriptions",
            },
            AdminSub {
                label: "النقاط",
                icon: IconName::Trophy,
                path: "/admin/points",
            },
            AdminSub {
                label: "إرسال الإشعارات",
                icon: IconName::Bell,
                path: "/admin/notifications",
            },
        ],
    },
    AdminGroupDef {
        title: "إعداد الخورس",
        items: &[
            AdminSub {
                label: "الخوارس",
                icon: IconName::Layers,
                path: "/admin/groups",
            },
            AdminSub {
                label: "الأنشطة",
                icon: IconName::Sparkles,
                path: "/admin/activities",
            },
            AdminSub {
                label: "المستويات",
                icon: IconName::Crown,
                path: "/admin/levels",
            },
            AdminSub {
                label: "الفرق",
                icon: IconName::Users,
                path: "/admin/teams",
            },
            AdminSub {
                label: "المناطق",
                icon: IconName::Layers,
                path: "/admin/areas",
            },
        ],
    },
    AdminGroupDef {
        title: "أدوات إضافية",
        items: &[
            AdminSub {
                label: "المسابقات",
                icon: IconName::Trophy,
                path: "/admin/competitions",
            },
            AdminSub {
                label: "أفإقاد",
                icon: IconName::Settings,
                path: "/admin/afetqad",
            },
            AdminSub {
                label: "قاعة الشرف",
                icon: IconName::Crown,
                path: "/admin/hall-of-fame",
            },
            AdminSub {
                label: "التقارير",
                icon: IconName::Chart,
                path: "/admin/reports",
            },
        ],
    },
];

pub(crate) fn main_nav_items(role: Option<Role>) -> Vec<NavItem> {
    let deacon_like = matches!(role, Some(Role::Deacon) | Some(Role::Parent));
    let admin_like = matches!(
        role,
        Some(Role::Admin) | Some(Role::ChorusAdmin) | Some(Role::Assistant)
    );
    let mut items = vec![NavItem {
        label: "الرئيسية",
        icon: IconName::Home,
        path: "/",
        badge: false,
    }];
    if deacon_like {
        items.push(NavItem {
            label: "المواد الدراسية",
            icon: IconName::BookOpen,
            path: "/study",
            badge: false,
        });
        items.push(NavItem {
            label: "الاختبارات",
            icon: IconName::Clipboard,
            path: "/quizzes",
            badge: false,
        });
    }
    if admin_like {
        items.push(NavItem {
            label: "الحضور السريع",
            icon: IconName::CalendarCheck,
            path: "/admin/attendance",
            badge: false,
        });
    }
    if role == Some(Role::ChorusAdmin) {
        items.push(NavItem {
            label: "لوحة الخورس",
            icon: IconName::Shield,
            path: "/admin/chorus",
            badge: false,
        });
    }
    items.push(NavItem {
        label: "الإشعارات",
        icon: IconName::Bell,
        path: "/notifications",
        badge: true,
    });
    items.push(NavItem {
        label: "حسابي",
        icon: IconName::User,
        path: "/profile",
        badge: false,
    });
    items
}

/// Unread-count badge label, capped at "9+" (§7 shell row).
pub(crate) fn badge_label(count: u32) -> String {
    if count > 9 {
        "9+".to_string()
    } else {
        count.to_string()
    }
}
