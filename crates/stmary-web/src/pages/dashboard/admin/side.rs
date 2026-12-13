//! Side sections — live AdminDashboard.tsx parity: the recent-activity feed
//! (latest 10 points_log of the active khorus — who / what / when with the
//! shared Arabic relative time) + the top-3 XP mini podium (Medals via
//! LeaderboardRow) + the hall-of-fame deep-link.

use leptos::prelude::*;

use crate::pages::dashboard::deacon::now_epoch_ms;
use crate::pages::notifications::helpers::relative_full;
use crate::router::RouterCtx;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::leaderboard_row::LeaderboardRow;

use super::state::AdminState;

/// Recent activity feed — latest 10 points_log entries (D1a simplified
/// scope: the log-only feed replaces the live 4-source mix; §7 row wording
/// "recent activity feed" is satisfied by the points stream).
#[component]
pub fn ActivityFeed(state: AdminState) -> impl IntoView {
    view! {
        <div class="dd-card reveal adm-side">
            <div class="dd-card-head">
                <h3 class="adm-section-title">
                    <Icon name=IconName::Activity size=16/>
                    "آخر النشاطات"
                </h3>
            </div>
            <div class="adm-feed">
                {move || {
                    let now_ms = now_epoch_ms();
                    let logs: Vec<_> = state.points_log.get().into_iter().take(10).collect();
                    if logs.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::Info
                                hint="لا توجد نشاطات بعد في هذا الخورس."/>
                        }.into_any();
                    }
                    let rows = logs
                        .into_iter()
                        .map(|l| {
                            let who = state.user_name(l.deacon_id.as_deref().unwrap_or_default());
                            let what = l.reason.clone().unwrap_or_else(|| "إضافة نقاط".into());
                            let when = relative_full(
                                l.date.as_deref().unwrap_or_default(),
                                now_ms,
                            );
                            let points = l.points.unwrap_or(0);
                            let sign = if points > 0 { "+" } else { "" };
                            view! {
                                <div class="adm-feed-row">
                                    <span class="adm-feed-dot"/>
                                    <span class="adm-feed-who">{who}</span>
                                    <span class="adm-feed-what ltr-token" dir="ltr">
                                        {format!("{sign}{points}")}
                                    </span>
                                    <span class="adm-feed-reason">{what}</span>
                                    <span class="adm-feed-when">{when}</span>
                                </div>
                            }
                        })
                        .collect_view();
                    view! { <div class="adm-feed-list">{rows}</div> }.into_any()
                }}
            </div>
        </div>
    }
}

/// Top-3 XP mini podium (gold/silver/bronze medals + XP).
#[component]
pub fn Top3(state: AdminState, router: RouterCtx) -> impl IntoView {
    view! {
        <div class="dd-card reveal adm-side">
            <div class="dd-card-head">
                <h3 class="adm-section-title">
                    <Icon name=IconName::Trophy size=16/>
                    "متصدرو الخورس (النقاط الكلية)"
                </h3>
            </div>
            <div class="adm-podium">
                {move || {
                    let top = state.top3();
                    if top.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::Star hint="لا توجد نقاط مسجلة بعد."/>
                        }.into_any();
                    }
                    let rows = top
                        .into_iter()
                        .enumerate()
                        .map(|(i, (d, xp))| {
                            let name = d.full_name.clone().unwrap_or_else(|| "شماس".into());
                            let username = d.username.clone();
                            let photo = d.photo_url.clone().unwrap_or_default();
                            let rank = (i as u32) + 1;
                            match username {
                                Some(username) => view! {
                                    <LeaderboardRow rank=rank name=name username=username
                                        photo=photo color=String::new() xp=xp/>
                                }
                                .into_any(),
                                None => view! {
                                    <LeaderboardRow rank=rank name=name
                                        photo=photo color=String::new() xp=xp/>
                                }
                                .into_any(),
                            }
                        })
                        .collect_view();
                    view! { <div class="adm-podium-list">{rows}</div> }.into_any()
                }}
            </div>
            <button type="button" class="adm-link-btn"
                on:click=move |_| router.navigate("/admin/hall-of-fame")>
                "قاعة الشرف والفائزون الشهريون ←"
            </button>
        </div>
    }
}
