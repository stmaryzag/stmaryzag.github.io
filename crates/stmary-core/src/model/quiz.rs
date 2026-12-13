//! Quiz models (APP_INVENTORY §4 + plan §5.3).
//!
//! `quizzes.questions[]` is an internally-tagged enum (`#[serde(tag = "type")]`,
//! snake_case variants: single_choice / multiple_choice / true_false /
//! audio_identify / text_short) replicating the live flat question objects.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::study::StudySubject;

/// One quiz answer option.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuizOption {
    pub id: Option<String>,
    pub text: Option<String>,
}

/// A quiz question — internally tagged by its `type` field; variant fields
/// are camelCase (`rename_all_fields`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum QuizQuestion {
    SingleChoice {
        id: Option<String>,
        prompt: Option<String>,
        image_url: Option<String>,
        audio_url: Option<String>,
        options: Option<Vec<QuizOption>>,
        correct_option_ids: Option<Vec<String>>,
        points: Option<i64>,
        timer_seconds: Option<i64>,
        explanation: Option<String>,
        required: Option<bool>,
    },
    MultipleChoice {
        id: Option<String>,
        prompt: Option<String>,
        image_url: Option<String>,
        audio_url: Option<String>,
        options: Option<Vec<QuizOption>>,
        correct_option_ids: Option<Vec<String>>,
        points: Option<i64>,
        timer_seconds: Option<i64>,
        explanation: Option<String>,
        required: Option<bool>,
    },
    TrueFalse {
        id: Option<String>,
        prompt: Option<String>,
        image_url: Option<String>,
        audio_url: Option<String>,
        options: Option<Vec<QuizOption>>,
        correct_option_ids: Option<Vec<String>>,
        points: Option<i64>,
        timer_seconds: Option<i64>,
        explanation: Option<String>,
        required: Option<bool>,
    },
    AudioIdentify {
        id: Option<String>,
        prompt: Option<String>,
        image_url: Option<String>,
        audio_url: Option<String>,
        options: Option<Vec<QuizOption>>,
        correct_option_ids: Option<Vec<String>>,
        points: Option<i64>,
        timer_seconds: Option<i64>,
        explanation: Option<String>,
        required: Option<bool>,
    },
    TextShort {
        id: Option<String>,
        prompt: Option<String>,
        image_url: Option<String>,
        audio_url: Option<String>,
        correct_text_answer: Option<String>,
        points: Option<i64>,
        timer_seconds: Option<i64>,
        explanation: Option<String>,
        required: Option<bool>,
    },
}

impl Default for QuizQuestion {
    fn default() -> Self {
        QuizQuestion::SingleChoice {
            id: None,
            prompt: None,
            image_url: None,
            audio_url: None,
            options: None,
            correct_option_ids: None,
            points: None,
            timer_seconds: None,
            explanation: None,
            required: None,
        }
    }
}

impl QuizQuestion {
    /// The question `id` regardless of variant.
    pub fn question_id(&self) -> Option<&str> {
        match self {
            QuizQuestion::SingleChoice { id, .. }
            | QuizQuestion::MultipleChoice { id, .. }
            | QuizQuestion::TrueFalse { id, .. }
            | QuizQuestion::AudioIdentify { id, .. }
            | QuizQuestion::TextShort { id, .. } => id.as_deref(),
        }
    }

    /// The question `points` regardless of variant.
    pub fn points(&self) -> i64 {
        match self {
            QuizQuestion::SingleChoice { points, .. }
            | QuizQuestion::MultipleChoice { points, .. }
            | QuizQuestion::TrueFalse { points, .. }
            | QuizQuestion::AudioIdentify { points, .. }
            | QuizQuestion::TextShort { points, .. } => points.unwrap_or(0),
        }
    }

    /// The serde tag of the variant ("single_choice", "multiple_choice",
    /// "true_false", "audio_identify", "text_short").
    pub fn kind(&self) -> &'static str {
        match self {
            QuizQuestion::SingleChoice { .. } => "single_choice",
            QuizQuestion::MultipleChoice { .. } => "multiple_choice",
            QuizQuestion::TrueFalse { .. } => "true_false",
            QuizQuestion::AudioIdentify { .. } => "audio_identify",
            QuizQuestion::TextShort { .. } => "text_short",
        }
    }

    /// The question `prompt` regardless of variant.
    pub fn prompt(&self) -> Option<&str> {
        match self {
            QuizQuestion::SingleChoice { prompt, .. }
            | QuizQuestion::MultipleChoice { prompt, .. }
            | QuizQuestion::TrueFalse { prompt, .. }
            | QuizQuestion::AudioIdentify { prompt, .. }
            | QuizQuestion::TextShort { prompt, .. } => prompt.as_deref(),
        }
    }

    /// The question `imageUrl` regardless of variant.
    pub fn image_url(&self) -> Option<&str> {
        match self {
            QuizQuestion::SingleChoice { image_url, .. }
            | QuizQuestion::MultipleChoice { image_url, .. }
            | QuizQuestion::TrueFalse { image_url, .. }
            | QuizQuestion::AudioIdentify { image_url, .. }
            | QuizQuestion::TextShort { image_url, .. } => image_url.as_deref(),
        }
    }

    /// The question `audioUrl` regardless of variant.
    pub fn audio_url(&self) -> Option<&str> {
        match self {
            QuizQuestion::SingleChoice { audio_url, .. }
            | QuizQuestion::MultipleChoice { audio_url, .. }
            | QuizQuestion::TrueFalse { audio_url, .. }
            | QuizQuestion::AudioIdentify { audio_url, .. }
            | QuizQuestion::TextShort { audio_url, .. } => audio_url.as_deref(),
        }
    }

    /// The question `timerSeconds` regardless of variant.
    pub fn timer_seconds(&self) -> Option<i64> {
        match self {
            QuizQuestion::SingleChoice { timer_seconds, .. }
            | QuizQuestion::MultipleChoice { timer_seconds, .. }
            | QuizQuestion::TrueFalse { timer_seconds, .. }
            | QuizQuestion::AudioIdentify { timer_seconds, .. }
            | QuizQuestion::TextShort { timer_seconds, .. } => *timer_seconds,
        }
    }

    /// The question `explanation` regardless of variant.
    pub fn explanation(&self) -> Option<&str> {
        match self {
            QuizQuestion::SingleChoice { explanation, .. }
            | QuizQuestion::MultipleChoice { explanation, .. }
            | QuizQuestion::TrueFalse { explanation, .. }
            | QuizQuestion::AudioIdentify { explanation, .. }
            | QuizQuestion::TextShort { explanation, .. } => explanation.as_deref(),
        }
    }

    /// The option list (single/multiple/true_false/audio_identify only).
    pub fn options(&self) -> Option<&Vec<QuizOption>> {
        match self {
            QuizQuestion::SingleChoice { options, .. }
            | QuizQuestion::MultipleChoice { options, .. }
            | QuizQuestion::TrueFalse { options, .. }
            | QuizQuestion::AudioIdentify { options, .. } => options.as_ref(),
            QuizQuestion::TextShort { .. } => None,
        }
    }

    /// The `correctOptionIds` list (option-based variants only).
    pub fn correct_option_ids(&self) -> Option<&Vec<String>> {
        match self {
            QuizQuestion::SingleChoice {
                correct_option_ids, ..
            }
            | QuizQuestion::MultipleChoice {
                correct_option_ids, ..
            }
            | QuizQuestion::TrueFalse {
                correct_option_ids, ..
            }
            | QuizQuestion::AudioIdentify {
                correct_option_ids, ..
            } => correct_option_ids.as_ref(),
            QuizQuestion::TextShort { .. } => None,
        }
    }

    /// The `correctTextAnswer` (text_short only).
    pub fn correct_text_answer(&self) -> Option<&str> {
        match self {
            QuizQuestion::TextShort {
                correct_text_answer,
                ..
            } => correct_text_answer.as_deref(),
            _ => None,
        }
    }
}

/// `quizzes`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Quiz {
    pub id: Option<String>,
    /// 'all' or group id.
    pub group_id: Option<String>,
    pub subject: Option<StudySubject>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub instructions: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// 0 = unlimited (default 15 in the builder).
    pub time_limit_minutes: Option<i64>,
    /// default 60.
    pub passing_percentage: Option<i64>,
    pub points_reward: Option<i64>,
    pub shuffle_questions: Option<bool>,
    pub show_results_immediately: Option<bool>,
    pub show_correct_answers: Option<bool>,
    pub allow_retake: Option<bool>,
    pub questions: Option<Vec<QuizQuestion>>,
    /// Auto-computed sum.
    pub total_points: Option<i64>,
    pub active: Option<bool>,
    pub created_by: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: Option<String>,
}

impl Quiz {
    /// Sum of question points (the auto `totalPoints`).
    pub fn compute_total_points(&self) -> i64 {
        self.questions
            .as_ref()
            .map(|qs| qs.iter().map(|q| q.points()).sum())
            .unwrap_or(0)
    }
}

/// Typed answer object inside `quiz_submissions.answers` (the map itself is
/// loose `Value` per plan §5.3; this struct is the typed view for stage E1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuizSubmissionAnswer {
    pub question_id: Option<String>,
    pub selected_option_ids: Option<Vec<String>>,
    pub text_answer: Option<String>,
    pub is_correct: Option<bool>,
    pub awarded_points: Option<i64>,
    pub time_spent_seconds: Option<i64>,
}

/// `quiz_submissions` — doc id `${quizId}_${deaconId}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuizSubmission {
    pub id: Option<String>,
    pub quiz_id: Option<String>,
    pub quiz_title: Option<String>,
    pub deacon_id: Option<String>,
    pub deacon_name: Option<String>,
    pub group_id: Option<String>,
    pub score: Option<i64>,
    pub total_points: Option<i64>,
    pub percentage: Option<i64>,
    pub passed: Option<bool>,
    pub points_awarded: Option<i64>,
    pub submitted_at: Option<String>,
    /// Loose map: questionId → answer object (plan §5.3).
    pub answers: Option<HashMap<String, serde_json::Value>>,
    pub reviewed_by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_accessors_cover_every_variant() {
        let single: QuizQuestion = serde_json::from_str(
            r#"{"id":"q1","type":"single_choice","prompt":"س؟","imageUrl":"i.png","audioUrl":"a.mp3","options":[{"id":"o1","text":"أ"}],"correctOptionIds":["o1"],"points":10,"timerSeconds":25,"explanation":"لأن"}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(single.prompt(), Some("س؟"));
        assert_eq!(single.image_url(), Some("i.png"));
        assert_eq!(single.audio_url(), Some("a.mp3"));
        assert_eq!(single.timer_seconds(), Some(25));
        assert_eq!(single.explanation(), Some("لأن"));
        assert_eq!(single.options().map(|o| o.len()), Some(1));
        assert_eq!(single.correct_option_ids().map(|c| c.len()), Some(1));
        assert!(single.correct_text_answer().is_none());
        // text_short: options/correctOptionIds are None, correctTextAnswer set.
        let text: QuizQuestion = serde_json::from_str(
            r#"{"id":"q2","type":"text_short","prompt":"اكتب","correctTextAnswer":"جواب","points":5}"#,
        )
        .ok()
        .unwrap_or_default();
        assert!(text.options().is_none());
        assert!(text.correct_option_ids().is_none());
        assert_eq!(text.correct_text_answer(), Some("جواب"));
        assert_eq!(text.timer_seconds(), None);
    }

    #[test]
    fn questions_tagged_enum_all_five_types() {
        let cases = [
            (
                r#"{"id":"q1","type":"single_choice","prompt":"سؤال؟","options":[{"id":"o1","text":"نعم"},{"id":"o2","text":"لا"}],"correctOptionIds":["o1"],"points":10}"#,
                "single_choice",
            ),
            (
                r#"{"id":"q2","type":"multiple_choice","prompt":"اختر","correctOptionIds":["o1","o2"],"points":20}"#,
                "multiple_choice",
            ),
            (
                r#"{"id":"q3","type":"true_false","prompt":"صح أم خطأ","correctOptionIds":["t"],"points":5}"#,
                "true_false",
            ),
            (
                r#"{"id":"q4","type":"audio_identify","prompt":"ما هذا اللحن؟","audioUrl":"https://a.mp3","correctOptionIds":["o2"],"points":15,"timerSeconds":30}"#,
                "audio_identify",
            ),
            (
                r#"{"id":"q5","type":"text_short","prompt":"أكتب الرد","correctTextAnswer":"جواب","points":10,"explanation":"شرح"}"#,
                "text_short",
            ),
        ];
        for (json, expected_kind) in cases {
            let q: Option<QuizQuestion> = serde_json::from_str(json).ok();
            assert!(q.is_some(), "parse {json}");
            let q = q.unwrap_or_default();
            assert_eq!(q.kind(), expected_kind, "variant of {json}");
            // Round trip keeps the flat camelCase shape + tag.
            let out = serde_json::to_string(&q).ok().unwrap_or_default();
            assert!(out.contains("\"type\":"), "tag kept in {out}");
        }
    }

    #[test]
    fn question_accessors() {
        let q: QuizQuestion = serde_json::from_str(
            r#"{"id":"q1","type":"single_choice","points":12,"options":[{"id":"o1","text":"a"}],"correctOptionIds":["o1"]}"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(q.question_id(), Some("q1"));
        assert_eq!(q.points(), 12);
        let default_q = QuizQuestion::default();
        assert_eq!(default_q.points(), 0);
    }

    #[test]
    fn quiz_round_trips_live_shape() {
        let json = r#"{
            "id": "quiz1",
            "groupId": "chorus_11",
            "subject": "hymns",
            "title": "اختبار الألحان",
            "description": "",
            "instructions": "اقرأ جيداً",
            "startDate": "2026-01-01",
            "endDate": "2026-01-31",
            "timeLimitMinutes": 15,
            "passingPercentage": 60,
            "pointsReward": 100,
            "shuffleQuestions": true,
            "showResultsImmediately": true,
            "showCorrectAnswers": false,
            "allowRetake": false,
            "questions": [
                {"id":"q1","type":"single_choice","prompt":"?","options":[{"id":"o1","text":"a"}],"correctOptionIds":["o1"],"points":60}
            ],
            "totalPoints": 60,
            "active": true,
            "createdBy": "uid",
            "createdByName": "خادم",
            "createdAt": "2026-01-01T00:00:00Z"
        }"#;
        let q: Quiz = serde_json::from_str(json).ok().unwrap_or_default();
        assert_eq!(q.subject, Some(StudySubject::Hymns));
        assert_eq!(q.passing_percentage, Some(60));
        assert_eq!(q.time_limit_minutes, Some(15));
        assert_eq!(q.compute_total_points(), 60);
        assert_eq!(q.total_points, Some(60));
        let out = serde_json::to_string(&q).ok().unwrap_or_default();
        assert!(out.contains("\"timeLimitMinutes\":15"));
        assert!(out.contains("\"correctOptionIds\":[\"o1\"]"));
    }

    #[test]
    fn submission_loose_answers_map() {
        let json = r#"{
            "id": "quiz1_uid9",
            "quizId": "quiz1",
            "quizTitle": "اختبار الألحان",
            "deaconId": "uid9",
            "deaconName": "يوسف",
            "groupId": "chorus_11",
            "score": 60,
            "totalPoints": 60,
            "percentage": 100,
            "passed": true,
            "pointsAwarded": 100,
            "submittedAt": "2026-01-05T12:00:00Z",
            "answers": {
                "q1": {"questionId":"q1","selectedOptionIds":["o1"],"isCorrect":true,"awardedPoints":60}
            }
        }"#;
        let s: QuizSubmission = serde_json::from_str(json).ok().unwrap_or_default();
        assert_eq!(s.id.as_deref(), Some("quiz1_uid9"));
        assert_eq!(s.percentage, Some(100));
        assert_eq!(s.passed, Some(true));
        let answers = s.answers.unwrap_or_default();
        let a = answers.get("q1").cloned().unwrap_or_default();
        let typed: QuizSubmissionAnswer = serde_json::from_value(a).ok().unwrap_or_default();
        assert_eq!(typed.is_correct, Some(true));
        assert_eq!(typed.awarded_points, Some(60));
        // Empty map shape (live default `{}`).
        let empty: QuizSubmission = serde_json::from_str(r#"{"answers":{}}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(empty.answers.map(|m| m.len()), Some(0));
    }
}
