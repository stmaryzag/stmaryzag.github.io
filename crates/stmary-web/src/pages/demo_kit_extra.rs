//! Style-guide part 2 — gamification widgets (§9.2), moments (§9.3), media
//! controls and the PushBanner. Data comes from the core catalog / fake demo
//! rows; the audio sample is a self-generated beep Blob (no network).

use leptos::prelude::*;

use crate::pages::demo_kit::demo_khoruses;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::confetti::Confetti;
use crate::ui::khorus_switcher::KhorusSwitcher;
use crate::ui::leaderboard_row::LeaderboardRow;
use crate::ui::level_badge::LevelBadge;
use crate::ui::medals::{Medal, MedalKind};
use crate::ui::quiz_stepper::QuizStepper;
use crate::ui::sparkline::Sparkline;
use crate::ui::streak_flame::StreakFlame;
use crate::ui::xp_bar::XPBar;

#[component]
fn KitSection(#[prop(into)] label: String, children: Children) -> impl IntoView {
    view! {
        <section class="kit-section reveal">
            <h3 class="kit-label">{label}</h3>
            <div class="kit-body">{children()}</div>
        </section>
    }
}

#[component]
pub fn DemoKitExtra() -> impl IntoView {
    view! {
        <GamificationDemo/>
        <LeaderboardDemo/>
        <KhorusSwitcherDemo/>
        <MediaDemo/>
        <SteppersDemo/>
        <MomentsDemo/>
        <PushDemo/>
    }
}

#[component]
fn GamificationDemo() -> impl IntoView {
    let xp: RwSignal<i64> = RwSignal::new(1_940);
    let confetti: RwSignal<bool> = RwSignal::new(false);
    view! {
        <KitSection label="XPBar + LevelBadge + StreakFlame + Medal + Confetti">
            <XPBar total_xp=xp/>
            <Button
                variant=ButtonVariant::Soft
                on_click=Box::new(move |_| xp.update(|v| {
                    // crossing a tier threshold triggers the live count-up
                    *v = if *v >= 2_200 { 1_500 } else { 2_200 };
                }))
            >"اقفز فوق عتبة مستوى"</Button>
            <div class="kit-row">
                <LevelBadge level=5/>
                <LevelBadge level=8 with_aura=true/>
                <LevelBadge level=11 with_aura=true/>
                <LevelBadge level=12 with_aura=true/>
                <StreakFlame streak=9/>
                <StreakFlame streak=30/>
                <Medal kind=MedalKind::Gold size=36/>
                <Medal kind=MedalKind::Silver size=36/>
                <Medal kind=MedalKind::Bronze size=36/>
            </div>
            <Button
                variant=ButtonVariant::Primary
                on_click=Box::new(move |_| confetti.set(true))
            >"🎉 أطلق القصاصات"</Button>
            <Confetti show=confetti/>
        </KitSection>
    }
}

#[component]
fn LeaderboardDemo() -> impl IntoView {
    let rows: [(u32, &str, Option<String>, i64, bool); 5] = [
        (
            1,
            "يوسف فايز",
            Some("youssef.faiez".to_string()),
            5_800,
            true,
        ),
        (2, "مارك عادل", None, 4_200, false),
        (3, "كميل جورج", None, 3_100, false),
        (4, "بيتر منير", None, 1_850, false),
        (5, "شنودة رامي", None, 940, false),
    ];
    view! {
        <KitSection label="LeaderboardRow — ميداليات + تمييز \"أنا\"">
            {rows
                .iter()
                .map(|(rank, name, username, xp, me)| {
                    let color = demo_khoruses()
                        .get((*rank as usize + 1) % 3)
                        .and_then(|g| g.color.clone());
                    view! {
                        <LeaderboardRow
                            rank=*rank
                            name=(*name).to_string()
                            username=username.clone().unwrap_or_default()
                            color=color.unwrap_or_default()
                            xp=*xp
                            is_me=*me
                        />
                    }
                })
                .collect::<Vec<_>>()}
        </KitSection>
    }
}

#[component]
fn KhorusSwitcherDemo() -> impl IntoView {
    let active: RwSignal<String> = RwSignal::new("chorus_11".into());
    let groups = demo_khoruses();
    let counts = vec![
        ("chorus_11".to_string(), 24u32),
        ("chorus_12".to_string(), 18),
        ("chorus_13".to_string(), 21),
    ];
    view! {
        <KitSection label="KhorusSwitcher — شرائح ملوّنة + عدّ الأعضاء">
            <KhorusSwitcher groups=groups active=active counts=counts/>
        </KitSection>
    }
}

/// Standard base64 (with padding) — keeps the demo WAV a self-contained
/// data URL (no Blob/web-sys constructor quirks, no network).
fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// 0.6s 440Hz beep as a base64 data URL (no network dependency).
fn beep_url() -> String {
    const SR: usize = 22050;
    let n = SR / 2;
    let mut samples: Vec<u8> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f64 / SR as f64;
        let env = (t * 14.0).min(1.0) * (((1.0 - t) * 14.0).min(1.0));
        let v = (2.0 * std::f64::consts::PI * 440.0 * t).sin() * env * 0.5;
        let s = (v * 32767.0) as i16;
        samples.extend_from_slice(&s.to_le_bytes());
    }
    let mut wav: Vec<u8> = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend((SR as u32).to_le_bytes());
    wav.extend((SR as u32 * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(&samples);
    format!("data:audio/wav;base64,{}", b64(&wav))
}

#[component]
fn MediaDemo() -> impl IntoView {
    let url: RwSignal<String> = RwSignal::new(String::new());
    Effect::new(move |seen: Option<String>| {
        if seen.is_none() {
            url.set(beep_url());
        }
        String::new()
    });
    view! {
        <KitSection label="AudioPlayer + FileUpload">
            {move || {
                let src = url.get();
                (!src.is_empty()).then(|| {
                    view! {
                        <crate::ui::audio_player::AudioPlayer
                            src=src
                            title="نغمة تجريبية (مولّدة محليًا)"
                        />
                    }
                })
            }}
            <crate::ui::file_upload::FileUpload label="صورة الشماس (تُضغط إلى 280px)"/>
        </KitSection>
    }
}

#[component]
fn SteppersDemo() -> impl IntoView {
    let answered: RwSignal<usize> = RwSignal::new(3);
    view! {
        <KitSection label="QuizStepper + Sparkline">
            <QuizStepper total=10 answered=answered/>
            <Button
                variant=ButtonVariant::Ghost
                on_click=Box::new(move |_| answered.update(|a| {
                    *a = if *a >= 10 { 0 } else { *a + 1 };
                }))
            >"أجب على السؤال التالي"</Button>
            <Sparkline values=vec![20.0, 45.0, 30.0, 80.0] caption="حضور آخر 4 أسابيع"/>
            <Sparkline values=vec![5.0, 8.0, 3.0, 9.0] caption="حصص الألحان"/>
        </KitSection>
    }
}

#[component]
fn MomentsDemo() -> impl IntoView {
    let rankup: RwSignal<bool> = RwSignal::new(false);
    let welcome: RwSignal<bool> = RwSignal::new(false);
    view! {
        <KitSection label="Moments — مراسم الترقية + الترحيب">
            <div class="kit-row">
                <Button
                    variant=ButtonVariant::Primary
                    on_click=Box::new(move |_| rankup.set(true))
                >"مراسم ترقية المستوى (2.5 ثانية)"</Button>
                <Button
                    variant=ButtonVariant::Soft
                    on_click=Box::new(move |_| welcome.set(true))
                >"شاشة الترحيب بالشارة الأولى"</Button>
            </div>
            <crate::ui::moments::RankUpMoment open=rankup level=7/>
            <crate::ui::moments::WelcomeMoment open=welcome name="يوسف"/>
        </KitSection>
    }
}

#[component]
fn PushDemo() -> impl IntoView {
    view! {
        <KitSection label="PushBanner — تفعيل الإشعارات (يُخفى إذا كانت الصلاحية ممنوحة)">
            <crate::ui::push_banner::PushBanner/>
            <p class="kit-note">"شغّل من متصفح لا يملك صلاحية إشعارات لرؤية البانر."</p>
        </KitSection>
    }
}
