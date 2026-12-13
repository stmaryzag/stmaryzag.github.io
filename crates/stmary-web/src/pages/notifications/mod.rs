//! Notifications page (plan §7 `/notifications` row): personal inbox with
//! live sub `userId + groupId` (+ composite-index fallback retry without the
//! groupId filter — plan §5.2 marked improvement; the empty-first-snapshot
//! trigger also covers the demo shim and the historic groupId-less writes,
//! §inbox-groupid), filters (all/unread + colorTag chips), award-styled cards,
//! mark-read on click (updateDoc semantics), mark-all-read (batch),
//! delete single + delete-all-read (ConfirmDialog — NOT window.confirm,
//! plan §2 #4) — Notifications.tsx parity. Pure helpers live in `helpers.rs`.

pub(crate) mod helpers;

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::notification::InboxNotification;

use crate::interop::{self, DocEntry, InteropError, SubGuard};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::chip::Chip;
use crate::ui::confirm_dialog::ConfirmDialog;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use helpers::{
    color_hex, delete_single, long_date_time, mark_read, parse_inbox, relative_full, weekday_label,
    COLORS,
};

thread_local! {
    /// Page listener guards (primary userId+groupId OR fallback userId-only);
    /// swapped by the install effect — thread lives as long as the page.
    static INBOX_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

#[component]
pub fn Notifications() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let items: RwSignal<Vec<InboxNotification>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let load_error: RwSignal<Option<String>> = RwSignal::new(None);
    let scope_unread: RwSignal<bool> = RwSignal::new(false);
    let color: RwSignal<String> = RwSignal::new(String::new());
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    // Composite-index fallback flag: flipped by the primary listener's error
    // callback (FAILED_PRECONDITION etc.) or an EMPTY FIRST snapshot
    // (the historic groupId-less write quirk, §5.2 §inbox-groupid) — then the
    // effect below re-subscribes with userId only.
    let want_fallback: RwSignal<bool> = RwSignal::new(false);
    let first_delivery: RwSignal<bool> = RwSignal::new(true);

    let user = auth.user.get_untracked();
    let uid = user.as_ref().and_then(|u| u.id.clone()).unwrap_or_default();
    let gid = groups.resolve_effective_group_id(user.as_ref());

    Effect::new(move |_| {
        let uid = uid.clone();
        let gid = gid.clone();
        let use_fallback = want_fallback.get();
        if uid.is_empty() {
            return;
        }
        let opts = if use_fallback {
            serde_json::json!({ "wheres": [["userId", "==", uid]] })
        } else {
            serde_json::json!({ "wheres": [["userId", "==", uid], ["groupId", "==", gid]] })
        };
        let items_s = items;
        let loaded_s = loaded;
        let err_s = load_error;
        let want_fallback_s = want_fallback;
        let first_s = first_delivery;
        let guard = interop::subscribe_err(
            "notifications_inbox",
            opts,
            move |docs: &[DocEntry]| {
                let empty = docs.is_empty();
                items_s.set(parse_inbox(docs));
                loaded_s.set(true);
                // Empty FIRST delivery on the primary query → retry userId-only.
                if first_s.get() {
                    first_s.set(false);
                    if empty && !want_fallback_s.get() {
                        want_fallback_s.set(true);
                    }
                }
            },
            move |e: &InteropError| {
                leptos::logging::error!("فشل الاشتراك في صندوق الإشعارات: {e}");
                err_s.set(Some(
                    "تعذر تحميل الإشعارات. تحقق من الصلاحيات أو الاتصال.".into(),
                ));
                want_fallback_s.set(true);
            },
        );
        let guards = match guard {
            Ok(g) => vec![g],
            Err(e) => {
                leptos::logging::error!("فشل بدء الاشتراك: {e}");
                Vec::new()
            }
        };
        INBOX_GUARDS.with(|g| *g.borrow_mut() = guards);
    });

    let unread_count = move || items.get().iter().filter(|n| n.read != Some(true)).count();
    let read_count = move || items.get().iter().filter(|n| n.read == Some(true)).count();
    let filtered = move || {
        let unread_only = scope_unread.get();
        let tag = color.get();
        items
            .get()
            .into_iter()
            .filter(|n| {
                if unread_only && n.read == Some(true) {
                    return false;
                }
                if !tag.is_empty() && n.color_tag.as_deref() != Some(&tag) {
                    return false;
                }
                true
            })
            .collect::<Vec<_>>()
    };

    // mark-all-read (live writeBatch update) via shim batch (set+merge).
    let mark_all = move |toasts: Toasts| {
        let unread: Vec<String> = items
            .get()
            .iter()
            .filter(|n| n.read != Some(true))
            .filter_map(|n| n.id.clone())
            .collect();
        if unread.is_empty() {
            return;
        }
        let ops: Vec<serde_json::Value> = unread
            .iter()
            .map(|id| {
                serde_json::json!({
                    "type": "set", "path": format!("notifications_inbox/{id}"),
                    "data": { "read": true }, "merge": true,
                })
            })
            .collect();
        leptos::task::spawn_local(async move {
            match interop::batch(serde_json::json!(ops)).await {
                Ok(()) => toasts.success("تم تعليم كل الإشعارات كمقروءة"),
                Err(e) => toasts.error(format!("تعذر تعليم الكل كمقروء: {}", e.arabic())),
            }
        });
    };

    // delete-all-read (live writeBatch delete) via shim batch (del).
    let delete_read_all = move |toasts: Toasts| {
        let read_ids: Vec<String> = items
            .get()
            .iter()
            .filter(|n| n.read == Some(true))
            .filter_map(|n| n.id.clone())
            .collect();
        if read_ids.is_empty() {
            toasts.info("لا توجد إشعارات مقروءة لحذفها.");
            return;
        }
        let ops: Vec<serde_json::Value> = read_ids
            .iter()
            .map(|id| {
                serde_json::json!({ "type": "del", "path": format!("notifications_inbox/{id}") })
            })
            .collect();
        leptos::task::spawn_local(async move {
            match interop::batch(serde_json::json!(ops)).await {
                Ok(()) => toasts.success("تم حذف الإشعارات المقروءة"),
                Err(e) => toasts.error(format!("تعذر حذف الإشعارات المقروءة: {}", e.arabic())),
            }
        });
    };

    let confirm_action: crate::ui::confirm_dialog::ConfirmFn =
        std::sync::Arc::new(move |_: leptos::ev::MouseEvent| delete_read_all(toasts));

    let now_ms = js_sys::Date::now() as i64;
    view! {
        <div class="notif-page">
            // ---- header + bulk actions ----
            <div class="notif-header card">
                <div class="notif-identity">
                    <span class="notif-bell"><Icon name=IconName::Bell size=24/></span>
                    <div>
                        <h2>"صندوق الإشعارات والجوائز"</h2>
                        <p>"سجل التنبيهات، النقاط، والمراكز المتقدمة"</p>
                    </div>
                </div>
                <div class="notif-actions">
                    {move || {
                        let n = unread_count();
                        let toasts = toasts;
                        (n > 0).then(move || view! {
                            <Chip label="تعليم الكل كمقروء"
                                color="#34D399"
                                on_click=Box::new(move |_| mark_all(toasts))/>
                        })
                    }}
                    {move || {
                        let n = read_count();
                        (n > 0).then(move || view! {
                            <Chip label=format!("حذف المقروء ({n})")
                                color="#F87171"
                                on_click=Box::new(move |_| confirm_open.set(true))/>
                        })
                    }}
                </div>
            </div>
            // ---- filters: scope buttons + color chips ----
            <div class="notif-filters card">
                <div class="notif-scope">
                    <button type="button"
                        class=move || if scope_unread.get() { "scope-btn" } else { "scope-btn active" }
                        on:click=move |_| scope_unread.set(false)>
                        {move || format!("الكل ({})", items.get().len())}
                    </button>
                    <button type="button"
                        class=move || if scope_unread.get() { "scope-btn active" } else { "scope-btn" }
                        on:click=move |_| scope_unread.set(true)>
                        {move || format!("غير المقروء ({})", unread_count())}
                    </button>
                </div>
                <div class="notif-colors">
                    {move || {
                        let current = color.get();
                        view! {
                            <Chip label="كل الألوان"
                                selected=current.is_empty()
                                on_click=Box::new(move |_| color.set(String::new()))/>
                            {COLORS.iter().map(|(id, label, hex)| {
                                let (id, label, hex) = (*id, *label, *hex);
                                view! {
                                    <Chip label=label color=hex
                                        selected=current == id
                                        on_click=Box::new(move |_| color.set(id.to_string()))/>
                                }
                            }).collect_view()}
                        }
                    }}
                </div>
            </div>
            // ---- load error banner ----
            {move || {
                load_error.get().map(|e| view! {
                    <p class="notif-error" role="alert">
                        <Icon name=IconName::AlertTriangle size=16/>
                        {e}
                    </p>
                })
            }}
            // ---- cards ----
            {move || {
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = filtered();
                if list.is_empty() {
                    let hint = if items.get().is_empty() {
                        "لا توجد إشعارات في الوقت الحالي."
                    } else {
                        "لا توجد إشعارات مطابقة للفلتر المختار."
                    };
                    return view! { <EmptyState icon=IconName::Bell hint=hint/> }.into_any();
                }
                view! {
                    <div class="notif-list">
                        {list.into_iter().map(|n| {
                            let id = n.id.clone().unwrap_or_default();
                            let id2 = id.clone();
                            let is_award = n.is_award == Some(true);
                            let unread = n.read != Some(true);
                            let recurring = n.is_recurring == Some(true);
                            let tag = n.color_tag.clone().unwrap_or_default();
                            let created = n.created_at.clone().unwrap_or_default();
                            let title = n.title.clone().unwrap_or_default();
                            let body = n.body.clone().unwrap_or_default();
                            view! {
                                <div
                                    class=move || {
                                        let mut cls = "notif-card reveal".to_string();
                                        if is_award { cls.push_str(" award"); }
                                        if unread { cls.push_str(" unread"); }
                                        else { cls.push_str(" read"); }
                                        cls
                                    }
                                    role="button"
                                    tabindex="0"
                                    on:click=move |_| {
                                        if unread { mark_read(&id); }
                                    }
                                >
                                    {if is_award {
                                        view! {
                                            <span class="notif-medal" aria-hidden="true">
                                                <Icon name=IconName::Trophy size=20/>
                                            </span>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <span class="notif-strip"
                                                style=format!("background: {}", color_hex(&tag))/>
                                        }.into_any()
                                    }}
                                    <div class="notif-body">
                                        <div class="notif-row1">
                                            <span class="notif-title">{title}</span>
                                            {is_award.then(|| view! {
                                                <span class="notif-award-tag">"وسام التميز الشهري"</span>
                                            })}
                                            {recurring.then(|| view! {
                                                <span class="notif-recurring-tag">
                                                    <Icon name=IconName::RefreshCw size=12/>"متكرر"
                                                </span>
                                            })}
                                            <span class="notif-time">
                                                {relative_full(&created, now_ms)}
                                            </span>
                                            {unread.then(|| view! {
                                                <span class="notif-dot" aria-label="غير مقروء"/>
                                            })}
                                            {(!unread).then(move || view! {
                                                <button
                                                    type="button"
                                                    class="notif-delete"
                                                    aria-label="حذف هذا الإشعار"
                                                    on:click=move |ev| {
                                                        ev.stop_propagation();
                                                        delete_single(&id2);
                                                    }
                                                >
                                                    <Icon name=IconName::X size=16/>
                                                </button>
                                            })}
                                        </div>
                                        <p class="notif-text">{body}</p>
                                        <p class="notif-full-date ltr-token" dir="ltr">
                                            {weekday_label(&created)
                                                .map(|w| format!("{w} • "))
                                                .unwrap_or_default()}
                                            {long_date_time(&created)}
                                        </p>
                                    </div>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
            <ConfirmDialog
                open=confirm_open
                message="سيتم حذف كل الإشعارات المقروءة. هل أنت متأكد؟"
                on_confirm=confirm_action
            />
        </div>
    }
}
