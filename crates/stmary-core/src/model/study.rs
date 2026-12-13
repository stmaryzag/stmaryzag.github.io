//! Study materials models (APP_INVENTORY §4 — the 7-subject library).

use serde::{Deserialize, Serialize};

/// The 7 study subjects (study_materials.subject / quizzes.subject).
/// Unknown future values fall back to [`StudySubject::Unknown`] instead of
/// failing the read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudySubject {
    #[serde(rename = "hymns")]
    Hymns,
    #[serde(rename = "rituals")]
    Rituals,
    #[serde(rename = "coptic")]
    Coptic,
    #[serde(rename = "bible")]
    Bible,
    #[serde(rename = "creed")]
    Creed,
    #[serde(rename = "patrology")]
    Patrology,
    #[serde(rename = "spiritual")]
    Spiritual,
    #[serde(other)]
    Unknown,
}

impl StudySubject {
    /// All seven real subjects in inventory order.
    pub const ALL: [StudySubject; 7] = [
        StudySubject::Hymns,
        StudySubject::Rituals,
        StudySubject::Coptic,
        StudySubject::Bible,
        StudySubject::Creed,
        StudySubject::Patrology,
        StudySubject::Spiritual,
    ];

    /// Arabic label + emoji icon + color (DeaconDashboard SUBJECT_INFO verbatim).
    pub fn info_ar(self) -> (&'static str, &'static str, &'static str) {
        match self {
            StudySubject::Hymns => ("الألحان", "🎵", "#D946EF"),
            StudySubject::Rituals => ("الطقس", "⛪", "#F59E0B"),
            StudySubject::Coptic => ("اللغة القبطية", "📜", "#0EA5E9"),
            StudySubject::Bible => ("الكتاب المقدس", "📖", "#10B981"),
            StudySubject::Creed => ("الإيمان المسيحي", "✝️", "#8B5CF6"),
            StudySubject::Patrology => ("آباء الكنيسة", "📚", "#A855F7"),
            StudySubject::Spiritual => ("روحيات", "🙏", "#F43F5E"),
            StudySubject::Unknown => ("مواد أخرى", "📚", "#64748B"),
        }
    }
}

/// `study_materials` — groupId 'all' or a specific khorus.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StudyMaterial {
    /// Snapshot doc id (injected by the web layer; never written — the C1
    /// `ActivityType` id-injection precedent).
    pub id: Option<String>,
    /// 'all' or group id.
    pub group_id: Option<String>,
    pub subject: Option<StudySubject>,
    pub title: Option<String>,
    pub description: Option<String>,
    /// MP3 recording URL (hymns).
    pub audio_url: Option<String>,
    /// PDF / slides.
    pub attachment_url: Option<String>,
    /// YouTube or video lesson.
    pub video_url: Option<String>,
    /// Textual notes, coptic lyrics, هزات اللحن.
    pub content: Option<String>,
    pub target_stage: Option<String>,
    /// Creator NAME (live writes the display name).
    pub created_by: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: Option<String>,
    #[serde(rename = "order")]
    pub order: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subjects_serde_exact() {
        for (s, v) in [
            (StudySubject::Hymns, "hymns"),
            (StudySubject::Rituals, "rituals"),
            (StudySubject::Coptic, "coptic"),
            (StudySubject::Bible, "bible"),
            (StudySubject::Creed, "creed"),
            (StudySubject::Patrology, "patrology"),
            (StudySubject::Spiritual, "spiritual"),
        ] {
            assert_eq!(
                serde_json::to_value(s)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string)),
                Some(v.to_string())
            );
            assert_eq!(
                serde_json::from_value(serde_json::Value::String(v.to_string())).ok(),
                Some(s)
            );
        }
        assert_eq!(StudySubject::ALL.len(), 7);
    }

    #[test]
    fn unknown_subject_never_fails_a_read() {
        let m: StudyMaterial = serde_json::from_str(r#"{"subject":"future_subject","title":"t"}"#)
            .ok()
            .unwrap_or_default();
        assert_eq!(m.subject, Some(StudySubject::Unknown));
        // The Unknown variant round-trips under its own name (never fails a read).
    }

    #[test]
    fn subject_info_ar_matches_live() {
        assert_eq!(StudySubject::Hymns.info_ar(), ("الألحان", "🎵", "#D946EF"));
        assert_eq!(
            StudySubject::Coptic.info_ar(),
            ("اللغة القبطية", "📜", "#0EA5E9")
        );
        assert_eq!(
            StudySubject::Patrology.info_ar(),
            ("آباء الكنيسة", "📚", "#A855F7")
        );
        assert_eq!(
            StudySubject::Spiritual.info_ar(),
            ("روحيات", "🙏", "#F43F5E")
        );
    }

    #[test]
    fn study_material_round_trips() {
        let m: StudyMaterial = serde_json::from_str(
            r#"{
                "groupId": "all",
                "subject": "hymns",
                "title": "الفاي إبفي إبراهيم",
                "description": "لحن البركة",
                "audioUrl": "https://example.com/x.mp3",
                "attachmentUrl": null,
                "videoUrl": null,
                "content": "هزات اللحن",
                "targetStage": "إبتدائي",
                "createdBy": "خادم",
                "createdAt": "2026-01-01T00:00:00Z",
                "order": 2
            }"#,
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(m.group_id.as_deref(), Some("all"));
        assert_eq!(m.id, None);
        assert_eq!(m.subject, Some(StudySubject::Hymns));
        assert_eq!(m.target_stage.as_deref(), Some("إبتدائي"));
        assert_eq!(m.order, Some(2));
        let out = serde_json::to_string(&m).ok().unwrap_or_default();
        assert!(out.contains("\"audioUrl\":\"https://example.com/x.mp3\""));
        assert!(out.contains("\"order\":2"));
    }
}
