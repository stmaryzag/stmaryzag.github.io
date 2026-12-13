//! `/admin/levels` — ManageLevels.tsx parity (plan §7): the per-khorus XP
//! ladder editor. Docs live at `levels/{groupId}_level_{n}` (deterministic —
//! setDoc upsert); rows CRUD: levelNumber / title / minPoints / badgeColor /
//! icon / description; reads tolerate legacy docs; the default 12-tier
//! ladder stays in `core::gamification` (empty ⇒ default — §9.1).

use std::cell::RefCell;

use leptos::prelude::*;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;

thread_local! {
    static LVL_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// badgeColor quick-set (hex accents).
const BADGE_COLORS: &[(&str, &str)] = &[
    ("#10B981", "أخضر زمردي"),
    ("#3B82F6", "أزرق"),
    ("#8B5CF6", "بنفسجي"),
    ("#EC4899", "وردي"),
    ("#F59E0B", "ذهبي"),
    ("#EF4444", "أحمر"),
];

fn badge_opts() -> Vec<(String, String)> {
    BADGE_COLORS
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

fn parse_levels(docs: &[DocEntry]) -> Vec<serde_json::Value> {
    let mut list: Vec<serde_json::Value> = docs
        .iter()
        .map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            v
        })
        .collect();
    list.sort_by_key(|l| l.get("levelNumber").and_then(|v| v.as_i64()).unwrap_or(999));
    list
}

#[component]
pub fn LevelsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let levels: RwSignal<Vec<serde_json::Value>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    // form state
    let f_number: RwSignal<String> = RwSignal::new("1".into());
    let f_title: RwSignal<String> = RwSignal::new(String::new());
    let f_min: RwSignal<String> = RwSignal::new("0".into());
    let f_color: RwSignal<String> = RwSignal::new("#10B981".into());
    let f_icon: RwSignal<String> = RwSignal::new("✨".into());
    let f_desc: RwSignal<String> = RwSignal::new(String::new());
    // edit target (the deterministic doc id)
    let editing: RwSignal<Option<String>> = RwSignal::new(None);
    let busy: RwSignal<bool> = RwSignal::new(false);
    // delete confirm
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<String>> = RwSignal::new(None);

    Effect::new(move |prev: Option<String>| {
        let gid = groups.active_group_id.get();
        if prev.is_some() && prev != Some(gid.clone()) {
            levels.set(Vec::new());
            loaded.set(false);
        }
        let l = levels;
        let ld = loaded;
        let guard = interop::subscribe_err(
            "levels",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            move |docs: &[DocEntry]| {
                l.set(parse_levels(docs));
                ld.set(true);
            },
            |e| leptos::logging::error!("فشل الاشتراك في المستويات: {e}"),
        );
        if let Ok(g) = guard {
            LVL_GUARDS.with(|s| *s.borrow_mut() = vec![g]);
        }
        gid
    });

    let save = {
        let (groups, toasts, levels, editing) = (groups, toasts, levels, editing);
        let (f_number, f_title, f_min, f_color, f_icon, f_desc, busy) =
            (f_number, f_title, f_min, f_color, f_icon, f_desc, busy);
        move |_: leptos::ev::MouseEvent| {
            let number = f_number.get().parse::<i64>().unwrap_or(0);
            let title = f_title.get().trim().to_string();
            let min_pts = f_min.get().parse::<i64>().unwrap_or(-1);
            if number < 1 {
                toasts.error("رقم المستوى يجب أن يكون 1 أو أكثر.");
                return;
            }
            if title.is_empty() {
                toasts.error("يرجى إدخال عنوان المستوى.");
                return;
            }
            if min_pts < 0 {
                toasts.error("حد النقاط غير صالح.");
                return;
            }
            // Unique levelNumber within the khorus (excluding the edited doc).
            let edit_id = editing.get();
            let conflict = levels.get().iter().any(|l| {
                l.get("levelNumber").and_then(|v| v.as_i64()) == Some(number)
                    && l.get("id").and_then(|v| v.as_str()) != edit_id.as_deref()
            });
            if conflict {
                toasts.error(format!(
                    "يوجد مستوى آخر بنفس الرقم ({number}) في هذا الخورس."
                ));
                return;
            }
            if busy.get() {
                return;
            }
            busy.set(true);
            let gid = groups.active_group_id.get_untracked();
            let doc_id = edit_id
                .clone()
                .unwrap_or_else(|| format!("{gid}_level_{number}"));
            let payload = serde_json::json!({
                "levelNumber": number,
                "title": title,
                "minPoints": min_pts,
                "badgeColor": f_color.get(),
                "icon": f_icon.get().trim(),
                "description": f_desc.get().trim(),
                "groupId": gid,
            });
            let toasts2 = toasts;
            let editing_msg = editing.get().is_some();
            leptos::task::spawn_local(async move {
                let path = format!("levels/{doc_id}");
                match interop::set_doc(&path, payload, false).await {
                    Ok(()) => toasts2.success(if editing_msg {
                        "تم تحديث المستوى بنجاح ✅"
                    } else {
                        "تمت إضافة المستوى الجديد بنجاح ✅"
                    }),
                    Err(e) => toasts2.error(format!("تعذر حفظ المستوى: {}", e.arabic())),
                }
                editing.set(None);
                f_number.set("1".into());
                f_title.set(String::new());
                f_min.set("0".into());
                f_desc.set(String::new());
                busy.set(false);
            });
        }
    };

    let on_confirm: ConfirmFn = {
        std::sync::Arc::new(move |_ev| {
            if let Some(id) = pending_del.get() {
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    match interop::del_doc(&format!("levels/{id}")).await {
                        Ok(()) => toasts2.success("تم حذف المستوى"),
                        Err(e) => toasts2.error(format!("تعذر حذف المستوى: {}", e.arabic())),
                    }
                });
            }
            pending_del.set(None);
        })
    };

    view! {
        <div class="dd-page lvl-page">
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::Trophy/></span>
                <div>
                    <h1 class="adm-title">"سلّم مستويات الخورس"</h1>
                    <p class="adm-sub">"تحرير عتبات النقاط وألقاب المستويات — فارغ يعني السلّم الافتراضي ذا الـ 12 مستوى"</p>
                </div>
            </div>
            // add/edit form
            <div class="dd-card reveal act-form">
                <h3 class="adm-section-title">
                    <Icon name=IconName::Plus size=16/>
                    {move || if editing.get().is_some() { "تعديل مستوى" } else { "مستوى جديد" }}
                </h3>
                <div class="ast-ctl-row">
                    <label class="req-label">
                        <span>"رقم المستوى"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || f_number.get()
                            on:input=move |ev| f_number.set(event_target_value(&ev))/>
                    </label>
                    <label class="req-label">
                        <span>"حد النقاط (XP)"</span>
                        <input class="input" type="number" inputmode="numeric"
                            prop:value=move || f_min.get()
                            on:input=move |ev| f_min.set(event_target_value(&ev))/>
                    </label>
                </div>
                <input class="input" placeholder="عنوان المستوى * (مثال: راهب مخضرم)"
                    prop:value=move || f_title.get()
                    on:input=move |ev| f_title.set(event_target_value(&ev))/>
                <div class="ast-ctl-row">
                    <label class="req-label">
                        <span>"لون الشارة"</span>
                        <Select value=f_color options=badge_opts() aria_label="لون الشارة"/>
                    </label>
                    <label class="req-label">
                        <span>"أيقونة"</span>
                        <input class="input" placeholder="✨"
                            prop:value=move || f_icon.get()
                            on:input=move |ev| f_icon.set(event_target_value(&ev))/>
                    </label>
                </div>
                <input class="input" placeholder="وصف المستوى (اختياري)"
                    prop:value=move || f_desc.get()
                    on:input=move |ev| f_desc.set(event_target_value(&ev))/>
                <button type="button" class="btn btn-primary" disabled=move || busy.get()
                    on:click=save>
                    <Icon name=IconName::Check size=14/>
                    {move || if editing.get().is_some() { "حفظ التعديل" } else { "إضافة المستوى" }}
                </button>
                {move || editing.get().is_some().then(|| view! {
                    <button type="button" class="btn btn-ghost"
                        on:click=move |_| editing.set(None)>
                        "إلغاء التحرير"
                    </button>
                })}
            </div>
            // the ladder rows
            {move || {
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = levels.get();
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Trophy
                                hint="لا مستويات مخصصة — يُستخدم السلّم الافتراضي ذو الـ 12 مستوى."/>
                        </div>
                    }.into_any();
                }
                let edit_row: std::sync::Arc<dyn Fn(serde_json::Value) + Send + Sync> =
                    std::sync::Arc::new({
                        let (editing, f_number, f_title, f_min, f_color, f_icon, f_desc) =
                            (editing, f_number, f_title, f_min, f_color, f_icon, f_desc);
                        move |l: serde_json::Value| {
                            editing.set(Some(
                                l.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            ));
                            f_number.set(
                                l.get("levelNumber")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(1)
                                    .to_string(),
                            );
                            f_title.set(
                                l.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            );
                            f_min.set(
                                l.get("minPoints")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0)
                                    .to_string(),
                            );
                            f_color.set(
                                l.get("badgeColor")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("#10B981")
                                    .to_string(),
                            );
                            f_icon.set(
                                l.get("icon").and_then(|v| v.as_str()).unwrap_or("✨").to_string(),
                            );
                            f_desc.set(
                                l.get("description")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default()
                                    .to_string(),
                            );
                        }
                    });
                let del_row: std::sync::Arc<dyn Fn(serde_json::Value) + Send + Sync> =
                    std::sync::Arc::new(move |l: serde_json::Value| {
                        pending_del.set(Some(
                            l.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                        ));
                        confirm_open.set(true);
                    });
                list.into_iter().map(move |l| {
                    let edit_row = edit_row.clone();
                    let del_row = del_row.clone();
                    let number = l.get("levelNumber").and_then(|v| v.as_i64()).unwrap_or_default();
                    let title = l.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let min_pts = l.get("minPoints").and_then(|v| v.as_i64()).unwrap_or_default();
                    let color = l.get("badgeColor").and_then(|v| v.as_str()).unwrap_or("#10B981").to_string();
                    let icon = l.get("icon").and_then(|v| v.as_str()).unwrap_or("✨").to_string();
                    let desc = l.get("description").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let l2 = l.clone();
                    view! {
                        <div class="lvl-row" style=format!("--lvl: {color}")>
                            <span class="lvl-row-icon">{icon.clone()}</span>
                            <div class="lvl-row-main">
                                <p class="lvl-row-title">
                                    <span class="lvl-row-num">{format!("المستوى {number}")}</span>
                                    {title.clone()}
                                </p>
                                {(!desc.is_empty()).then(|| view! { <p class="adm-muted">{desc.clone()}</p> })}
                                <span class="chip gold">{format!("{min_pts}+ نقطة")}</span>
                            </div>
                            <div class="adm-actions">
                                <button type="button" class="adm-icon-btn" title="تحرير"
                                    on:click=move |_| edit_row(l.clone())>
                                    <Icon name=IconName::Settings size=14/>
                                </button>
                                <button type="button" class="adm-icon-btn" title="حذف"
                                    on:click=move |_| del_row(l2.clone())>
                                    <Icon name=IconName::X size=14/>
                                </button>
                            </div>
                        </div>
                    }
                }).collect_view().into_any()
            }}
            <ConfirmDialog
                open=confirm_open
                message="حذف هذا المستوى؟ سيعود هذا الرقم للسلّم الافتراضي."
                on_confirm=on_confirm/>
        </div>
    }
    .into_any()
}
