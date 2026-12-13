//! Reports view parts (plan §7 `/admin/reports`): the two monthly tables —
//! the per-deacon report (points, per-activity attendance counts, total,
//! subscription flag) and the per-activity totals (present count + points
//! granted). Both render inside the shared `.table` chrome.

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};

use super::derive::{ActivityRow, DeaconRow};

/// The per-deacon monthly report table (dynamic per-activity columns).
#[component]
pub(crate) fn DeaconTable(rows: Vec<DeaconRow>) -> impl IntoView {
    let activity_cols: Vec<String> = rows
        .first()
        .map(|r| r.per_activity.iter().map(|(n, _)| n.clone()).collect())
        .unwrap_or_default();
    view! {
        <div class="dd-card table-wrap adm-table-scroll rep-table-card">
            <table class="table">
                <thead>
                    <tr>
                        <th>"#"</th>
                        <th>"الشماس"</th>
                        <th class="th-center">"النقاط"</th>
                        <th class="th-center">"الحضور"</th>
                        {activity_cols.iter().map(|n| {
                            let title = n.clone();
                            view! { <th class="th-center">{title}</th> }
                        }).collect_view()}
                        <th class="th-center">"الاشتراك"</th>
                    </tr>
                </thead>
                <tbody>
                    {rows.into_iter().enumerate().map(|(i, r)| {
                        let paid = r.sub_paid;
                        let cells: Vec<String> = r
                            .per_activity
                            .iter()
                            .map(|(_, n)| n.to_string())
                            .collect();
                        view! {
                            <tr>
                                <td>{i + 1}</td>
                                <td class="rep-name">
                                    {r.user.full_name.clone().unwrap_or_default()}
                                </td>
                                <td class="td-center rep-points">{r.points}</td>
                                <td class="td-center">{r.total_attendance}</td>
                                {cells.into_iter().map(|c| {
                                    view! { <td class="td-center rep-att">{c}</td> }
                                }).collect_view()}
                                <td class="td-center">
                                    {if paid {
                                        view! {
                                            <span class="rep-paid">
                                                <Icon name=IconName::Check size=12/>
                                                "مسدد"
                                            </span>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <span class="rep-unpaid">
                                                <Icon name=IconName::X size=12/>
                                                "غير مسدد"
                                            </span>
                                        }.into_any()
                                    }}
                                </td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </div>
    }
}

/// The per-activity monthly totals table.
#[component]
pub(crate) fn ActivityTable(rows: Vec<ActivityRow>) -> impl IntoView {
    view! {
        <div class="dd-card table-wrap adm-table-scroll rep-table-card">
            <table class="table">
                <thead>
                    <tr>
                        <th>"#"</th>
                        <th>"النشاط"</th>
                        <th class="th-center">"نقاط الحضور"</th>
                        <th class="th-center">"عدد الحضور"</th>
                        <th class="th-center">"إجمالي النقاط الممنوحة"</th>
                    </tr>
                </thead>
                <tbody>
                    {rows.into_iter().enumerate().map(|(i, r)| {
                        view! {
                            <tr>
                                <td>{i + 1}</td>
                                <td class="rep-name">
                                    <Icon name=IconName::Activity size=14/>
                                    {r.activity.name.clone().unwrap_or_default()}
                                </td>
                                <td class="td-center">
                                    {r.activity.default_points.unwrap_or(0)}
                                </td>
                                <td class="td-center rep-att">{r.present_count}</td>
                                <td class="td-center rep-points">{r.points_granted}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </div>
    }
}
