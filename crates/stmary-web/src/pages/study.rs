//! `/study` — StudyMaterials parity (plan §7): the 7-subject study library —
//! subject filter chips, khorus + search filters, material cards with the
//! inline shared audio player (one `<audio>` element — only one material
//! plays at a time), expandable notes accordion, attachment/video links and
//! staff CRUD (create/edit/delete modal + delete confirm). Deacons are
//! read-only. Split: `study/` = audio bus + card list + editor modal.

mod audio;
mod list;
mod modal;

use std::cell::RefCell;
use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::study::{StudyMaterial, StudySubject};

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::error_state::ErrorState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use audio::{AudioBus, AudioBusEl};
use list::StudyCard;
use modal::StudyModal;

thread_local! {
    /// The materials listener — one study page alive at a time.
    static STUDY_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// StudyMaterials' own subject table (label + emoji, live verbatim —
/// distinct from the dashboard/manager labels).
pub(crate) fn subject_meta(s: StudySubject) -> (&'static str, &'static str) {
    match s {
        StudySubject::Hymns => ("الألحان والمردات", "🎵"),
        StudySubject::Rituals => ("الطقس الكنسي", "⛪"),
        StudySubject::Coptic => ("اللغة القبطية", "📜"),
        StudySubject::Bible => ("الكتاب المقدس", "📖"),
        StudySubject::Creed => ("العقيدة المسيحية", "✝️"),
        StudySubject::Patrology => ("سير الآباء والشهداء", "📚"),
        StudySubject::Spiritual => ("روحيات ومحاضرات", "🙏"),
        StudySubject::Unknown => ("مواد أخرى", "📚"),
    }
}

/// Parses material snapshots (doc id injected) + the order/createdAt sort.
fn parse_materials(docs: &[DocEntry]) -> Vec<StudyMaterial> {
    let mut list: Vec<StudyMaterial> = docs
        .iter()
        .filter_map(|d| {
            let mut v = d.data.clone();
            if let Some(map) = v.as_object_mut() {
                map.insert("id".into(), serde_json::json!(d.id));
            }
            serde_json::from_value(v).ok()
        })
        .collect();
    list.sort_by_key(|m| std::cmp::Reverse(m.created_at.clone().unwrap_or_default()));
    list
}

#[component]
pub fn StudyPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let user = auth.user.get_untracked();
    let is_staff = user
        .as_ref()
        .map(|u| crate::router::admin_access(Some(u)))
        .unwrap_or(false);

    // Live defaults: staff browse "all", deacons their own chorus.
    let effective = groups.resolve_effective_group_id(user.as_ref());
    let selected_chorus: RwSignal<String> =
        RwSignal::new(if is_staff { "all".into() } else { effective });
    let selected_subject: RwSignal<usize> = RwSignal::new(0); // 0 = الكل, 1..=7
    let search: RwSignal<String> = RwSignal::new(String::new());

    let materials: RwSignal<Vec<StudyMaterial>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let load_error: RwSignal<Option<String>> = RwSignal::new(None);
    // Retry tick — reading it in the sub Effect re-subscribes on demand.
    let retry: RwSignal<u32> = RwSignal::new(0);
    let confirm_open: RwSignal<bool> = RwSignal::new(false);
    let pending_del: RwSignal<Option<StudyMaterial>> = RwSignal::new(None);
    // Modal state: editing None = create mode.
    let modal_open: RwSignal<bool> = RwSignal::new(false);
    let editing: RwSignal<Option<StudyMaterial>> = RwSignal::new(None);
    // The shared card player bus + its single <audio> element.
    let bus = AudioBus::new();

    // Materials listener (whole collection — khorus/subject/search filters
    // are client-side, live parity). Subscription errors surface the
    // ErrorState card; the retry button bumps `retry` → re-subscribe.
    Effect::new(move |_| {
        retry.get(); // dependency: retry bump → re-run → fresh listener
        let m = materials;
        let ld = loaded;
        let err = load_error;
        let guard = interop::subscribe_err(
            "study_materials",
            serde_json::json!({ "orderBy": ["createdAt", "desc"] }),
            move |docs: &[DocEntry]| {
                m.set(parse_materials(docs));
                ld.set(true);
                err.set(None);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في المواد الدراسية: {e}");
                err.set(Some(e.arabic()));
            },
        );
        if let Ok(g) = guard {
            STUDY_GUARDS.with(|s| *s.borrow_mut() = vec![g]);
        }
    });

    let on_delete: ConfirmFn = {
        Arc::new(move |_| {
            if let Some(item) = pending_del.get() {
                let toasts2 = toasts;
                leptos::task::spawn_local(async move {
                    let id = item.id.clone().unwrap_or_default();
                    match interop::del_doc(&format!("study_materials/{id}")).await {
                        Ok(()) => toasts2.success("تم حذف المادة بنجاح."),
                        Err(e) => toasts2.error(format!("تعذّر حذف المادة: {}", e.arabic())),
                    }
                });
            }
            pending_del.set(None);
        })
    };

    view! {
        <div class="dd-page sty-page">
            // the ONE shared audio element (bus events keep the signals live)
            <AudioBusEl bus=bus toasts=toasts/>

            // header
            <div class="dd-card reveal qm-header">
                <span class="quiz-subject-icon gold"><Icon name=IconName::BookOpen/></span>
                <div>
                    <h1 class="adm-title">"المواد الدراسية"</h1>
                    <p class="adm-sub">"مكتبة شاملة للألحان والطقس والكتاب المقدس"</p>
                </div>
            </div>

            // subject chips (horizontal scroll on mobile)
            <div class="dd-card reveal sty-chips">
                <button type="button"
                    class=move || chip_class(selected_subject.get() == 0)
                    on:click=move |_| selected_subject.set(0)>
                    "الكل"
                </button>
                {StudySubject::ALL.iter().enumerate().map(|(i, s)| {
                    let (name, icon) = subject_meta(*s);
                    let idx = i + 1;
                    view! {
                        <button type="button"
                            class=move || chip_class(selected_subject.get() == idx)
                            on:click=move |_| selected_subject.set(idx)>
                            {format!("{icon} {name}")}
                        </button>
                    }
                }).collect_view()}
            </div>

            // filters bar (khorus + search)
            <div class="dd-card reveal sty-filters">
                <select class="select" aria-label="الخورس"
                    disabled=!is_staff
                    on:change=move |ev| selected_chorus.set(event_target_value(&ev))>
                    <option value="all" selected=move || selected_chorus.get() == "all">
                        "جميع الخوارس + المواد العامة"
                    </option>
                    {groups.groups.get().into_iter().map(|g| {
                        let id = g.id.clone().unwrap_or_default();
                        let sel2 = selected_chorus;
                        view! {
                            <option value=id.clone() selected=move || sel2.get() == id>
                                {g.name.clone().unwrap_or_default()}
                            </option>
                        }
                    }).collect_view()}
                </select>
                <input class="input" placeholder="ابحث عن لحن، طقس، موضوع…"
                    prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev))/>
            </div>

            // grid of material cards
            {move || {
                if let Some(msg) = load_error.get() {
                    let retry_click: crate::ui::button::ClickFn =
                        Box::new(move |_| retry.update(|r| *r += 1));
                    return view! {
                        <ErrorState message=msg.clone() on_retry=retry_click/>
                    }.into_any();
                }
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let list = filter_materials(
                    &materials.get(),
                    &selected_chorus.get(),
                    selected_subject.get(),
                    &search.get(),
                );
                if list.is_empty() {
                    let open = {
                        let editing = editing;
                        let modal_open = modal_open;
                        move |_: leptos::ev::MouseEvent| {
                            editing.set(None);
                            modal_open.set(true);
                        }
                    };
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::BookOpen
                                hint="لا توجد مواد دراسية في هذه الفئة بعد — أضف تسجيلات الألحان، شروحات الطقس، أو ملاحظات الكتاب المقدس ليستفيد منها الشمامسة."/>
                                {is_staff.then(|| view! {
                                    <crate::ui::button::Button
                                        variant=crate::ui::button::ButtonVariant::Primary
                                        on_click=Box::new(open)>
                                        <Icon name=IconName::Plus size=14/>
                                        "إضافة مادة جديدة"
                                    </crate::ui::button::Button>
                                })}
                        </div>
                    }.into_any();
                }
                list.into_iter().enumerate().map(|(i, m)| {
                    view! {
                        <StudyCard material=m index=i bus=bus groups=groups is_staff=is_staff
                            editing=editing modal_open=modal_open
                            pending_del=pending_del confirm_open=confirm_open/>
                    }
                }).collect_view().into_any()
            }}

            // floating "إضافة مادة" button for staff
            {is_staff.then(move || {
                let open = {
                    let editing = editing;
                    let modal_open = modal_open;
                    move |_: leptos::ev::MouseEvent| {
                        editing.set(None);
                        modal_open.set(true);
                    }
                };
                view! {
                    <button type="button" class="sty-fab"
                        on:click=open>
                        <Icon name=IconName::Plus/>
                        <span class="sty-fab-label">"إضافة مادة"</span>
                    </button>
                }
            })}

            // create / edit modal
            <StudyModal open=modal_open editing=editing groups=groups toasts=toasts/>

            <ConfirmDialog open=confirm_open
                message="هل أنت متأكد من حذف هذه المادة الدراسية؟ لا يمكن التراجع عن هذا الإجراء."
                on_confirm=on_delete/>
        </div>
    }
    .into_any()
}

/// Filter + sort pipeline (live semantics): khorus ('all' OR selected OR
/// material 'all'), subject chip, search across title/description/content.
fn filter_materials(
    materials: &[StudyMaterial],
    chorus: &str,
    subject: usize,
    search: &str,
) -> Vec<StudyMaterial> {
    let q = search.trim().to_lowercase();
    materials
        .iter()
        .filter(|m| {
            if chorus != "all"
                && m.group_id.as_deref() != Some("all")
                && m.group_id.as_deref() != Some(chorus)
            {
                return false;
            }
            if subject != 0 && m.subject != Some(StudySubject::ALL[subject - 1]) {
                return false;
            }
            if !q.is_empty() {
                let hay = format!(
                    "{} {} {}",
                    m.title.clone().unwrap_or_default(),
                    m.description.clone().unwrap_or_default(),
                    m.content.clone().unwrap_or_default()
                )
                .to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect()
}

fn chip_class(active: bool) -> &'static str {
    if active {
        "sty-chip sty-chip-active"
    } else {
        "sty-chip"
    }
}
