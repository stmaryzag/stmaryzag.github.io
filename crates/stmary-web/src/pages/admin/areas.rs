//! `/admin/areas` — ManageAreas.tsx parity (plan §7): khorus areas CRUD +
//! inline rename (areas are referenced by `users.areaId` — delete leaves
//! dangling references tolerated, live parity).

use std::cell::RefCell;
use std::sync::Arc;

use leptos::prelude::*;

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

thread_local! {
    static AREA_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

fn parse_areas(docs: &[DocEntry]) -> Vec<serde_json::Value> {
    docs.iter()
        .map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            v
        })
        .collect()
}

#[component]
pub fn AreasPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let areas: RwSignal<Vec<serde_json::Value>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let name: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let rename_id: RwSignal<Option<String>> = RwSignal::new(None);
    let rename_value: RwSignal<String> = RwSignal::new(String::new());
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<String>> = RwSignal::new(None);

    Effect::new(move |prev: Option<String>| {
        let gid = groups.active_group_id.get();
        if prev.is_some() && prev != Some(gid.clone()) {
            areas.set(Vec::new());
            loaded.set(false);
        }
        let a = areas;
        let ld = loaded;
        let guard = interop::subscribe_err(
            "areas",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            move |docs: &[DocEntry]| {
                a.set(parse_areas(docs));
                ld.set(true);
            },
            |e| leptos::logging::error!("فشل الاشتراك في المناطق: {e}"),
        );
        if let Ok(g) = guard {
            AREA_GUARDS.with(|s| *s.borrow_mut() = vec![g]);
        }
        gid
    });

    let add = move |_: leptos::ev::MouseEvent| {
        let n = name.get().trim().to_string();
        if n.is_empty() {
            toasts.error("يرجى إدخال اسم المنطقة.");
            return;
        }
        if busy.get() {
            return;
        }
        busy.set(true);
        let gid = groups.active_group_id.get_untracked();
        let doc = serde_json::json!({
            "name": n,
            "groupId": gid,
            "createdAt": interop::now_iso(),
        });
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::add_doc("areas", doc).await {
                Ok(_) => toasts2.success("تمت إضافة المنطقة ✅"),
                Err(e) => toasts2.error(format!("تعذر إضافة المنطقة: {}", e.arabic())),
            }
            name.set(String::new());
            busy.set(false);
        });
    };

    let save_rename: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |id: String| {
        let n = rename_value.get_untracked().trim().to_string();
        if n.is_empty() {
            toasts.error("اسم المنطقة غير صالح.");
            rename_id.set(None);
            return;
        }
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::update_fields(&format!("areas/{id}"), serde_json::json!({ "name": n }))
                .await
            {
                Ok(()) => toasts2.success("تم تحديث اسم المنطقة ✅"),
                Err(e) => toasts2.error(format!("تعذر تحديث الاسم: {}", e.arabic())),
            }
            rename_id.set(None);
        });
    });

    let on_confirm: ConfirmFn = {
        Arc::new(move |_ev| {
            if let Some(id) = pending_del.get() {
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    match interop::del_doc(&format!("areas/{id}")).await {
                        Ok(()) => toasts2.success("تم حذف المنطقة"),
                        Err(e) => toasts2.error(format!("تعذر حذف المنطقة: {}", e.arabic())),
                    }
                });
            }
            pending_del.set(None);
        })
    };

    view! {
        <div class="dd-page ar-page">
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::MapPin/></span>
                <div>
                    <h1 class="adm-title">"مناطق الخورس"</h1>
                    <p class="adm-sub">"إنشاء المناطق وإعادة تسميتها — تُربط بالشمامسة عبر منطقتهم"</p>
                </div>
            </div>
            // add form
            <div class="dd-card reveal act-form">
                <input class="input" placeholder="اسم المنطقة الجديدة *"
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <button type="button" class="btn btn-primary" disabled=move || busy.get()
                    on:click=add>
                    <Icon name=IconName::Plus size=14/>
                    "إضافة منطقة"
                </button>
            </div>
            // the area rows
            {move || {
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = areas.get();
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::MapPin hint="لا مناطق في هذا الخورس بعد."/>
                        </div>
                    }.into_any();
                }
                let save_rename = save_rename.clone();
                list.into_iter().map(move |area| {
                    view! {
                        <AreaRow
                            area=area
                            rename_id=rename_id
                            rename_value=rename_value
                            on_rename=save_rename.clone()
                            pending_del=pending_del
                            confirm_open=confirm_open/>
                    }
                }).collect_view().into_any()
            }}
            <ConfirmDialog
                open=confirm_open
                message="حذف هذه المنطقة؟ ستفقد الشمامسة المرتبطة بها منطقتهم."
                on_confirm=on_confirm/>
        </div>
    }
    .into_any()
}

/// One area row: inline rename + delete.
#[component]
fn AreaRow(
    area: serde_json::Value,
    rename_id: RwSignal<Option<String>>,
    rename_value: RwSignal<String>,
    on_rename: Arc<dyn Fn(String) + Send + Sync>,
    pending_del: RwSignal<Option<String>>,
    confirm_open: RwSignal<bool>,
) -> impl IntoView {
    let id = area
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let aname = area
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let (id_a, id_b, id_c) = (id.clone(), id.clone(), id.clone());
    let name_b = aname.clone();
    let rename = on_rename.clone();
    view! {
        <div class="ar-row">
            <span class="ar-row-icon"><Icon name=IconName::MapPin size=16/></span>
            <div class="tm-row-main">
                // inline rename (button ⇄ input, reactive hidden)
                <button type="button" class="tm-row-name"
                    class:hidden=move || rename_id.get().as_deref() == Some(id_a.as_str())
                    title="إعادة التسمية"
                    on:click=move |_| {
                        rename_value.set(name_b.clone());
                        rename_id.set(Some(id_b.clone()));
                    }>
                    {aname.clone()}
                </button>
                <input class="input tm-rename-input" placeholder="اسم المنطقة"
                    class:hidden=move || rename_id.get().as_deref() != Some(id_c.as_str())
                    prop:value=move || rename_value.get()
                    on:input=move |ev| rename_value.set(event_target_value(&ev))
                    on:change=move |_| rename(id.clone())/>
            </div>
            <button type="button" class="adm-icon-btn" title="حذف المنطقة"
                on:click=move |_| {
                    pending_del.set(Some(area.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string()));
                    confirm_open.set(true);
                }>
                <Icon name=IconName::X size=14/>
            </button>
        </div>
    }
}
