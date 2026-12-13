//! `/admin/requests` — ManageRequests parity per plan §7: TWO tabs
//! (activity requests / join requests — APP_INVENTORY §13 dual shape), live
//! registration_requests listener (active khorus or "كل الخوارس"),
//! status filter chips with counts, selection + bulk approve/reject, the
//! reject-with-reason modal (+ optional WhatsApp deep-link), and the
//! approved-credentials banner (10s) with the wa.me share link. Approve =
//! §5.2 write-back + secondary-app provisioning (6-digit password).
//! Split: `idset.rs` (selection set), `card.rs` (request card),
//! `acts.rs` (write paths) + `widgets.rs` (banner/filters/bulk/reject).

pub(crate) mod acts;
pub(crate) mod card;
pub(crate) mod idset;
pub(crate) mod widgets;

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::request::{RegistrationRequest, RequestKind};

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;
use idset::IdSet;

thread_local! {
    /// Page listener guards (active khorus scope OR all-khorus scope).
    static REQ_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// Shared per-page UI context passed into cards and widgets.
#[derive(Clone)]
pub(crate) struct RequestUi {
    pub reviewer_id: String,
    pub group_id: String,
    pub group_name: String,
    pub toasts: Toasts,
    pub selected: IdSet,
    pub processing: IdSet,
    pub banner: RwSignal<Option<String>>,
    pub creds: RwSignal<Option<(String, String, String)>>,
    pub reject_target: RwSignal<Option<RegistrationRequest>>,
    pub reject_reason: RwSignal<String>,
    pub reject_whatsapp: RwSignal<bool>,
    pub reject_open: RwSignal<bool>,
    pub reject_bulk: RwSignal<bool>,
}

#[component]
pub fn RequestsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let reviewer_id = user.id.clone().unwrap_or_default();
    let group_id = groups.resolve_effective_group_id(Some(&user));
    let group_name = groups
        .find_untracked(&group_id)
        .and_then(|g| g.name)
        .unwrap_or_else(|| "الخورس".into());

    let requests: RwSignal<Vec<RegistrationRequest>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let tab: RwSignal<usize> = RwSignal::new(1); // join requests first (live page)
    let status_filter: RwSignal<String> = RwSignal::new("pending".into());
    let all_groups: RwSignal<bool> = RwSignal::new(false);

    let selected = IdSet::new();
    let processing = IdSet::new();
    let banner: RwSignal<Option<String>> = RwSignal::new(None);
    let creds: RwSignal<Option<(String, String, String)>> = RwSignal::new(None);

    // Listener: active khorus scope OR every khorus (incl. legacy groupless
    // docs) — re-subscribed when the scope chip flips.
    let listener_gid = group_id.clone();
    let listener_selected = selected;
    Effect::new(move |prev: Option<bool>| {
        let scope_all = all_groups.get();
        if prev.is_some() && prev != Some(scope_all) {
            listener_selected.clear();
        }
        let opts = if scope_all {
            serde_json::json!({})
        } else {
            serde_json::json!({ "wheres": [["groupId", "==", listener_gid]] })
        };
        let reqs = requests;
        let loaded_s = loaded;
        let guard = interop::subscribe_err(
            "registration_requests",
            opts,
            move |docs: &[DocEntry]| {
                let list: Vec<RegistrationRequest> = docs
                    .iter()
                    .filter_map(|d| {
                        let mut v = d.data.clone();
                        if let Some(map) = v.as_object_mut() {
                            map.insert("id".into(), serde_json::json!(d.id));
                        }
                        serde_json::from_value(v).ok()
                    })
                    .collect();
                reqs.set(list);
                loaded_s.set(true);
            },
            |e| {
                leptos::logging::error!("فشل الاشتراك في الطلبات: {e}");
            },
        );
        REQ_GUARDS.with(|g| {
            *g.borrow_mut() = match guard {
                Ok(g) => vec![g],
                Err(_) => Vec::new(),
            };
        });
        scope_all
    });

    // ---- derivations ----
    let visible: Memo<Vec<RegistrationRequest>> = Memo::new(move |_| {
        let status = status_filter.get();
        let tab_now = tab.get();
        let mut list: Vec<RegistrationRequest> = requests
            .get()
            .into_iter()
            .filter(|r| match tab_now {
                0 => r.kind() == RequestKind::Activity,
                _ => r.kind() == RequestKind::Signup,
            })
            .filter(|r| {
                status == "all" || r.status.clone().unwrap_or_else(|| "pending".into()) == status
            })
            .collect();
        list.sort_by_key(|r| std::cmp::Reverse(r.created_at.clone().unwrap_or_default()));
        list
    });

    let now_ms = js_sys::Date::now() as i64;

    // ---- bulk approve (ConfirmDialog replaces window.confirm) ----
    let bulk_confirm_open: RwSignal<bool> = RwSignal::new(false);
    let bulk_reviewer = reviewer_id.clone();
    let bulk_gid = group_id.clone();
    let bulk_approve: ConfirmFn = std::sync::Arc::new(move |_| {
        let ids: Vec<String> = selected.0.get();
        if ids.is_empty() {
            return;
        }
        bulk_confirm_open.set(false);
        let reqs: Vec<RegistrationRequest> = requests
            .get()
            .into_iter()
            .filter(|r| ids.iter().any(|i| Some(i.as_str()) == r.id.as_deref()))
            .collect();
        let (reviewer, gid) = (bulk_reviewer.clone(), bulk_gid.clone());
        leptos::task::spawn_local(async move {
            let mut ok = 0usize;
            let mut fail = 0usize;
            for req in &reqs {
                let res = match req.kind() {
                    RequestKind::Signup => {
                        acts::approve_signup(req, &reviewer, &gid).await.map(|_| ())
                    }
                    RequestKind::Activity => acts::approve_activity(req, &reviewer, &gid).await,
                };
                match res {
                    Ok(()) => ok += 1,
                    Err(_) => fail += 1,
                }
            }
            if fail == 0 {
                toasts.success(format!("تمت الموافقة على {ok} طلب."));
            } else {
                toasts.info(format!("تمت الموافقة على {ok} طلب — فشل {fail}."));
            }
            selected.clear();
        });
    });

    let ui = RequestUi {
        reviewer_id: reviewer_id.clone(),
        group_id: group_id.clone(),
        group_name: group_name.clone(),
        toasts,
        selected,
        processing,
        banner,
        creds,
        reject_target: RwSignal::new(None),
        reject_reason: RwSignal::new(String::new()),
        reject_whatsapp: RwSignal::new(false),
        reject_open: RwSignal::new(false),
        reject_bulk: RwSignal::new(false),
    };

    // ---- reject confirm (single + bulk) ----
    let ui_reject = ui.clone();
    let confirm_reject: super::Confirm = std::sync::Arc::new(move |_| {
        let ui = ui_reject.clone();
        let reason = ui.reject_reason.get().trim().to_string();
        let bulk = ui.reject_bulk.get();
        let (reviewer, gid, khorus) = (
            ui.reviewer_id.clone(),
            ui.group_id.clone(),
            ui.group_name.clone(),
        );
        leptos::task::spawn_local(async move {
            if bulk {
                let ids: Vec<String> = ui.selected.0.get_untracked();
                let reqs: Vec<RegistrationRequest> = requests
                    .get_untracked()
                    .into_iter()
                    .filter(|r| ids.iter().any(|i| Some(i.as_str()) == r.id.as_deref()))
                    .collect();
                let mut ok = 0usize;
                let mut fail = 0usize;
                for req in &reqs {
                    match acts::reject_request(req, &reviewer, &gid, &reason).await {
                        Ok(()) => ok += 1,
                        Err(_) => fail += 1,
                    }
                }
                if fail == 0 {
                    ui.toasts.success(format!("تم رفض {ok} طلب."));
                } else {
                    ui.toasts.info(format!("تم رفض {ok} طلب — فشل {fail}."));
                }
                ui.selected.clear();
            } else if let Some(req) = ui.reject_target.get_untracked() {
                match acts::reject_request(&req, &reviewer, &gid, &reason).await {
                    Ok(()) => {
                        ui.toasts.success(format!(
                            "تم رفض طلب \"{}\".",
                            req.full_name.clone().unwrap_or_default()
                        ));
                        if ui.reject_whatsapp.get_untracked() {
                            if let Some(phone) = card::phone_of(&req) {
                                super::open_whatsapp(
                                    &phone,
                                    &acts::reject_message(
                                        req.full_name.as_deref().unwrap_or_default(),
                                        &khorus,
                                        &reason,
                                    ),
                                );
                            }
                        }
                    }
                    Err(e) => ui.toasts.error(e.arabic()),
                }
            }
            ui.reject_open.set(false);
            ui.reject_target.set(None);
            ui.reject_reason.set(String::new());
        });
    });

    view! {
        <div class="dd-page req-page">
            // header
            <div class="dd-card reveal req-header">
                <span class="req-header-icon"><Icon name=IconName::Clock/></span>
                <div>
                    <h1 class="adm-title">"طلبات التسجيل والأنشطة"</h1>
                    <p class="adm-sub">"مراجعة طلبات الشمامسة الجدد وطلبات الأنشطة في الخورس النشط"</p>
                </div>
            </div>
            // credentials banner (10s) + WhatsApp share
            <widgets::CredentialsBanner banner=banner creds=creds group_name=group_name.clone()/>
            // tabs + filters
            <widgets::FiltersCard requests=requests tab=tab status_filter=status_filter
                all_groups=all_groups group_name=group_name.clone()/>
            // bulk bar
            <widgets::BulkBar ui=ui.clone() confirm_open=bulk_confirm_open/>
            // list
            {let ui_list = ui.clone();
            move || {
                if !loaded.get() {
                    return vec![view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any()];
                }
                let list = visible.get();
                if list.is_empty() {
                    return vec![view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Clock hint="لا توجد طلبات مطابقة لهذا التصنيف."/>
                        </div>
                    }.into_any()];
                }
                let all_selected = list.iter().all(|r| {
                    r.id.as_deref().map(|id| selected.contains(id)).unwrap_or(false)
                });
                let ids: Vec<String> = list.iter().filter_map(|r| r.id.clone()).collect();
                let toggle_all = {
                    let selected = selected;
                    let ids = ids.clone();
                    move |_: leptos::ev::MouseEvent| {
                        if all_selected {
                            selected.clear();
                        } else {
                            for id in &ids {
                                selected.push(id);
                            }
                        }
                    }
                };
                let mut out: Vec<AnyView> = vec![
                    view! {
                        <button type="button" class="req-select-all" on:click=toggle_all>
                            {if all_selected { "إلغاء تحديد الكل" } else { "تحديد كل الطلبات الظاهرة" }}
                        </button>
                    }.into_any(),
                ];
                for r in list {
                    out.push(view! {
                        <card::RequestCard req=r ui=ui_list.clone() now_ms=now_ms/>
                    }.into_any());
                }
                out
            }}
            // bulk approve confirm
            {move || view! {
                <ConfirmDialog
                    open=bulk_confirm_open
                    message=format!(
                        "سيتم إنشاء حسابات لـ {} طلب. متابعة؟",
                        selected.0.get().len(),
                    )
                    danger=false
                    on_confirm=bulk_approve.clone()/>
            }}
            // reject modal (single + bulk)
            <widgets::RejectModal ui=ui.clone() confirm=confirm_reject.clone()/>
        </div>
    }
    .into_any()
}
