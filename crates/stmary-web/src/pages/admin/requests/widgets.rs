//! Requests-page widgets (split from `requests.rs` for the ≤400-line
//! budget): the approved-credentials banner (10s + WhatsApp share), the
//! tabs/status/scope filter card, the selection bulk bar, and the
//! reject-with-reason modal (single + bulk, optional wa.me link).

use leptos::prelude::*;

use stmary_core::model::request::{RegistrationRequest, RequestKind};

use crate::ui::icon::{Icon, IconName};
use crate::ui::tabs::{TabItem, Tabs};

use super::acts;
use super::RequestUi;

/// Requests of the active tab only (0 = activity, else signup).
fn in_tab(r: &RegistrationRequest, tab: usize) -> bool {
    match tab {
        0 => r.kind() == RequestKind::Activity,
        _ => r.kind() == RequestKind::Signup,
    }
}

/// Count of one status within the active tab.
fn count_status(list: &[RegistrationRequest], tab: usize, status: &str) -> usize {
    list.iter()
        .filter(|r| in_tab(r, tab))
        .filter(|r| r.status.clone().unwrap_or_else(|| "pending".into()) == status)
        .count()
}

/// The approved-credentials banner (10s) + WhatsApp share button.
#[component]
pub(super) fn CredentialsBanner(
    banner: RwSignal<Option<String>>,
    creds: RwSignal<Option<(String, String, String)>>,
    group_name: String,
) -> impl IntoView {
    view! {
        {move || {
            match (banner.get(), creds.get()) {
                (Some(t), creds_now) => {
                    let share = creds_now.map(|(username, password, phone)| {
                        let khorus = group_name.clone();
                        move |_: leptos::ev::MouseEvent| {
                            crate::pages::admin::open_whatsapp(
                                &phone,
                                &acts::credentials_message(&username, &password, &khorus),
                            );
                        }
                    });
                    view! {
                        <div class="req-banner">
                            <Icon name=IconName::Check size=16/>
                            <span class="req-banner-text">{t}</span>
                            {share.map(|s| view! {
                                <button type="button" class="btn btn-soft" on:click=s>
                                    <Icon name=IconName::Send size=14/>
                                    "مشاركة عبر واتساب"
                                </button>
                            })}
                        </div>
                    }.into_any()
                }
                (None, _) => view! { <span/> }.into_any(),
            }
        }}
    }
}

/// Tabs (activity/join) + status filter chips with counts + khorus scope.
#[component]
pub(super) fn FiltersCard(
    requests: RwSignal<Vec<RegistrationRequest>>,
    tab: RwSignal<usize>,
    status_filter: RwSignal<String>,
    all_groups: RwSignal<bool>,
    group_name: String,
) -> impl IntoView {
    let tabs_items = vec![
        TabItem::from("طلبات الأنشطة"),
        TabItem::from("طلبات الانضمام"),
    ];
    view! {
        <div class="dd-card req-filters">
            <Tabs items=tabs_items selected=tab/>
            <div class="req-filter-row">
                {move || {
                    let list = requests.get();
                    let tab_now = tab.get();
                    let pending = count_status(&list, tab_now, "pending");
                    let approved = count_status(&list, tab_now, "approved");
                    let rejected = count_status(&list, tab_now, "rejected");
                    let all = list.iter().filter(|r| in_tab(r, tab_now)).count();
                    [("pending", "قيد المراجعة", pending), ("approved", "مقبول", approved),
                     ("rejected", "مرفوض", rejected), ("all", "الكل", all)]
                        .into_iter()
                        .map(|(key, label, n)| {
                            let key2 = key.to_string();
                            let active = status_filter.get() == key;
                            view! {
                                <button type="button"
                                    class=if active { "req-status-btn active" } else { "req-status-btn" }
                                    on:click=move |_| status_filter.set(key2.clone())>
                                    {format!("{label} ({n})")}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            <div class="req-filter-row">
                <span class="req-scope-label">"الخورس:"</span>
                <button type="button"
                    class=move || if !all_groups.get() { "req-scope-btn active" } else { "req-scope-btn" }
                    on:click=move |_| all_groups.set(false)>
                    {group_name.clone()}
                </button>
                <button type="button"
                    class=move || if all_groups.get() { "req-scope-btn active" } else { "req-scope-btn" }
                    title="يشمل الطلبات القديمة بدون خورس"
                    on:click=move |_| all_groups.set(true)>
                    "كل الخوارس"
                </button>
            </div>
        </div>
    }
}

/// The selection bulk bar (bulk approve / bulk reject / clear selection).
#[component]
pub(super) fn BulkBar(ui: RequestUi, confirm_open: RwSignal<bool>) -> impl IntoView {
    view! {
        {move || {
            let n = ui.selected.0.get().len();
            // Fresh per-render clones for the nested button handlers
            // (borrow the captured context — keeps this closure `Fn`).
            let ui_reject = ui.clone();
            let ui_clear = ui.clone();
            (n > 0).then(move || {
                view! {
                    <div class="req-bulk">
                        <span class="req-bulk-count">
                            <Icon name=IconName::Check size=14/>
                            {format!("{n} طلب محدد")}
                        </span>
                        <button type="button" class="btn btn-primary"
                            on:click=move |_| confirm_open.set(true)>
                            <Icon name=IconName::Check size=14/>"موافقة جماعية"
                        </button>
                        <button type="button" class="btn btn-danger"
                            on:click=move |_| {
                                ui_reject.reject_bulk.set(true);
                                ui_reject.reject_reason.set(String::new());
                                ui_reject.reject_whatsapp.set(false);
                                ui_reject.reject_open.set(true);
                            }>
                            <Icon name=IconName::X size=14/>"رفض جماعي"
                        </button>
                        <button type="button" class="btn btn-ghost"
                            on:click=move |_| ui_clear.selected.clear()>
                            "إلغاء التحديد"
                        </button>
                    </div>
                }
            })
        }}
    }
}

/// The reject-with-reason modal (single request + bulk selection), with the
/// optional "open WhatsApp with the rejection message" toggle.
#[component]
pub(super) fn RejectModal(ui: RequestUi, confirm: super::super::Confirm) -> impl IntoView {
    view! {
        <crate::ui::modal::Modal open=ui.reject_open title="رفض الطلب".to_string()>
            // The children closure re-clones the shared context on every
            // render (borrow, not move — the generated children-closure
            // must stay `Fn`), then owns the fresh clone.
            {{ let ui = ui.clone();
            let confirm = confirm.clone();
            move || {
                let bulk = ui.reject_bulk.get();
                let target = ui.reject_target.get();
                let target_name = target.as_ref()
                    .map(|t| t.full_name.clone().unwrap_or_default())
                    .unwrap_or_default();
                let intro = if bulk {
                    format!("سيتم رفض {} طلب محدد.", ui.selected.0.get().len())
                } else {
                    format!("سيتم رفض طلب {target_name}. يمكنك إدخال سبب اختياري سيتم حفظه في سجل الطلب.")
                };
                let phone = target.as_ref().and_then(super::card::phone_of).unwrap_or_default();
                let ui_wa = ui.clone();
                let ui_input = ui.clone();
                let ui_cancel = ui.reject_open;
                let confirm_btn = confirm.clone();
                view! {
                    <div class="mu-form">
                        <p class="req-reject-intro">{intro}</p>
                        <label class="mu-field">
                            <span>"سبب الرفض (اختياري)"</span>
                            <textarea class="input" rows="3" placeholder="مثال: العمر غير مناسب، المنطقة بعيدة…"
                                prop:value=move || ui_input.reject_reason.get()
                                on:input=move |ev| ui_input.reject_reason.set(event_target_value(&ev))/>
                        </label>
                        {(!bulk && !phone.is_empty()).then(|| view! {
                            <label class="mu-admins-toggle">
                                <input type="checkbox" prop:checked=move || ui_wa.reject_whatsapp.get()
                                    on:change=move |ev| ui_wa.reject_whatsapp.set(event_target_checked(&ev))/>
                                {format!("فتح واتساب لإرسال رسالة الرفض إلى {phone}")}
                            </label>
                        }.into_any())}
                        <div class="confirm-actions">
                            <button type="button" class="btn btn-ghost"
                                on:click=move |_| ui_cancel.set(false)>"إلغاء"</button>
                            <button type="button" class="btn btn-danger"
                                on:click=move |ev: leptos::ev::MouseEvent| confirm_btn(ev)>
                                <Icon name=IconName::X size=14/>"تأكيد الرفض"
                            </button>
                        </div>
                    </div>
                }
                .into_any()
            }}}
        </crate::ui::modal::Modal>
    }
}
