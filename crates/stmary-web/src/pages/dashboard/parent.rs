//! ParentDashboard — plan §7 "dashboards" row: a READ-ONLY, gamified view of
//! the parent's linked child deacon. Hero (child avatar with level ring +
//! pulse, level/rank/grade chips, XP bar + 4 quick stats), the unlocked-badge
//! row, 5 tabs (نقاط ابنك / الحضور / الاشتراك / الاختبارات / المتصدرون) and
//! the servant/khorus contact card. Child resolution + data: `state.rs`
//! (parentOfDeaconId → legacy `p_<username>`); math: `derive.rs`.

mod derive;
mod state;
mod tabs;

use leptos::prelude::*;

use stmary_core::gamification::{badge_by_id, get_rank_info};
use stmary_core::model::user::User;

use crate::store::group::GroupStore;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::level_badge::LevelBadge;
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::stat_card::StatCard;
use crate::ui::tabs::{TabItem, Tabs};
use crate::ui::xp_bar::XPBar;

pub use state::ParentState;

/// The 5 tab labels (live TABS order verbatim).
fn parent_tabs() -> Vec<TabItem> {
    ["نقاط ابنك", "الحضور", "الاشتراك", "الاختبارات", "المتصدرون"]
        .iter()
        .map(|t| (*t).into())
        .collect()
}

/// WhatsApp digits (`https://wa.me/<sanitized>` — live parity).
fn wa_digits(phone: &str) -> String {
    phone.chars().filter(|c| c.is_ascii_digit()).collect()
}

#[component]
pub fn ParentDashboard(user: User) -> impl IntoView {
    let groups: GroupStore = expect_context();
    let state = ParentState::start(&user);
    state.start_derived();
    let tab: RwSignal<usize> = RwSignal::new(0);
    // child rank + streak-current as i64 for the StatCards.
    let rank_i64: RwSignal<i64> = RwSignal::new(0);
    let rank_src = state.child_rank;
    Effect::new(move |_| rank_i64.set(rank_src.get() as i64));
    let streak_i64: RwSignal<i64> = RwSignal::new(0);
    let streak_src = state.streak;
    Effect::new(move |_| streak_i64.set(streak_src.get().current as i64));

    view! {
        <div class="dd-page pd-page">
            {move || {
                // Resolution gate: no link at all → the friendly empty state.
                match state.child_id.get() {
                    None => view! {
                        <div class="dd-card reveal pd-empty">
                            <span class="pd-empty-icon"><Icon name=IconName::AlertTriangle size=30/></span>
                            <h3 class="pd-empty-title">"لم يتم ربط حسابك بابن شماس"</h3>
                            <EmptyState icon=IconName::Info
                                hint="لم يتم ربط حسابك بابن شماس بعد. تواصل مع الخادم."/>
                        </div>
                    }.into_any(),
                    Some(_) if !state.loaded() => view! {
                        <div class="pd-loading">
                            <Skeleton kind=SkeletonKind::Card/>
                            <p class="att-sub">"جاري تحميل بيانات ابنك الشماس…"</p>
                        </div>
                    }.into_any(),
                    Some(_) if state.child.get().is_none() => view! {
                        <div class="dd-card reveal pd-empty">
                            <span class="pd-empty-icon"><Icon name=IconName::AlertTriangle size=30/></span>
                            <h3 class="pd-empty-title">"لم يتم ربط حسابك بابن شماس"</h3>
                            <EmptyState icon=IconName::Info
                                hint="تعذر العثور على حساب الشماس المرتبط بك. تواصل مع الخادم."/>
                        </div>
                    }.into_any(),
                    Some(_) => view! {
                        <div class="pd-body">
                            <Hero state=state groups=groups rank_i64=rank_i64 streak_i64=streak_i64/>
                            <BadgesRow state=state/>
                            <div class="dd-tabs">
                                <Tabs items=parent_tabs() selected=tab/>
                                <div class="dd-tab-content">
                                    {move || match tab.get() {
                                        0 => view! { <tabs::PointsTab state=state/> }.into_any(),
                                        1 => view! { <tabs::AttendanceTab state=state/> }.into_any(),
                                        2 => view! { <tabs::SubscriptionTab state=state/> }.into_any(),
                                        3 => view! { <tabs::QuizzesTab state=state/> }.into_any(),
                                        _ => view! { <tabs::LeaderboardTab state=state/> }.into_any(),
                                    }}
                                </div>
                            </div>
                            <ContactCard state=state groups=groups/>
                        </div>
                    }.into_any(),
                }
            }}
        </div>
    }
}

/// Hero: child identity + level ring + XP progress + quick stats.
#[component]
fn Hero(
    state: ParentState,
    groups: GroupStore,
    rank_i64: RwSignal<i64>,
    streak_i64: RwSignal<i64>,
) -> impl IntoView {
    view! {
        {move || {
            let Some(child) = state.child.get() else {
                return view! { <span/> }.into_any();
            };
            let name = child.full_name.clone().unwrap_or_else(|| "ابنك الشماس".into());
            let photo = child.photo_url.clone().unwrap_or_default();
            let grade = child.grade.clone().unwrap_or_default();
            let lvl = state.level();
            let rank = get_rank_info(lvl.rank);
            let group_name = groups
                .find(&state.child_group.get())
                .and_then(|g| g.name)
                .unwrap_or_else(|| "الخورس الرئيسي".into());
            let birthday = state.birthday_today();
            view! {
                <div class="dd-hero reveal" style=format!(
                    "--lvl: {}; --rank: {}; --rank-glow: {}",
                    lvl.level.color, rank.color, rank.glow,
                )>
                    <span class="hero-blob b1" aria-hidden="true"/>
                    <span class="hero-blob b2" aria-hidden="true"/>
                    <div class="hero-main">
                        <div class="hero-avatar pulse-rings">
                            <Avatar name=name.clone() photo=photo.clone()
                                color=lvl.level.color.to_string() size=AvatarSize::Lg/>
                            <LevelBadge level=lvl.level.level size=40 with_aura=true/>
                        </div>
                        <div class="hero-id">
                            <div class="hero-chips">
                                <Badge tone=BadgeTone::Info>"✨ لوحة الأهل"</Badge>
                                <Badge tone=BadgeTone::Warning>{format!("{} {}", lvl.level.icon, lvl.level.title)}</Badge>
                                <Badge tone=BadgeTone::Neutral>{format!("رتبة {}", rank.name)}</Badge>
                                {(!grade.is_empty()).then(|| view! {
                                    <Badge tone=BadgeTone::Neutral>{grade.clone()}</Badge>
                                })}
                                {birthday.then(|| view! {
                                    <span class="hero-season">"🎂 عيد ميلاد مبارك"</span>
                                })}
                            </div>
                            <h2 class="hero-greeting">{format!("تقدم ابنك {name}")}</h2>
                            <p class="hero-khorus">{format!("الخورس: {group_name} • تحديث مباشر")}</p>
                        </div>
                    </div>
                    <div class="hero-xp">
                        <XPBar total_xp=state.total_xp/>
                    </div>
                    <div class="hero-stats">
                        <StatCard icon=IconName::Star label="نقاط الشهر" value=state.month_points/>
                        <StatCard icon=IconName::Sparkles label="إجمالي XP" value=state.total_xp/>
                        <StatCard icon=IconName::Flame label="تتابع الحضور" value=streak_i64/>
                        <StatCard icon=IconName::Trophy label="ترتيب الخورس" value=rank_i64/>
                    </div>
                </div>
            }.into_any()
        }}
    }
}

/// The unlocked-badges row (live: unlocked only, horizontal scroll).
#[component]
fn BadgesRow(state: ParentState) -> impl IntoView {
    view! {
        <div class="dd-card reveal">
            <div class="dd-card-head">
                <h3>"أوسمة ابنك"</h3>
                {move || {
                    let n = state.unlocked_ids.get().len();
                    view! { <Badge tone=BadgeTone::Warning>{format!("{n} مكتمل")}</Badge> }
                }}
            </div>
            {move || {
                let ids = state.unlocked_ids.get();
                if ids.is_empty() {
                    return view! {
                        <p class="mastery-empty">
                            "لا توجد أوسمة محققة بعد — استمر في التشجيع، الأوسمة ستُفتح تلقائياً."
                        </p>
                    }.into_any();
                }
                view! {
                    <div class="badge-grid">
                        {ids.iter().enumerate().filter_map(|(i, id)| {
                            badge_by_id(id).map(|b| (i, b))
                        }).map(|(i, b)| {
                            view! {
                                <div class="db-badge unlocked reveal"
                                    style=format!("--badge-color: {}; animation-delay: {}ms", b.color, i.min(9) * 30)>
                                    <span class="db-badge-icon">{b.icon}</span>
                                    <span class="db-badge-name">{b.name}</span>
                                    <span class="db-badge-xp ltr-token">{format!("+{} XP", b.xp_reward)}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}

/// Servant + khorus contact card (WhatsApp deep-link parity).
#[component]
fn ContactCard(state: ParentState, groups: GroupStore) -> impl IntoView {
    view! {
        <div class="dd-card reveal pd-contact">
            <div class="dd-card-head">
                <h3>"بيانات الخادم والخورس"</h3>
                <Icon name=IconName::Phone size=18/>
            </div>
            <div class="pd-contact-grid">
                {move || {
                    let assistant = state.assistant.get();
                    let name = assistant
                        .as_ref()
                        .and_then(|a| a.full_name.clone())
                        .unwrap_or_else(|| "لم يُعيَّن خادم بعد".into());
                    let phone = assistant
                        .as_ref()
                        .and_then(|a| a.own_phone.clone())
                        .filter(|p| !p.trim().is_empty());
                    view! {
                        <div class="pd-contact-cell">
                            <span class="pd-contact-role">"الخادم المسؤول"</span>
                            <span class="pd-contact-name">{name}</span>
                            {phone.map(|p| {
                                let href = format!("https://wa.me/{}", wa_digits(&p));
                                view! {
                                    <a class="pd-wa" href=href target="_blank" rel="noopener noreferrer">
                                        <Icon name=IconName::Phone size=14/>
                                        "واتساب"
                                    </a>
                                }
                            })}
                        </div>
                    }
                }}
                {move || {
                    let group_name = groups
                        .find(&state.child_group.get())
                        .and_then(|g| g.name)
                        .unwrap_or_else(|| "الخورس الرئيسي".into());
                    view! {
                        <div class="pd-contact-cell">
                            <span class="pd-contact-role">"الخورس"</span>
                            <span class="pd-contact-name">{group_name}</span>
                        </div>
                    }
                }}
            </div>
        </div>
    }
}
