//! Quiz suite pages (plan §7 `/quizzes` row): manager (list), builder
//! (authoring), taker (one-question-per-screen flow) and results (mine vs
//! staff-all). Shared plumbing lives here: the live status-window logic,
//! flat accessors over the tagged `QuizQuestion` enum, the pure answer
//! evaluation used by the taker submit, id generation and time formatting.

pub mod builder;
pub mod manager;
pub mod results;
pub mod taker;

use stmary_core::model::quiz::{Quiz, QuizOption, QuizQuestion, QuizSubmissionAnswer};

// ---------------------------------------------------------------------------
// Clock / time helpers (the web layer's only clock is the JS one).
// ---------------------------------------------------------------------------

/// Epoch ms of an ISO / datetime-local string (`new Date(s)` semantics —
/// local time when the string has no zone); `None` on unparsable input.
pub(crate) fn parse_time_ms(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    if s.is_empty() {
        return None;
    }
    let t = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(s)).get_time();
    t.is_nan().then_some(t)
}

/// Epoch ms now.
pub(crate) fn now_ms() -> f64 {
    js_sys::Date::now()
}

/// `m:ss` (QuizTaker/StudyMaterials `formatTime` parity).
pub(crate) fn fmt_mmss(seconds: i64) -> String {
    let safe = seconds.max(0);
    format!("{}:{:02}", safe / 60, safe % 60)
}

/// Live `newId` parity: `<prefix>_<Date.now>_<rand5>` (clock + entropy via
/// the platform seam — host tests can generate ids without js_sys).
pub(crate) fn new_id(prefix: &str) -> String {
    let rand = crate::platform::rand_u64();
    format!(
        "{}_{}_{}",
        prefix,
        crate::platform::now_epoch_ms_i64(),
        rand % 100_000
    )
}

/// "4 يناير 2026" from an ISO/datetime-local string (`toLocaleDateString`
/// parity, Western digits — the codebase date convention).
pub(crate) fn date_ar(s: &str) -> String {
    let (Some(y), Some(mm), Some(d)) = (s.get(0..4), s.get(5..7), s.get(8..10)) else {
        return String::new();
    };
    let day = d
        .parse::<u32>()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| d.to_string());
    match mm
        .parse::<u32>()
        .ok()
        .and_then(stmary_core::timeutil::month_name_ar)
    {
        Some(m) => format!("{day} {m} {y}"),
        None => format!("{y}-{mm}-{d}"),
    }
}

// ---------------------------------------------------------------------------
// Quiz status window (QuizManager.getQuizStatus parity).
// ---------------------------------------------------------------------------

/// Status key — order matters (inactive > upcoming > ended > active).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum QuizStatus {
    Active,
    Upcoming,
    Ended,
    Inactive,
}

impl QuizStatus {
    /// Arabic label (live verbatim).
    pub(crate) fn label(self) -> &'static str {
        match self {
            QuizStatus::Active => "متاح الآن",
            QuizStatus::Upcoming => "لم يبدأ بعد",
            QuizStatus::Ended => "انتهى موعد التقديم",
            QuizStatus::Inactive => "مغلق مؤقتاً",
        }
    }

    /// Badge tone for the kit badge.
    pub(crate) fn tone(self) -> crate::ui::badge::BadgeTone {
        use crate::ui::badge::BadgeTone;
        match self {
            QuizStatus::Active => BadgeTone::Success,
            QuizStatus::Upcoming => BadgeTone::Warning,
            QuizStatus::Ended | QuizStatus::Inactive => BadgeTone::Danger,
        }
    }

    /// Live `getQuizStatus`: !active → inactive; startDate > now → upcoming;
    /// endDate < now → ended; else active.
    pub(crate) fn of(quiz: &Quiz) -> QuizStatus {
        status_at(
            quiz.active != Some(false),
            parse_time_ms(quiz.start_date.as_deref()),
            parse_time_ms(quiz.end_date.as_deref()),
            now_ms(),
        )
    }
}

/// Pure status decision given parsed window times (host-testable).
pub(crate) fn status_at(
    active: bool,
    start_ms: Option<f64>,
    end_ms: Option<f64>,
    now: f64,
) -> QuizStatus {
    if !active {
        return QuizStatus::Inactive;
    }
    if start_ms.is_some_and(|t| t > now) {
        return QuizStatus::Upcoming;
    }
    if end_ms.is_some_and(|t| t < now) {
        return QuizStatus::Ended;
    }
    QuizStatus::Active
}

// ---------------------------------------------------------------------------
// Flat accessors over the tagged question enum (builder/taker/results views).
// ---------------------------------------------------------------------------

pub(crate) fn q_prompt(q: &QuizQuestion) -> String {
    q.prompt().unwrap_or("").to_string()
}

pub(crate) fn q_options(q: &QuizQuestion) -> Vec<QuizOption> {
    q.options().cloned().unwrap_or_default()
}

pub(crate) fn q_correct_ids(q: &QuizQuestion) -> Vec<String> {
    q.correct_option_ids().cloned().unwrap_or_default()
}

pub(crate) fn q_correct_text(q: &QuizQuestion) -> String {
    q.correct_text_answer().unwrap_or("").to_string()
}

pub(crate) fn q_audio_url(q: &QuizQuestion) -> String {
    q.audio_url().unwrap_or("").to_string()
}

pub(crate) fn q_image_url(q: &QuizQuestion) -> String {
    q.image_url().unwrap_or("").to_string()
}

pub(crate) fn q_explanation(q: &QuizQuestion) -> String {
    q.explanation().unwrap_or("").to_string()
}

pub(crate) fn q_timer_seconds(q: &QuizQuestion) -> i64 {
    q.timer_seconds().unwrap_or(0)
}

/// Pure answer evaluation (QuizTaker.handleSubmit parity): single-family
/// questions need the one correct option; multiple_choice needs exact set
/// equality; text_short is a trimmed, lowercased equality.
pub(crate) fn evaluate_answer(q: &QuizQuestion, ans: Option<&QuizSubmissionAnswer>) -> (bool, i64) {
    let correct_ids = q_correct_ids(q);
    let selected = ans
        .and_then(|a| a.selected_option_ids.clone())
        .unwrap_or_default();
    match q.kind() {
        "single_choice" | "true_false" | "audio_identify" => {
            let ok = selected.first() == correct_ids.first() && correct_ids.len() == 1;
            (ok, if ok { q.points() } else { 0 })
        }
        "multiple_choice" => {
            let mut sel = selected.clone();
            let mut cor = correct_ids.clone();
            sel.sort();
            cor.sort();
            let ok = !cor.is_empty() && sel == cor;
            (ok, if ok { q.points() } else { 0 })
        }
        // text_short
        _ => {
            let txt = ans
                .and_then(|a| a.text_answer.clone())
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let target = q_correct_text(q).trim().to_lowercase();
            let ok = !txt.is_empty() && !target.is_empty() && txt == target;
            (ok, if ok { q.points() } else { 0 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(kind: &str) -> QuizQuestion {
        serde_json::from_value(serde_json::json!({
            "type": kind,
            "id": "q1",
            "prompt": "س؟",
            "options": [
                {"id": "o1", "text": "أ"},
                {"id": "o2", "text": "ب"},
                {"id": "o3", "text": "ج"}
            ],
            "correctOptionIds": ["o1"],
            "correctTextAnswer": "جواب",
            "points": 10
        }))
        .unwrap()
    }

    fn answer(ids: &[&str], text: &str) -> QuizSubmissionAnswer {
        serde_json::from_value(serde_json::json!({
            "questionId": "q1",
            "selectedOptionIds": ids,
            "textAnswer": text
        }))
        .unwrap()
    }

    #[test]
    fn evaluation_matches_live_semantics() {
        // single: first-selected must equal the (single) correct id.
        let q = question("single_choice");
        assert_eq!(evaluate_answer(&q, Some(&answer(&["o1"], ""))), (true, 10));
        assert_eq!(evaluate_answer(&q, Some(&answer(&["o2"], ""))), (false, 0));
        assert_eq!(evaluate_answer(&q, None), (false, 0));
        // multiple: exact set equality (no partial credit) — one of two
        // correct ids selected = wrong.
        let multi: QuizQuestion = serde_json::from_value(serde_json::json!({
            "type": "multiple_choice",
            "id": "qm",
            "prompt": "اختر",
            "options": [
                {"id": "o1", "text": "أ"},
                {"id": "o2", "text": "ب"},
                {"id": "o3", "text": "ج"}
            ],
            "correctOptionIds": ["o1", "o2"],
            "points": 10
        }))
        .unwrap();
        assert_eq!(
            evaluate_answer(&multi, Some(&answer(&["o1"], ""))),
            (false, 0)
        );
        assert_eq!(
            evaluate_answer(&multi, Some(&answer(&["o2", "o1"], ""))),
            (true, 10)
        );
        assert_eq!(
            evaluate_answer(&multi, Some(&answer(&["o1", "o2", "o3"], ""))),
            (false, 0)
        );
        // true_false behaves like single.
        let q = question("true_false");
        assert_eq!(evaluate_answer(&q, Some(&answer(&["o1"], ""))), (true, 10));
        // text: trimmed + lowercased equality; empty never passes.
        let q = question("text_short");
        assert_eq!(
            evaluate_answer(&q, Some(&answer(&[], "  جواب "))),
            (true, 10)
        );
        assert_eq!(
            evaluate_answer(&q, Some(&answer(&[], "جواب آخر"))),
            (false, 0)
        );
        assert_eq!(evaluate_answer(&q, Some(&answer(&[], "   "))), (false, 0));
    }

    #[test]
    fn status_window_order() {
        // Pure decision path (the JS clock/parse live behind `of`).
        assert_eq!(status_at(true, None, None, 100.0), QuizStatus::Active);
        assert_eq!(status_at(false, None, None, 100.0), QuizStatus::Inactive);
        assert_eq!(
            status_at(true, Some(200.0), None, 100.0),
            QuizStatus::Upcoming
        );
        assert_eq!(status_at(true, None, Some(50.0), 100.0), QuizStatus::Ended);
        // Inactive outranks the window (live order: !active first).
        assert_eq!(
            status_at(false, Some(200.0), Some(50.0), 100.0),
            QuizStatus::Inactive
        );
        assert_eq!(
            status_at(true, Some(200.0), Some(50.0), 100.0),
            QuizStatus::Upcoming
        );
    }

    #[test]
    fn time_helpers() {
        assert_eq!(fmt_mmss(0), "0:00");
        assert_eq!(fmt_mmss(65), "1:05");
        assert_eq!(fmt_mmss(-3), "0:00");
    }

    // JS-clock helpers — only meaningful (and runnable) inside the browser.
    #[cfg(target_arch = "wasm32")]
    #[test]
    fn js_time_helpers() {
        assert!(parse_time_ms(Some("2000-01-01T00:00")).is_some());
        assert!(parse_time_ms(None).is_none());
        assert!(parse_time_ms(Some("not a date")).is_none());
        assert!(new_id("q").starts_with("q_"));
    }
}
