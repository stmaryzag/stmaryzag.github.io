//! DeaconDashboard — plan §7 dashboards row / §9.2 "the wow centerpiece".
//! Six tabs (نقاطي / الحضور / الاختبارات / المواد الدراسية / المتصدرون /
//! المسابقات) + hero (avatar with rank-glow orb + pulse rings, LevelBadge,
//! animated XPBar, StreakFlame, 4 count-up stat tiles) + moment wiring
//! (rank-up ceremony, first-login welcome, birthday banner, badge confetti).
//! Data: [`state::DeaconState`] (§5.2 — XP computed from points_log; the
//! users.totalXP/currentLevel cache is written back once per load).

mod attendance_tab;
mod competitions_tab;
mod derive;
mod leaderboard_tab;
mod points_tab;
mod quizzes_tab;
mod state;
mod study_tab;

use leptos::prelude::*;

use stmary_core::gamification::{badge_by_id, compute_level, get_rank_info};
use stmary_core::model::user::User;
use stmary_core::timeutil::month_name_ar;

use crate::pages::notifications::helpers::mark_read;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::confetti::Confetti;
use crate::ui::icon::IconName;
use crate::ui::level_badge::LevelBadge;
use crate::ui::moments::{
    rank_up::RankUpMoment,
    welcome::{mark_welcome_shown, welcome_shown, WelcomeMoment},
};
use crate::ui::season::hero_chip;
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::stat_card::StatCard;
use crate::ui::streak_flame::StreakFlame;
use crate::ui::tabs::{TabItem, Tabs};
use crate::ui::xp_bar::XPBar;

pub use state::{birthday_is_today, now_epoch_ms, now_local_date, DeaconState};

/// The 6 tab labels (live TABS order verbatim).
fn dashboard_tabs() -> Vec<TabItem> {
    [
        "نقاطي",
        "الحضور",
        "الاختبارات",
        "المواد الدراسية",
        "المتصدرون",
        "المسابقات",
    ]
    .iter()
    .map(|t| (*t).into())
    .collect()
}

/// One-shot user-cache write-back + ceremonies (§5.2 / §9.3).
fn wire_moments(
    user: &User,
    state: &DeaconState,
    toasts: &Toasts,
    rank_open: RwSignal<bool>,
    welcome_open: RwSignal<bool>,
    conf_rank: RwSignal<bool>,
    conf_badge: RwSignal<bool>,
) {
    let user = user.clone();
    let state = *state;
    let toasts = *toasts;
    let uid = user.id.clone().unwrap_or_default();
    let uid_owned = uid.clone();
    let persist = move |fields: serde_json::Value| {
        let path = format!("users/{uid_owned}");
        leptos::task::spawn_local(async move {
            if let Err(e) = crate::interop::set_doc(&path, fields, true).await {
                leptos::logging::error!("فشل تحديث بيانات المستخدم: {e}");
            }
        });
    };
    Effect::new(move |_| {
        if !state.loaded() {
            return;
        }
        let total_xp = state.total_xp.get();
        let computed = compute_level(total_xp);
        // Rank-up ceremony (§9.2 a): computed level passed the cached one.
        if !state.rank_checked.get() {
            state.rank_checked.set(true);
            let cached = user.current_level.unwrap_or(0);
            let lvl = computed.level.level as i64;
            if cached > 0 && lvl > cached {
                rank_open.set(true);
                conf_rank.set(true);
                toasts.award(format!(
                    "🎉 ترقية المستوى! وصلت إلى \"{}\" (المستوى {lvl})",
                    computed.level.title
                ));
            }
            // Derived-cache write-back (§5.2) — log is the truth for self.
            if user.total_xp != Some(total_xp) || user.current_level != Some(lvl) {
                persist(serde_json::json!({ "totalXP": total_xp, "currentLevel": lvl }));
            }
        }
        // Badge-unlock confetti + gold toast + users.badges persist.
        if !state.badges_checked.get() {
            state.badges_checked.set(true);
            let cached = user.badges.clone().unwrap_or_default();
            let unlocked = state.unlocked_ids.get();
            let fresh: Vec<_> = unlocked
                .iter()
                .filter_map(|id| badge_by_id(id))
                .filter(|b| !cached.iter().any(|c| c == b.id))
                .collect();
            if !fresh.is_empty() {
                conf_badge.set(true);
                let names = fresh
                    .iter()
                    .map(|b| format!("{} {}", b.icon, b.name))
                    .collect::<Vec<_>>()
                    .join("، ");
                toasts.award(format!("🏆 فتحت شارة جديدة: {names}"));
                persist(serde_json::json!({ "badges": unlocked }));
            }
        }
        // First-login welcome overlay (§9.3) — a genuinely fresh account,
        // once ever (the localStorage `welcome_shown_<uid>` guard).
        if !state.welcome_checked.get() {
            state.welcome_checked.set(true);
            let fresh = user.total_xp.unwrap_or(0) == 0
                && user.badges.clone().unwrap_or_default().is_empty()
                && state.points_log.get().is_empty()
                && state.attendance.get().is_empty();
            if fresh && !welcome_shown(&uid) {
                mark_welcome_shown(&uid);
                welcome_open.set(true);
            }
        }
    });
}

#[component]
pub fn DeaconDashboard(user: User) -> impl IntoView {
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let effective = groups.resolve_effective_group_id(Some(&user));
    let state = DeaconState::start(&user, &effective);
    state.start_derived();

    let tab: RwSignal<usize> = RwSignal::new(0);
    let request_open: RwSignal<bool> = RwSignal::new(false);
    let rank_open: RwSignal<bool> = RwSignal::new(false);
    let welcome_open: RwSignal<bool> = RwSignal::new(false);
    let conf_rank: RwSignal<bool> = RwSignal::new(false);
    let conf_badge: RwSignal<bool> = RwSignal::new(false);
    wire_moments(
        &user,
        &state,
        &toasts,
        rank_open,
        welcome_open,
        conf_rank,
        conf_badge,
    );

    let name = user.full_name.clone().unwrap_or_else(|| "شماس".into());
    let grade = user.grade.clone().unwrap_or_default();
    // Mount-constant reads (khorus chip / month label / season chip) are
    // one-shot by design → read untracked so the reactive console stays clean.
    let group_name = groups
        .find_untracked(&effective)
        .and_then(|g| g.name)
        .unwrap_or_else(|| "الخورس الرئيسي".into());
    let month_label = state
        .month_key
        .get_untracked()
        .get(5..7)
        .and_then(|m| m.parse::<u32>().ok())
        .and_then(month_name_ar)
        .unwrap_or("");
    let season = hero_chip(&state.today.get_untracked());
    let photo = user.photo_url.clone().unwrap_or_default();
    // Birthday is a mount constant (computed once at load, live parity).
    let birthday = state.birthday_today.get_untracked();

    view! {
        <div class="dd-page">
            // 🎂 birthday banner (§9.3)
            {birthday.then(|| view! {
                <div class="dd-birthday reveal" role="status">
                    <span class="bday-icon" aria-hidden="true">"🎂"</span>
                    <div>
                        <Badge tone=BadgeTone::Warning>"✨ تهنئة خاصة بيوم ميلادك"</Badge>
                        <p class="bday-text">
                            {format!("كل سنة وانت طيب يا {name} 🎉 نتمنى لك النجاح دائماً 🎂")}
                        </p>
                    </div>
                </div>
            })}
            // 🎁 khorus-transfer welcome banner (§9.3): unread inbox card of
            // type 'transfer' → khorus-gradient banner; dismiss marks read
            // (the unread sub then drops the doc → banner clears itself).
            {move || {
                state.inbox.get().iter()
                    .find(|n| n.r#type.as_deref() == Some("transfer"))
                    .map(|n| {
                        let id = n.id.clone().unwrap_or_default();
                        let title = n.title.clone().unwrap_or_default();
                        let body = n.body.clone().unwrap_or_default();
                        let gid = n.group_id.clone().unwrap_or_default();
                        let color = groups.find(&gid)
                            .and_then(|g| g.color)
                            .unwrap_or_else(|| "#8B5CF6".into());
                        view! {
                            <div class="dd-transfer reveal" role="status"
                                style=format!("--khorus: {color}")>
                                <span class="transfer-icon" aria-hidden="true">"🥳"</span>
                                <div class="transfer-body">
                                    <p class="transfer-title">{title}</p>
                                    <p class="transfer-text">{body}</p>
                                </div>
                                <button type="button" class="banner-close" aria-label="إغلاق"
                                    on:click=move |_| mark_read(&id)>
                                    "✕"
                                </button>
                            </div>
                        }
                    })
            }}
            // 🏆 monthly-winner podium landing (§9.3): unread isAward inbox
            // card → gold podium banner; "شاهد المنصة" jumps to the deacon
            // podium (المتصدرون tab; /admin/hall-of-fame is staff-gated);
            // dismiss marks read.
            {move || {
                state.inbox.get().iter()
                    .find(|n| n.is_award == Some(true))
                    .map(|n| {
                        let id = n.id.clone().unwrap_or_default();
                        let id_close = id.clone();
                        let title = n.title.clone().unwrap_or_default();
                        let body = n.body.clone().unwrap_or_default();
                        view! {
                            <div class="dd-award reveal" role="status">
                                <span class="award-icon" aria-hidden="true">"🏆"</span>
                                <div class="award-body">
                                    <p class="award-title">{title}</p>
                                    <p class="award-text">{body}</p>
                                </div>
                                <button type="button" class="btn award-view"
                                    on:click=move |_| {
                                        mark_read(&id);
                                        tab.set(4);
                                    }>
                                    "شاهد منصة الشرف"
                                </button>
                                <button type="button" class="banner-close" aria-label="إغلاق"
                                    on:click=move |_| mark_read(&id_close)>
                                    "✕"
                                </button>
                            </div>
                        }
                    })
            }}
            // 🌟 hero
            {let hero_name = name.clone();
             let hero_photo = photo.clone();
             let hero_grade = grade.clone();
             let hero_group = group_name.clone();
             move || {
                let lvl = state.level();
                let rank = get_rank_info(lvl.rank);
                let streak = state.streak.get();
                let name = hero_name.clone();
                let photo = hero_photo.clone();
                let grade = hero_grade.clone();
                let group_name = hero_group.clone();
                view! {
                    <div class="dd-hero reveal" style=format!(
                        "--lvl: {}; --rank: {}; --rank-glow: {}",
                        lvl.level.color, rank.color, rank.glow,
                    )>
                        <span class="hero-blob b1" aria-hidden="true"/>
                        <span class="hero-blob b2" aria-hidden="true"/>
                        <div class="hero-main">
                            <div class="hero-avatar pulse-rings">
                                <Avatar name=name.clone() photo=photo.clone() size=AvatarSize::Lg/>
                                <LevelBadge level=lvl.level.level size=44 with_aura=true/>
                            </div>
                            <div class="hero-id">
                                <div class="hero-chips">
                                    <Badge tone=BadgeTone::Info>{group_name.clone()}</Badge>
                                    {(!grade.is_empty()).then(|| view! {
                                        <Badge tone=BadgeTone::Neutral>{grade.clone()}</Badge>
                                    })}
                                    {season.map(|(icon, label)| view! {
                                        <span class="hero-season">{format!("{icon} {label}")}</span>
                                    })}
                                </div>
                                <h2 class="hero-greeting">{format!("السلام عليك يا {name}")}</h2>
                                <p class="hero-level" style=format!("color: {}", lvl.level.color)>
                                    {format!("{} {}", lvl.level.icon, lvl.level.title)}
                                </p>
                                <span class="hero-rank" style=format!("color: {}", rank.color)>
                                    {format!("رتبة {}", rank.name)}
                                </span>
                            </div>
                        </div>
                        <div class="hero-xp">
                            <XPBar total_xp=state.total_xp/>
                        </div>
                        <div class="hero-side">
                            <StreakFlame streak=streak.current label="سلسلة الحضور"/>
                            <span class="hero-streak-sub">
                                {format!("الأطول: {} يوم", streak.longest)}
                            </span>
                        </div>
                        <div class="hero-stats">
                            <StatCard icon=IconName::Star
                                label=format!("نقاط {month_label}") value=state.month_points/>
                            <StatCard icon=IconName::CalendarCheck
                                label="حضور آخر ٨ أسابيع" value=state.attendance_pct/>
                            <StatCard icon=IconName::Clipboard
                                label="اختبارات مجتازة" value=state.quizzes_passed/>
                            <StatCard icon=IconName::Award
                                label="شارات مفتوحة" value=state.badges_count/>
                        </div>
                        <div class="hero-actions">
                            <Button variant=ButtonVariant::Primary
                                on_click=Box::new(move |_| request_open.set(true))>
                                "تسجيل حضور"
                            </Button>
                            <Button variant=ButtonVariant::Soft
                                on_click=Box::new(move |_| tab.set(4))>
                                "المتصدرون"
                            </Button>
                            <Button variant=ButtonVariant::Ghost
                                on_click=Box::new(move |_| tab.set(2))>
                                "الاختبارات"
                            </Button>
                        </div>
                        // confetti bursts — rendered INSIDE the hero card so the
                        // layer is absolutely clipped to the card region
                        // (stage-g polish: no particles escape into the shell)
                        <Confetti show=conf_rank count=60 seed=7/>
                        <Confetti show=conf_badge count=40 seed=11/>
                    </div>
                }
            }}
            // tabs (skeleton until first load)
            {move || {
                if state.loaded() {
                    let state2 = state;
                    let request2 = request_open;
                    view! {
                        <div class="dd-tabs">
                            <Tabs items=dashboard_tabs() selected=tab/>
                            <div class="dd-tab-content">
                                {move || match tab.get() {
                                    0 => view! { <points_tab::PointsTab state=state2/> }.into_any(),
                                    1 => view! {
                                        <attendance_tab::AttendanceTab
                                            state=state2
                                            request_open=request2
                                        />
                                    }.into_any(),
                                    2 => view! { <quizzes_tab::QuizzesTab state=state2/> }.into_any(),
                                    3 => view! { <study_tab::StudyTab state=state2/> }.into_any(),
                                    4 => view! {
                                        <leaderboard_tab::LeaderboardTab state=state2/>
                                    }.into_any(),
                                    _ => view! {
                                        <competitions_tab::CompetitionsTab state=state2/>
                                    }.into_any(),
                                }}
                            </div>
                        </div>
                    }
                    .into_any()
                } else {
                    view! { <Skeleton kind=SkeletonKind::Card/> }.into_any()
                }
            }}
            // moments
            {move || view! { <RankUpMoment open=rank_open level=state.level().level.level/> }}
            <WelcomeMoment open=welcome_open name=name.clone()/>
            <attendance_tab::RequestModal state=state open=request_open name=name.clone()/>
        </div>
    }
}
