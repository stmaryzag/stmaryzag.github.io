//! QuizBuilder question model (split from `builder.rs`): the five kinds,
//! the live `makeQuestion` defaults, the flat `QDraft` (validation +
//! the stored tagged-JSON conversion) and `QSignals` — one dedicated
//! `RwSignal` per draft field so typing never re-renders the card list
//! (only structural add/remove/move touch the outer `Vec` signal).

use leptos::prelude::*;

use stmary_core::model::quiz::{QuizOption, QuizQuestion};

use super::super::new_id;

/// The five question kinds (QuizBuilder QUESTION_TYPE_META keys).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum QKind {
    Single,
    Multiple,
    TrueFalse,
    Audio,
    Text,
}

impl QKind {
    /// The Firestore serde tag.
    pub(super) fn key(self) -> &'static str {
        match self {
            QKind::Single => "single_choice",
            QKind::Multiple => "multiple_choice",
            QKind::TrueFalse => "true_false",
            QKind::Audio => "audio_identify",
            QKind::Text => "text_short",
        }
    }

    /// (Arabic label, short label, hint) — live QUESTION_TYPE_META verbatim.
    pub(super) fn meta(self) -> (&'static str, &'static str, &'static str) {
        match self {
            QKind::Single => ("اختيار من متعدد", "اختيار واحد", "إجابة واحدة صحيحة"),
            QKind::Multiple => ("اختيارات متعددة", "متعدد", "أكثر من إجابة صحيحة"),
            QKind::TrueFalse => ("صح أو خطأ", "صح/خطأ", "سؤال ثنائي الإجابة"),
            QKind::Audio => ("استماع لحن", "استماع", "مقطع صوتي ثم اختيار"),
            QKind::Text => ("إجابة نصية قصيرة", "نصي", "كتابة إجابة قصيرة"),
        }
    }

    pub(super) const ALL: [QKind; 5] = [
        QKind::Single,
        QKind::Multiple,
        QKind::TrueFalse,
        QKind::Audio,
        QKind::Text,
    ];

    pub(super) fn from_key(key: &str) -> QKind {
        match key {
            "multiple_choice" => QKind::Multiple,
            "true_false" => QKind::TrueFalse,
            "audio_identify" => QKind::Audio,
            "text_short" => QKind::Text,
            _ => QKind::Single,
        }
    }
}

/// The flat editing draft (validation + storage conversion view).
#[derive(Clone)]
pub(super) struct QDraft {
    pub id: String,
    pub kind: QKind,
    pub prompt: String,
    pub image_url: String,
    pub audio_url: String,
    pub options: Vec<QuizOption>,
    pub correct: Vec<String>,
    pub correct_text: String,
    pub points: i64,
    pub timer: i64,
    pub explanation: String,
}

impl QDraft {
    /// Live `makeQuestion` defaults (points 5, timer 0; true_false gets the
    /// fixed صح/خطأ options with صح correct; others get 3 blank options).
    pub(super) fn blank(kind: QKind) -> QDraft {
        let mut d = QDraft {
            id: new_id("q"),
            kind,
            prompt: String::new(),
            image_url: String::new(),
            audio_url: String::new(),
            options: Vec::new(),
            correct: Vec::new(),
            correct_text: String::new(),
            points: 5,
            timer: 0,
            explanation: String::new(),
        };
        match kind {
            QKind::TrueFalse => {
                d.options = vec![
                    QuizOption {
                        id: Some("opt_true".into()),
                        text: Some("صح".into()),
                    },
                    QuizOption {
                        id: Some("opt_false".into()),
                        text: Some("خطأ".into()),
                    },
                ];
                d.correct = vec!["opt_true".into()];
            }
            QKind::Text => {}
            _ => {
                d.options = ["الخيار الأول", "الخيار الثاني", "الخيار الثالث"]
                    .into_iter()
                    .map(|t| QuizOption {
                        id: Some(new_id("opt")),
                        text: Some(t.into()),
                    })
                    .collect();
            }
        }
        d
    }

    /// Draft from a stored question (edit mode).
    pub(super) fn from_question(q: &QuizQuestion) -> QDraft {
        QDraft {
            id: q.question_id().unwrap_or_default().to_string(),
            kind: QKind::from_key(q.kind()),
            prompt: q.prompt().unwrap_or("").to_string(),
            image_url: q.image_url().unwrap_or("").to_string(),
            audio_url: q.audio_url().unwrap_or("").to_string(),
            options: q.options().cloned().unwrap_or_default(),
            correct: q.correct_option_ids().cloned().unwrap_or_default(),
            correct_text: q.correct_text_answer().unwrap_or("").to_string(),
            points: q.points(),
            timer: q.timer_seconds().unwrap_or(0),
            explanation: q.explanation().unwrap_or("").to_string(),
        }
    }

    /// Draft → tagged question JSON (the stored shape).
    pub(super) fn to_value(&self) -> serde_json::Value {
        let options: Vec<serde_json::Value> = self
            .options
            .iter()
            .map(|o| serde_json::to_value(o).unwrap_or_default())
            .collect();
        match self.kind {
            QKind::Text => serde_json::json!({
                "type": "text_short",
                "id": self.id,
                "prompt": self.prompt,
                "imageUrl": self.image_url,
                "audioUrl": self.audio_url,
                "correctTextAnswer": self.correct_text,
                "points": self.points,
                "timerSeconds": self.timer,
                "explanation": self.explanation,
            }),
            _ => serde_json::json!({
                "type": self.kind.key(),
                "id": self.id,
                "prompt": self.prompt,
                "imageUrl": self.image_url,
                "audioUrl": self.audio_url,
                "options": options,
                "correctOptionIds": self.correct,
                "points": self.points,
                "timerSeconds": self.timer,
                "explanation": self.explanation,
            }),
        }
    }
}

/// Per-question editing state — every field its own signal (typing only
/// touches these; the outer list stays untouched → no focus-loss re-render).
#[derive(Clone)]
pub(super) struct QSignals {
    pub id: String,
    pub kind: RwSignal<QKind>,
    pub prompt: RwSignal<String>,
    pub image_url: RwSignal<String>,
    pub audio_url: RwSignal<String>,
    pub options: RwSignal<Vec<QuizOption>>,
    pub correct: RwSignal<Vec<String>>,
    pub correct_text: RwSignal<String>,
    pub points: RwSignal<i64>,
    pub timer: RwSignal<i64>,
    pub explanation: RwSignal<String>,
}

impl QSignals {
    pub(super) fn from(d: &QDraft) -> QSignals {
        QSignals {
            id: d.id.clone(),
            kind: RwSignal::new(d.kind),
            prompt: RwSignal::new(d.prompt.clone()),
            image_url: RwSignal::new(d.image_url.clone()),
            audio_url: RwSignal::new(d.audio_url.clone()),
            options: RwSignal::new(d.options.clone()),
            correct: RwSignal::new(d.correct.clone()),
            correct_text: RwSignal::new(d.correct_text.clone()),
            points: RwSignal::new(d.points),
            timer: RwSignal::new(d.timer),
            explanation: RwSignal::new(d.explanation.clone()),
        }
    }

    /// Current snapshot (validation/save).
    pub(super) fn draft(&self) -> QDraft {
        QDraft {
            id: self.id.clone(),
            kind: self.kind.get_untracked(),
            prompt: self.prompt.get_untracked(),
            image_url: self.image_url.get_untracked(),
            audio_url: self.audio_url.get_untracked(),
            options: self.options.get_untracked(),
            correct: self.correct.get_untracked(),
            correct_text: self.correct_text.get_untracked(),
            points: self.points.get_untracked(),
            timer: self.timer.get_untracked(),
            explanation: self.explanation.get_untracked(),
        }
    }
}

/// Sum of the draft points (the auto totalPoints preview).
pub(super) fn total_points(drafts: &[QDraft]) -> i64 {
    drafts.iter().map(|d| d.points).sum()
}

/// Live `validate()` — Arabic messages verbatim.
pub(super) fn validate(drafts: &[QDraft], title: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("يرجى كتابة عنوان الاختبار".into());
    }
    if drafts.is_empty() {
        return Err("يجب إضافة سؤال واحد على الأقل".into());
    }
    for (i, d) in drafts.iter().enumerate() {
        if d.prompt.trim().is_empty() {
            return Err(format!("السؤال رقم {} لا يحتوي على نص", i + 1));
        }
        if d.kind == QKind::Text {
            if d.correct_text.trim().is_empty() {
                return Err(format!("السؤال رقم {} يتطلب إجابة نصية صحيحة", i + 1));
            }
        } else {
            if d.options.len() < 2 {
                return Err(format!(
                    "السؤال رقم {} يجب أن يحتوي على خيارين على الأقل",
                    i + 1
                ));
            }
            if d.correct.is_empty() {
                return Err(format!("السؤال رقم {} لم يتم تحديد إجابة صحيحة له", i + 1));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_defaults_match_live() {
        let single = QDraft::blank(QKind::Single);
        assert_eq!(single.points, 5);
        assert_eq!(single.options.len(), 3);
        assert!(single.correct.is_empty());
        let tf = QDraft::blank(QKind::TrueFalse);
        assert_eq!(
            tf.options
                .iter()
                .map(|o| o.text.clone().unwrap())
                .collect::<Vec<_>>(),
            vec!["صح".to_string(), "خطأ".to_string()]
        );
        assert_eq!(tf.correct, vec!["opt_true".to_string()]);
        assert!(QDraft::blank(QKind::Text).correct_text.is_empty());
    }

    #[test]
    fn draft_round_trips_tagged_shape() {
        let mut d = QDraft::blank(QKind::Audio);
        d.prompt = "ما هذا اللحن؟".into();
        d.audio_url = "https://a.mp3".into();
        d.points = 15;
        d.timer = 30;
        d.explanation = "شرح".into();
        let v = d.to_value();
        assert_eq!(v["type"], "audio_identify");
        assert_eq!(v["audioUrl"], "https://a.mp3");
        assert_eq!(v["timerSeconds"], 30);
        // And back through the core model.
        let q: QuizQuestion = serde_json::from_value(v).unwrap();
        assert_eq!(q.kind(), "audio_identify");
        assert_eq!(QDraft::from_question(&q).audio_url, "https://a.mp3");
        // text_short carries the text answer instead of options.
        let mut t = QDraft::blank(QKind::Text);
        t.correct_text = "جواب".into();
        let v = t.to_value();
        assert_eq!(v["type"], "text_short");
        assert_eq!(v["correctTextAnswer"], "جواب");
        assert!(v.get("options").is_none());
    }

    #[test]
    fn validation_messages_verbatim() {
        assert_eq!(
            validate(&[], "عنوان").unwrap_err(),
            "يجب إضافة سؤال واحد على الأقل"
        );
        let mut d = QDraft::blank(QKind::Single);
        assert_eq!(
            validate(&[d.clone()], "").unwrap_err(),
            "يرجى كتابة عنوان الاختبار"
        );
        assert_eq!(
            validate(&[d.clone()], "ع").unwrap_err(),
            "السؤال رقم 1 لا يحتوي على نص"
        );
        d.prompt = "نص".into();
        assert_eq!(
            validate(&[d.clone()], "ع").unwrap_err(),
            "السؤال رقم 1 لم يتم تحديد إجابة صحيحة له"
        );
        d.correct = vec!["opt_x".into()];
        assert_eq!(validate(&[d.clone()], "ع"), Ok(()));
        let mut t = QDraft::blank(QKind::Text);
        t.prompt = "نص".into();
        assert_eq!(
            validate(&[t], "ع").unwrap_err(),
            "السؤال رقم 1 يتطلب إجابة نصية صحيحة"
        );
    }

    #[test]
    fn total_points_sums_drafts() {
        let mut a = QDraft::blank(QKind::Single);
        a.points = 10;
        let mut b = QDraft::blank(QKind::Text);
        b.points = 15;
        assert_eq!(total_points(&[a, b]), 25);
    }
}
