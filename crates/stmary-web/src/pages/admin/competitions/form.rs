//! The create/edit form (plan §7 `/admin/competitions`): name, description,
//! start/end dates, the participating-khorus multi-select chips, the scoring
//! mode select, the included-categories chips, the optional per-category
//! weights (multipliers), and the active toggle. Edit mode prefills from the
//! target competition and saves via `setDoc`-merge (D3 addition — the live
//! page is create-only).

use std::collections::HashMap;

use leptos::prelude::*;

use stmary_core::model::competition::GroupCompetition;

use super::acts::{competition_doc, validate_form, CATEGORIES};
use super::state::CompState;
use crate::interop;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

/// The scoring-mode options (live select verbatim).
pub(crate) fn scoring_opts() -> Vec<(String, String)> {
    vec![
        ("sum".into(), "مجموع النقاط الكلي".into()),
        ("average_per_deacon".into(), "متوسط النقاط لكل شماس".into()),
    ]
}

/// Toggles one id in a signal-held list (chip select).
fn toggle(list: RwSignal<Vec<String>>, id: &str) {
    list.update(|l| {
        if l.iter().any(|x| x == id) {
            l.retain(|x| x != id);
        } else {
            l.push(id.to_string());
        }
    });
}

#[component]
pub(crate) fn CompetitionForm(
    state: CompState,
    groups: GroupStore,
    toasts: Toasts,
    user_id: String,
    open: RwSignal<bool>,
    editing: RwSignal<Option<GroupCompetition>>,
) -> impl IntoView {
    let name: RwSignal<String> = RwSignal::new(String::new());
    let description: RwSignal<String> = RwSignal::new(String::new());
    let start_date: RwSignal<String> = RwSignal::new(String::new());
    let end_date: RwSignal<String> = RwSignal::new(String::new());
    let parts: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let scoring: RwSignal<String> = RwSignal::new("sum".into());
    let cats: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    // Raw weight inputs per category id ("" = unset).
    let weights: RwSignal<Vec<(String, String)>> = RwSignal::new(
        CATEGORIES
            .iter()
            .map(|(id, _)| ((*id).to_string(), String::new()))
            .collect(),
    );
    let active: RwSignal<bool> = RwSignal::new(true);
    let saving: RwSignal<bool> = RwSignal::new(false);

    // Prefill on open: edit target → its fields; fresh create → reset.
    Effect::new(move |prev: Option<bool>| {
        let now = open.get();
        if now && prev != Some(true) {
            match editing.get_untracked() {
                Some(comp) => {
                    name.set(comp.name.clone().unwrap_or_default());
                    description.set(comp.description.clone().unwrap_or_default());
                    start_date.set(comp.start_date.clone().unwrap_or_default());
                    end_date.set(comp.end_date.clone().unwrap_or_default());
                    parts.set(comp.participating_group_ids.clone().unwrap_or_default());
                    scoring.set(comp.scoring_mode.clone().unwrap_or_else(|| "sum".into()));
                    cats.set(comp.included_categories.clone().unwrap_or_default());
                    let stored = comp.category_weights.clone().unwrap_or_default();
                    weights.set(
                        CATEGORIES
                            .iter()
                            .map(|(id, _)| {
                                let raw =
                                    stored.get(*id).map(|w| w.to_string()).unwrap_or_default();
                                ((*id).to_string(), raw)
                            })
                            .collect(),
                    );
                    active.set(comp.active.unwrap_or(true));
                }
                None => {
                    name.set(String::new());
                    description.set(String::new());
                    start_date.set(String::new());
                    end_date.set(String::new());
                    parts.set(Vec::new());
                    scoring.set("sum".into());
                    cats.set(Vec::new());
                    weights.set(
                        CATEGORIES
                            .iter()
                            .map(|(id, _)| ((*id).to_string(), String::new()))
                            .collect(),
                    );
                    active.set(true);
                }
            }
        }
        now
    });

    let group_chips = move || {
        groups
            .groups
            .get()
            .into_iter()
            .filter_map(|g| {
                let id = g.id?;
                Some((id, g.name.clone().unwrap_or_default()))
            })
            .collect::<Vec<(String, String)>>()
    };

    let save = move |_: leptos::ev::MouseEvent| {
        if saving.get() {
            return;
        }
        let n = name.get().trim().to_string();
        let (s, e) = (start_date.get(), end_date.get());
        if let Err(msg) = validate_form(&n, &s, &e) {
            toasts.error(msg);
            return;
        }
        // Participating list: empty = every khorus (live fallback writes all ids).
        let mut list = parts.get();
        if list.is_empty() {
            list = group_chips().into_iter().map(|(id, _)| id).collect();
        }
        let weights_map: HashMap<String, f64> = weights
            .get()
            .into_iter()
            .filter_map(|(cat, raw)| {
                let parsed = raw.trim().parse::<f64>().ok()?;
                Some((cat, parsed))
            })
            .collect();
        let doc = competition_doc(
            &n,
            &description.get(),
            &s,
            &e,
            &list,
            &scoring.get(),
            &cats.get(),
            &weights_map,
            active.get(),
        );
        saving.set(true);
        let edit_id = editing.get_untracked().and_then(|c| c.id.clone());
        let was_edit = edit_id.is_some();
        let creator = user_id.clone();
        let (toasts2, n2) = (toasts, n);
        leptos::task::spawn_local(async move {
            let result = match edit_id {
                Some(id) => interop::set_doc(&format!("group_competitions/{id}"), doc, true).await,
                None => {
                    let mut doc = doc;
                    if let Some(map) = doc.as_object_mut() {
                        map.insert("createdAt".into(), serde_json::json!(interop::now_iso()));
                        map.insert("createdBy".into(), serde_json::json!(creator));
                    }
                    interop::add_doc("group_competitions", doc)
                        .await
                        .map(|_| ())
                }
            };
            match result {
                Ok(()) => toasts2.success(format!(
                    "تم {} مسابقة «{n2}» بنجاح ✅",
                    if was_edit { "تعديل" } else { "إنشاء" }
                )),
                Err(err) => toasts2.error(format!("فشل إنشاء المسابقة: {}", err.arabic())),
            }
            open.set(false);
            editing.set(None);
            saving.set(false);
            let _ = state;
        });
    };

    view! {
        <div class="dd-card reveal comp-adm-form">
            <h3 class="adm-section-title">
                <Icon name=IconName::Sparkles size=16/>
                {move || {
                    if editing.get().is_some() { "تعديل بيانات المسابقة".to_string() } else { "بيانات المسابقة الجديدة".to_string() }
                }}
            </h3>
            <div class="comp-adm-grid">
                <input class="input" placeholder="اسم المسابقة * (مثال: مسابقة أنبا كاراس الرمضانية)"
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <input class="input" placeholder="وصف مختصر (مثال: مسابقة شهرية تجمع كل الخوارس)"
                    prop:value=move || description.get()
                    on:input=move |ev| description.set(event_target_value(&ev))/>
                <input class="input" type="date" title="تاريخ البداية *"
                    prop:value=move || start_date.get()
                    on:input=move |ev| start_date.set(event_target_value(&ev))/>
                <input class="input" type="date" title="تاريخ النهاية *"
                    prop:value=move || end_date.get()
                    on:input=move |ev| end_date.set(event_target_value(&ev))/>
            </div>
            <label class="req-label">
                <span>"الخوارس المشاركة (فارغ = كل الخوارس)"</span>
                <div class="comp-adm-select-chips">
                    {move || {
                        let selected = parts.get();
                        let active_gid = groups.active_group_id.get_untracked();
                        group_chips().into_iter().map(|(id, gname)| {
                            let is_sel = selected.contains(&id);
                            let mine = id == active_gid;
                            let id2 = id.clone();
                            view! {
                                <button type="button"
                                    class=format!("comp-adm-chip pick {}", if is_sel { "on" } else { "" })
                                    on:click=move |_| toggle(parts, &id2)>
                                    {format!("{}{}", gname, if mine { " ★" } else { "" })}
                                </button>
                            }
                        }).collect_view()
                    }}
                </div>
            </label>
            <div class="comp-adm-grid">
                <label class="req-label">
                    <span>"نظام الاحتساب"</span>
                    <Select value=scoring options=scoring_opts() aria_label="نظام الاحتساب"/>
                </label>
                <label class="req-label comp-adm-toggle">
                    <input type="checkbox"
                        prop:checked=move || active.get()
                        on:change=move |ev| active.set(event_target_checked(&ev))/>
                    <span>{move || format!("المسابقة نشطة؟ — {}", if active.get() { "نشطة" } else { "موقوفة (يُثبت الترتيب عند الإنهاء)" })}</span>
                </label>
            </div>
            <label class="req-label">
                <span>"التصنيفات المُحتسبة (فارغ = كل التصنيفات)"</span>
                <div class="comp-adm-select-chips">
                    {CATEGORIES.iter().map(|(id, label)| {
                        let cat = (*id).to_string();
                        let cat_click = cat.clone();
                        view! {
                            <button type="button"
                                class=move || format!("comp-adm-chip pick {}", if cats.get().contains(&cat) { "on" } else { "" })
                                on:click=move |_| toggle(cats, &cat_click)>
                                {*label}
                            </button>
                        }
                    }).collect_view()}
                </div>
            </label>
            <label class="req-label">
                <span>"أوزان التصنيفات (اختياري) — مضاعف للنقاط"</span>
                <div class="comp-adm-weights">
                    {CATEGORIES.iter().enumerate().map(|(i, (_id, label))| {
                        let idx = i;
                        view! {
                            <label class="comp-adm-weight-in">
                                <span>{*label}</span>
                                <input class="input ltr-token" type="number" step="0.1" min="0" placeholder="1.0" dir="ltr"
                                    prop:value=move || weights.get().get(idx).map(|(_, raw)| raw.clone()).unwrap_or_default()
                                    on:input=move |ev| weights.update(|w| {
                                        if let Some(entry) = w.get_mut(idx) {
                                            entry.1 = event_target_value(&ev);
                                        }
                                    })/>
                            </label>
                        }
                    }).collect_view()}
                </div>
            </label>
            <div class="comp-adm-form-actions">
                <button type="button" class="btn btn-primary" disabled=move || saving.get()
                    on:click=save>
                    <Icon name=IconName::Plus size=14/>
                    {move || if saving.get() { "جاري الحفظ…" } else if editing.get().is_some() { "حفظ التعديلات" } else { "إنشاء المسابقة" }}
                </button>
                <button type="button" class="btn btn-soft"
                    on:click=move |_| {
                        open.set(false);
                        editing.set(None);
                    }>
                    "إلغاء"
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::super::acts::cats_map;
    use super::*;

    #[test]
    fn toggle_adds_then_removes() {
        let list: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
        toggle(list, "chorus_11");
        assert_eq!(list.get_untracked(), vec!["chorus_11".to_string()]);
        toggle(list, "chorus_11");
        assert!(list.get_untracked().is_empty());
        // Chip toggling is strictly add-or-remove (never duplicates).
        toggle(list, "g");
        toggle(list, "g");
        toggle(list, "g");
        assert_eq!(list.get_untracked(), vec!["g".to_string()]);
        toggle(list, "g");
        assert!(list.get_untracked().is_empty());
    }

    #[test]
    fn scoring_options_verbatim() {
        let opts = scoring_opts();
        assert_eq!(opts[0].0, "sum");
        assert_eq!(opts[1].0, "average_per_deacon");
        assert_eq!(opts[1].1, "متوسط النقاط لكل شماس");
    }

    #[test]
    fn cats_map_drops_uncategorized() {
        // Only ids WITH a category survive (the category filter source).
        let acts: Vec<stmary_core::model::activity::ActivityType> = (0..2)
            .map(|i| stmary_core::model::activity::ActivityType {
                id: Some(format!("a{i}")),
                category: if i == 0 { Some("liturgy".into()) } else { None },
                ..Default::default()
            })
            .collect();
        let m = cats_map(&acts);
        assert_eq!(m.len(), 1);
        assert_eq!(m.get("a0").map(String::as_str), Some("liturgy"));
    }
}
