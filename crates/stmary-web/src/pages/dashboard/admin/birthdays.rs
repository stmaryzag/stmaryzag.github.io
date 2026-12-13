//! Birthdays section — live AdminDashboard.tsx parity: today + upcoming-7
//! (same-month quirk preserved); per-person "تهنئة +25 نقطة" button with the
//! once-per-session guard (signal set). The handler writes the birthday
//! inbox doc (verbatim live shape incl. `type:'birthday'`, `icon:'Cake'`)
//! and awards 25 points via the §5.2 points award flow (points_log doc plus
//! the `users.totalXP/currentLevel` cache refresh; reason "تهنئة عيد ميلاد").

use leptos::prelude::*;

use stmary_core::gamification::{compute_total_xp, BadgeCheckContext};
use stmary_core::points::{plan_award, AwardKind};

use crate::interop;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::state::AdminState;

/// The birthday greeting message (live verbatim).
fn greeting(name: &str) -> String {
    format!(
        "رسالة من كنيسة السيدة العذراء وماريوحنا الرسول — خورس الشمامسة: كل سنة وانت طيب يا {name} 🎉🎂"
    )
}

#[component]
pub fn Birthdays(state: AdminState, admin_uid: String, toasts: Toasts) -> impl IntoView {
    // Once-per-session congratulation guard (live `congratsSent`).
    let sent: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let loading: RwSignal<Option<String>> = RwSignal::new(None);

    view! {
        {move || {
            let (today, upcoming) = state.split_birthdays();
            if today.is_empty() && upcoming.is_empty() {
                return view! { <span/> }.into_any();
            }
            let upcoming_names = upcoming
                .iter()
                .map(|d| d.full_name.clone().unwrap_or_default())
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join("، ");
            view! {
                <div class="dd-card reveal adm-birthdays">
                    <div class="dd-card-head">
                        <h3 class="adm-section-title">
                            <Icon name=IconName::Cake size=16/>
                            "أعياد الميلاد"
                        </h3>
                    </div>
                    <div class="adm-birthday-list">
                        {today
                            .into_iter()
                            .map(|d| {
                                let uid = d.id.clone().unwrap_or_default();
                                let name = d.full_name.clone().unwrap_or_else(|| "شماس".into());
                                view! {
                                    <BirthdayRow
                                        uid=uid name=name state=state admin_uid=admin_uid.clone()
                                        toasts=toasts sent=sent loading=loading/>
                                }
                            })
                            .collect_view()}
                    </div>
                    {(!upcoming_names.is_empty()).then(|| {
                        let upcoming_names = upcoming_names;
                        view! {
                            <p class="adm-note">
                                {format!("قريباً هذا الأسبوع: {upcoming_names}")}
                            </p>
                        }
                    })}
                </div>
            }.into_any()
        }}
    }
}

#[component]
fn BirthdayRow(
    uid: String,
    name: String,
    state: AdminState,
    admin_uid: String,
    toasts: Toasts,
    sent: RwSignal<Vec<String>>,
    loading: RwSignal<Option<String>>,
) -> impl IntoView {
    let done = {
        let uid = uid.clone();
        move || sent.get().iter().any(|i| i == &uid)
    };
    // Arc-shared (Send+Sync) so the reactive done/undone branch can rebuild
    // the button (a plain closure would be moved per render → FnOnce).
    let send_handler: std::sync::Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync> = {
        let uid = uid.clone();
        let name = name.clone();
        std::sync::Arc::new(move |_: leptos::ev::MouseEvent| {
            if uid.is_empty() || sent.get().iter().any(|i| i == &uid) {
                return;
            }
            loading.set(Some(uid.clone()));
            state.error.set(String::new());
            let admin_uid = admin_uid.clone();
            let uid = uid.clone();
            let name = name.clone();
            leptos::task::spawn_local(async move {
                let now = interop::now_iso();
                let gid = state.group_id.get_untracked();
                // 1) birthday inbox doc (live verbatim shape).
                let inbox = interop::add_doc(
                    "notifications_inbox",
                    serde_json::json!({
                        "userId": uid,
                        "title": "🎂 تهنئة خاصة بعيد ميلادك المبارك",
                        "body": greeting(&name),
                        "date": now,
                        "createdAt": now,
                        "read": false,
                        "type": "birthday",
                        "icon": "Cake",
                        "groupId": gid,
                    }),
                )
                .await;
                // 2) 25 points via the §5.2 award flow (points_log addDoc +
                //    totalXP/currentLevel cache refresh).
                let month_key = state.month_key.get_untracked();
                let mine: Vec<_> = state
                    .points_log
                    .get()
                    .into_iter()
                    .filter(|l| l.deacon_id.as_deref() == Some(uid.as_str()))
                    .collect();
                let ctx = BadgeCheckContext {
                    total_xp: compute_total_xp(&mine),
                    ..BadgeCheckContext::default()
                };
                let plan = plan_award(
                    AwardKind::Manual {
                        points: 25,
                        reason: "تهنئة عيد ميلاد",
                        month_key: &month_key,
                    },
                    &uid,
                    &gid,
                    &admin_uid,
                    crate::pages::dashboard::deacon::now_epoch_ms(),
                    &ctx,
                );
                let log = serde_json::to_value(&plan.points_log)
                    .unwrap_or_else(|_| serde_json::json!({}));
                let points = interop::add_doc("points_log", log).await;
                let cache = interop::update_fields(
                    &format!("users/{uid}"),
                    serde_json::json!({
                        "totalXP": plan.user_cache.total_xp,
                        "currentLevel": plan.user_cache.current_level,
                    }),
                )
                .await;
                match (inbox, points, cache) {
                    (Ok(_), Ok(_), Ok(_)) => {
                        sent.update(|v| {
                            if !v.iter().any(|i| i == &uid) {
                                v.push(uid.clone());
                            }
                        });
                        toasts.success(format!("تم إرسال التهنئة ومنح 25 نقطة لـ {name}."));
                    }
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                        toasts.error(format!("تعذّر إرسال التهنئة لـ {name}: {}", e.arabic()));
                    }
                }
                loading.set(None);
            });
        })
    };
    view! {
        <div class="adm-birthday-row">
            <span class="adm-birthday-emoji" aria-hidden="true">"🎂"</span>
            <p class="adm-birthday-name">{format!("{name} — عيده اليوم!")}</p>
            {move || if done() {
                view! {
                    <span class="adm-birthday-done">
                        <Icon name=IconName::Check size=14/>
                        "تم التهنئة +25"
                    </span>
                }.into_any()
            } else {
                let send_handler = send_handler.clone();
                let uid_busy = uid.clone();
                let uid_label = uid.clone();
                view! {
                    <button type="button" class="btn btn-primary adm-birthday-btn"
                        disabled=move || loading.get().as_deref() == Some(uid_busy.as_str())
                        on:click=move |ev| send_handler(ev)>
                        <Icon name=IconName::Send size=14/>
                        {move || if loading.get().as_deref() == Some(uid_label.as_str()) {
                            "جارٍ الإرسال…".to_string()
                        } else {
                            "تهنئة +25 نقطة".to_string()
                        }}
                    </button>
                }.into_any()
            }}
        </div>
    }
}
