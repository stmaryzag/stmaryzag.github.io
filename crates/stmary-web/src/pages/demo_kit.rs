//! Dev-only style-guide route `#/demo/kit` (plan §12 B2 DONE-WHEN):
//! renders EVERY kit component with live demo data — a fake khorus list,
//! leaderboard rows, medals, a generated beep sample. NOT in normal nav and
//! excluded from route guards (dev tool only). Part 1: controls + data
//! display; gamification widgets + moments in `demo_kit_extra`.

use leptos::prelude::*;

use crate::ui::accordion::{AccItem, Accordion};
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::chip::Chip;
use crate::ui::date_input::DateInput;
use crate::ui::dropdown_menu::{DropdownMenu, MenuAction};
use crate::ui::error_state::ErrorState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;
use crate::ui::number_display::{format_grouped, NumberDisplay};
use crate::ui::progress_bar::ProgressBar;
use crate::ui::progress_ring::ProgressRing;
use crate::ui::select::Select;
use crate::ui::stat_card::StatCard;
use crate::ui::table::{Table, TableColumn};
use crate::ui::tabs::{TabItem, Tabs};
use crate::ui::tooltip::Tooltip;

/// Labeled demo section wrapper.
#[component]
fn KitSection(#[prop(into)] label: String, children: Children) -> impl IntoView {
    view! {
        <section class="kit-section reveal">
            <h3 class="kit-label">{label}</h3>
            <div class="kit-body">{children()}</div>
        </section>
    }
}

/// Fake khorus registry shared by the Chip/KhorusSwitcher demos.
pub(crate) fn demo_khoruses() -> Vec<stmary_core::model::group::Group> {
    let g = |id: &str, name: &str, color: &str, order: i64, icon: &str| {
        stmary_core::model::group::Group {
            id: Some(id.into()),
            name: Some(name.into()),
            color: Some(color.into()),
            order: Some(order),
            icon: Some(icon.into()),
            active: Some(true),
            ..Default::default()
        }
    };
    vec![
        g("chorus_11", "الخورس الحادي عشر", "#3B82F6", 11, "🕊️"),
        g("chorus_12", "الخورس الثاني عشر", "#F59E0B", 12, "🎶"),
        g("chorus_13", "الخورس الثالث عشر", "#10B981", 13, "✝️"),
    ]
}

#[component]
pub fn DemoKit() -> impl IntoView {
    view! {
        <div class="kit-page">
            <header class="kit-header no-print">
                <h1>"دليل المكونات (dev)"</h1>
                <p>"#<span class=\"ltr-token\">/demo/kit</span> — كل مكونات التصميم مع بيانات تجريبية"</p>
            </header>
            <StatCardsDemo/>
            <TableDemo/>
            <ChipsBadgesDemo/>
            <ProgressDemo/>
            <InputsDemo/>
            <AvatarsNumbersDemo/>
            <OverlaysDemo/>
            <DropdownAccordionDemo/>
            <crate::pages::demo_kit_extra::DemoKitExtra/>
        </div>
    }
}

#[component]
fn StatCardsDemo() -> impl IntoView {
    let xp: RwSignal<i64> = RwSignal::new(1_840);
    let attendance: RwSignal<i64> = RwSignal::new(128);
    let points: RwSignal<i64> = RwSignal::new(2_450);
    let badges: RwSignal<i64> = RwSignal::new(5);
    view! {
        <KitSection label="StatCard — عدّ تصاعدي + شريحة الفرق">
            <div class="kit-grid">
                <StatCard icon=IconName::Trophy label="إجمالي النقاط" value=points delta=180/>
                <StatCard icon=IconName::Star label="XP" value=xp delta=40/>
                <StatCard icon=IconName::CalendarCheck label="الحضور" value=attendance delta=-2/>
                <StatCard icon=IconName::Award label="الشارات" value=badges/>
            </div>
            <Button
                variant=ButtonVariant::Soft
                on_click=Box::new(move |_| {
                    points.update(|v| *v += 25);
                    xp.update(|v| *v += 12);
                    attendance.update(|v| *v += 1);
                    badges.update(|v| *v += 1);
                })
            >"حدّث الأرقام (عدّ تصاعدي)"</Button>
        </KitSection>
    }
}

#[component]
fn TableDemo() -> impl IntoView {
    let columns: Vec<TableColumn> = vec![
        ("name", "الاسم").into(),
        ("khorus", "الخورس").into(),
        ("points", "النقاط").into(),
        ("level", "المستوى").into(),
    ];
    let khoruses = ["الحادي عشر", "الثاني عشر", "الثالث عشر"];
    let levels = ["طالب", "متعلم", "خادم صغير", "مرتل", "قارئ"];
    let rows: Vec<serde_json::Value> = (1..=120)
        .map(|i| {
            serde_json::json!({
                "name": format!("شمماس رقم {i}"),
                "khorus": khoruses[i % 3],
                "points": 50 * i,
                "level": levels[i % 5],
            })
        })
        .collect();
    let loading: RwSignal<bool> = RwSignal::new(false);
    let loading2 = loading;
    view! {
        <KitSection label="Table — رأس لاصق + ترقيم صفحات (120 صفًا)">
            <Button
                variant=ButtonVariant::Ghost
                on_click=Box::new(move |_| {
                    loading2.set(true);
                    let l = loading2;
                    gloo_timers::callback::Timeout::new(1500, move || l.set(false)).forget();
                })
            >"أظهر حالة التحميل 1.5 ثانية"</Button>
            <Table columns=columns rows=rows loading=loading empty_hint="لا توجد نتائج".to_string()/>
        </KitSection>
    }
}

#[component]
fn ChipsBadgesDemo() -> impl IntoView {
    let khoruses = demo_khoruses();
    let selected: RwSignal<String> = RwSignal::new("chorus_11".into());
    view! {
        <KitSection label="Chip + Badge — شارات ورموز اختيار">
            <div class="kit-row">
                {move || {
                    selected.get();
                    khoruses
                        .iter()
                        .map(|g| {
                            let id = g.id.clone().unwrap_or_default();
                            let name = g.name.clone().unwrap_or_default();
                            let color = g.color.clone();
                            let selected2 = selected;
                            view! {
                                <Chip
                                    label=name
                                    color=color.unwrap_or_default()
                                    selected=selected2.get() == id
                                    on_click=Box::new(move |_| selected2.set(id.clone()))
                                />
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </div>
            <div class="kit-row">
                <Badge tone=BadgeTone::Success>"نشط"</Badge>
                <Badge tone=BadgeTone::Warning>"بانتظار"</Badge>
                <Badge tone=BadgeTone::Danger>"مرفوض"</Badge>
                <Badge tone=BadgeTone::Info>"جديد"</Badge>
                <Badge tone=BadgeTone::Neutral dot=false>"بدون نقطة"</Badge>
            </div>
        </KitSection>
    }
}

#[component]
fn ProgressDemo() -> impl IntoView {
    let pct: RwSignal<f64> = RwSignal::new(42.0);
    view! {
        <KitSection label="ProgressRing + ProgressBar">
            <div class="kit-row">
                <ProgressRing percent=pct label="حفظ"/>
                <ProgressRing percent=RwSignal::new(75.0) color="#F5C242" label="ألحان"/>
                <ProgressRing percent=RwSignal::new(100.0) color="#34D399" label="كامل"/>
            </div>
            <ProgressBar percent=pct label="التقدم"/>
            <Button
                variant=ButtonVariant::Soft
                on_click=Box::new(move |_| pct.update(|p| {
                    *p = if *p >= 100.0 { 0.0 } else { (*p + 8.0).min(100.0) };
                }))
            >"حرّك الشريط"</Button>
        </KitSection>
    }
}

#[component]
fn InputsDemo() -> impl IntoView {
    let date: RwSignal<String> = RwSignal::new("2026-02-06".into());
    let select_val: RwSignal<String> = RwSignal::new("a".into());
    let tab: RwSignal<usize> = RwSignal::new(0);
    view! {
        <KitSection label="DateInput + Select + Tabs + Tooltip">
            <DateInput value=date label="تاريخ الميلاد"/>
            <Select
                value=select_val
                options=vec![
                    ("a".into(), "الخورس الحادي عشر".into()),
                    ("b".into(), "الخورس الثاني عشر".into()),
                ]
            />
            <Tabs
                items=vec![
                    TabItem::from("نقاطي"),
                    TabItem::from("الحضور"),
                    TabItem::from("الاختبارات"),
                ]
                selected=tab
            />
            <Tooltip text="تلميح توضيحي — يظهر عند التحويم وتركيز لوحة المفاتيح">
                <span class="kit-tip-anchor">"مرّر أو ركّز هنا"</span>
            </Tooltip>
        </KitSection>
    }
}

#[component]
fn AvatarsNumbersDemo() -> impl IntoView {
    view! {
        <KitSection label="Avatar + NumberDisplay">
            <div class="kit-row">
                <Avatar name="يوسف فايز" color="#3B82F6"/>
                <Avatar name="مارك عادل" color="#F59E0B" size=AvatarSize::Lg/>
                <Avatar name="كميل" size=AvatarSize::Sm/>
            </div>
            <p class="kit-note">
                <NumberDisplay value=format_grouped(10_000)/>
                " نقطة — أرقام غربية مع فواصل خفيفة"
            </p>
        </KitSection>
    }
}

#[component]
fn OverlaysDemo() -> impl IntoView {
    let modal_open: RwSignal<bool> = RwSignal::new(false);
    let toasts: crate::store::toasts::Toasts = expect_context();
    view! {
        <KitSection label="Modal + Toast + ErrorState + Skeleton">
            <Button on_click=Box::new(move |_| modal_open.set(true))>"افتح نافذة"</Button>
            <Modal open=modal_open title="نافذة تجريبية">
                <p>"محتوى النافذة — ورقة تتجاوز 480px على الهاتف."</p>
            </Modal>
            <div class="kit-row">
                <Button
                    variant=ButtonVariant::Soft
                    on_click=Box::new(move |_| toasts.success("تم الحفظ بنجاح"))
                >"Toast نجاح"</Button>
                <Button
                    variant=ButtonVariant::Soft
                    on_click=Box::new(move |_| toasts.award("🏆 فتحت شارة جديدة!"))
                >"Toast شارة"</Button>
                <Button
                    variant=ButtonVariant::Soft
                    on_click=Box::new(move |_| toasts.error("تعذّر الحفظ"))
                >"Toast خطأ"</Button>
            </div>
            <ErrorState on_retry=Box::new(|_| leptos::logging::log!("retry"))/>
            <crate::ui::skeleton::Skeleton kind=crate::ui::skeleton::SkeletonKind::Row/>
        </KitSection>
    }
}

#[component]
fn DropdownAccordionDemo() -> impl IntoView {
    let actions = vec![
        MenuAction::new("عرض الملف", false, || {}),
        MenuAction::new("تعديل", false, || {}),
        MenuAction::new("حذف", true, || {}),
    ];
    let items = vec![
        AccItem::new("ما هو تطبيق الشمامسة؟", || {
            view! { <p class="acc-text">"نظام متابعة خورس الشمامسة."</p> }.into_any()
        }),
        AccItem::new("كيف أجمع النقاط؟", || {
            view! { <p class="acc-text">"الحضور والاختبارات والمهام والاشتراكات."</p> }.into_any()
        }),
    ];
    view! {
        <KitSection label="DropdownMenu + Accordion + Icon">
            <div class="kit-row">
                <DropdownMenu actions=actions/>
                <span class="kit-row">
                    <Icon name=IconName::Flame/>
                    <Icon name=IconName::Medal/>
                    <Icon name=IconName::Trophy/>
                    <Icon name=IconName::Crown/>
                </span>
            </div>
            <Accordion items=items/>
        </KitSection>
    }
}
