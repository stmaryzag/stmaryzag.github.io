//! The VERBATIM gamification catalog (RUST_REBUILD_PLAN §9.1): the 12-tier
//! `LEVEL_PROGRESSION`, the 12 `BADGES`, and the rank ladder — ported
//! byte-identically from the live `src/lib/gamification.ts` (values, titles,
//! colors, icons, perks, xpRewards, checkKey thresholds).

/// One tier of the 12-level progression (verbatim from LEVEL_PROGRESSION).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelProgression {
    pub level: u32,
    pub title: &'static str,
    pub min_xp: i64,
    pub color: &'static str,
    pub icon: &'static str,
    pub perks: &'static [&'static str],
}

/// 12 tiers — church hymnology + gamification. VERBATIM of the live catalog.
pub const LEVEL_PROGRESSION: [LevelProgression; 12] = [
    LevelProgression {
        level: 1,
        title: "مبتدئ",
        min_xp: 0,
        color: "#94A3B8",
        icon: "🌱",
        perks: &["دخول للوحة الشماس"],
    },
    LevelProgression {
        level: 2,
        title: "طالب",
        min_xp: 100,
        color: "#10B981",
        icon: "📖",
        perks: &["شارة الطالب"],
    },
    LevelProgression {
        level: 3,
        title: "متعلم",
        min_xp: 300,
        color: "#0EA5E9",
        icon: "✨",
        perks: &["شارة المتعلم"],
    },
    LevelProgression {
        level: 4,
        title: "خادم صغير",
        min_xp: 600,
        color: "#06B6D4",
        icon: "🪶",
        perks: &["شارة الخادم الصغير"],
    },
    LevelProgression {
        level: 5,
        title: "مرتل",
        min_xp: 1000,
        color: "#8B5CF6",
        icon: "🎵",
        perks: &["شارة المرتل"],
    },
    LevelProgression {
        level: 6,
        title: "قارئ",
        min_xp: 1500,
        color: "#A855F7",
        icon: "📚",
        perks: &["شارة القارئ"],
    },
    LevelProgression {
        level: 7,
        title: "إبسلمس",
        min_xp: 2200,
        color: "#D946EF",
        icon: "🎼",
        perks: &["شارة الإبصلمس"],
    },
    LevelProgression {
        level: 8,
        title: "أغنسطس",
        min_xp: 3000,
        color: "#EC4899",
        icon: "🕯️",
        perks: &["شارة الأغنسطس"],
    },
    LevelProgression {
        level: 9,
        title: "إشمعن رشاهد",
        min_xp: 4000,
        color: "#F43F5E",
        icon: "👑",
        perks: &["شارة الإشمعن"],
    },
    LevelProgression {
        level: 10,
        title: "شماس",
        min_xp: 5500,
        color: "#F59E0B",
        icon: "✝️",
        perks: &["شارة الشماس الكامل"],
    },
    LevelProgression {
        level: 11,
        title: "شماس رئيسي",
        min_xp: 7500,
        color: "#F5C242",
        icon: "⭐",
        perks: &["شارة الشماس الرئيسي", "هالة ذهبية"],
    },
    LevelProgression {
        level: 12,
        title: "كاهن فخري",
        min_xp: 10000,
        color: "#FFD700",
        icon: "🌟",
        perks: &["شارة الكاهن الفخري", "هالة ملكية"],
    },
];

/// The programmatic `checkKey` of a badge (typed; identical thresholds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckKey {
    FirstAttendance,
    Streak7,
    Streak30,
    PerfectQuiz,
    QuizMaster,
    Subscription3m,
    Top3Month,
    HelpOthers,
    HymnsMaster,
    Level5,
    Level10,
    BirthdayGreeted,
}

/// One achievement — VERBATIM of the live `BADGES` catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub color: &'static str,
    pub xp_reward: i64,
    pub check_key: CheckKey,
    pub requirement: &'static str,
}

/// The 12 badges — VERBATIM of the live catalog (ids, names, xp rewards).
pub const BADGES: [Badge; 12] = [
    Badge {
        id: "first_attendance",
        name: "البداية المباركة",
        description: "سجلت حضورك الأول",
        icon: "🎉",
        color: "#10B981",
        xp_reward: 50,
        check_key: CheckKey::FirstAttendance,
        requirement: "سجل حضور قداس واحد على الأقل",
    },
    Badge {
        id: "streak_7",
        name: "أسبوع الإلتزام",
        description: "حضور 7 قداسات متتالية",
        icon: "🔥",
        color: "#F59E0B",
        xp_reward: 100,
        check_key: CheckKey::Streak7,
        requirement: "7 حضور متتالي",
    },
    Badge {
        id: "streak_30",
        name: "شهر الوفاء",
        description: "حضور 30 قداس متتالي",
        icon: "💎",
        color: "#06B6D4",
        xp_reward: 300,
        check_key: CheckKey::Streak30,
        requirement: "30 حضور متتالي",
    },
    Badge {
        id: "perfect_quiz",
        name: "العقل المستنير",
        description: "اجتياز اختبار بنسبة 100%",
        icon: "🧠",
        color: "#8B5CF6",
        xp_reward: 150,
        check_key: CheckKey::PerfectQuiz,
        requirement: "درجة كاملة في أي اختبار",
    },
    Badge {
        id: "quiz_master",
        name: "فقيه الكنيسة",
        description: "اجتياز 5 اختبارات",
        icon: "🎓",
        color: "#A855F7",
        xp_reward: 250,
        check_key: CheckKey::QuizMaster,
        requirement: "5 اختبارات مجتازة",
    },
    Badge {
        id: "subscription_3m",
        name: "المتشبع بالروح",
        description: "دفع الاشتراك 3 أشهر متتالية",
        icon: "💝",
        color: "#EC4899",
        xp_reward: 100,
        check_key: CheckKey::Subscription3m,
        requirement: "3 اشتراكات شهرية متتالية",
    },
    Badge {
        id: "top_3_month",
        name: "منصة الشرف",
        description: "الوصول للمراكز الثلاثة الأولى شهرياً",
        icon: "🏆",
        color: "#F5C242",
        xp_reward: 200,
        check_key: CheckKey::Top3Month,
        requirement: "مركز 1-3 في الشهر",
    },
    Badge {
        id: "help_others",
        name: "الراعي الأمين",
        description: "ساعدت 5 شمامسة في أفإقاد",
        icon: "🤝",
        color: "#0EA5E9",
        xp_reward: 150,
        check_key: CheckKey::HelpOthers,
        requirement: "5 مهام أفإقاد مكتملة",
    },
    Badge {
        id: "hymns_master",
        name: "مرنم الكنيسة",
        description: "أتممت 20 حصة ألحان",
        icon: "🎵",
        color: "#D946EF",
        xp_reward: 200,
        check_key: CheckKey::HymnsMaster,
        requirement: "20 حصة ألحان",
    },
    Badge {
        id: "level_5",
        name: "المرتل الصاعد",
        description: "وصلت للمستوى 5",
        icon: "📈",
        color: "#8B5CF6",
        xp_reward: 100,
        check_key: CheckKey::Level5,
        requirement: "المستوى 5",
    },
    Badge {
        id: "level_10",
        name: "الشماس الكامل",
        description: "وصلت للمستوى 10",
        icon: "✝️",
        color: "#F59E0B",
        xp_reward: 500,
        check_key: CheckKey::Level10,
        requirement: "المستوى 10",
    },
    Badge {
        id: "birthday_greeted",
        name: "القلب الدافئ",
        description: "استقبلت تهنئة عيد ميلاد",
        icon: "🎂",
        color: "#F43F5E",
        xp_reward: 25,
        check_key: CheckKey::BirthdayGreeted,
        requirement: "استقبل تهنئة بعيد ميلادك",
    },
];

/// Rank tiers derived from the current level (LevelBadge aura detail).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
}

/// Arabic rank info + colors/glow (verbatim of `getRankInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankInfo {
    pub name: &'static str,
    pub color: &'static str,
    pub glow: &'static str,
}

/// `getRankInfo` verbatim: بروونزي/فضي/ذهبي/بلاتيني/ماسي + glow colors.
pub fn get_rank_info(rank: Rank) -> RankInfo {
    match rank {
        Rank::Bronze => RankInfo {
            name: "برونزي",
            color: "#CD7F32",
            glow: "rgba(205, 127, 50, 0.4)",
        },
        Rank::Silver => RankInfo {
            name: "فضي",
            color: "#C0C0C0",
            glow: "rgba(192, 192, 192, 0.4)",
        },
        Rank::Gold => RankInfo {
            name: "ذهبي",
            color: "#FFD700",
            glow: "rgba(255, 215, 0, 0.4)",
        },
        Rank::Platinum => RankInfo {
            name: "بلاتيني",
            color: "#E5E4E2",
            glow: "rgba(229, 228, 226, 0.5)",
        },
        Rank::Diamond => RankInfo {
            name: "ماسي",
            color: "#B9F2FF",
            glow: "rgba(185, 242, 255, 0.5)",
        },
    }
}

/// Rank tier for a given level number (verbatim thresholds).
pub fn rank_for_level(level: u32) -> Rank {
    if level <= 3 {
        Rank::Bronze
    } else if level <= 5 {
        Rank::Silver
    } else if level <= 7 {
        Rank::Gold
    } else if level <= 9 {
        Rank::Platinum
    } else {
        Rank::Diamond
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_verbatim() {
        // 12 tiers, exact thresholds/titles/colors (spot-checked byte-for-byte).
        let mins: Vec<i64> = LEVEL_PROGRESSION.iter().map(|l| l.min_xp).collect();
        assert_eq!(
            mins,
            [0, 100, 300, 600, 1000, 1500, 2200, 3000, 4000, 5500, 7500, 10000]
        );
        assert_eq!(LEVEL_PROGRESSION[0].title, "مبتدئ");
        assert_eq!(LEVEL_PROGRESSION[6].title, "إبسلمس");
        assert_eq!(LEVEL_PROGRESSION[11].title, "كاهن فخري");
        assert_eq!(
            LEVEL_PROGRESSION[10].perks,
            &["شارة الشماس الرئيسي", "هالة ذهبية"]
        );
        assert_eq!(LEVEL_PROGRESSION[11].color, "#FFD700");
        // 12 badges with exact ids and xp rewards.
        assert_eq!(BADGES.len(), 12);
        assert_eq!(BADGES[0].id, "first_attendance");
        assert_eq!(BADGES[0].xp_reward, 50);
        assert_eq!(BADGES[2].xp_reward, 300);
        assert_eq!(BADGES[10].xp_reward, 500);
        assert_eq!(BADGES[11].id, "birthday_greeted");
        assert_eq!(BADGES[11].xp_reward, 25);
    }

    #[test]
    fn rank_info_is_verbatim() {
        assert_eq!(get_rank_info(Rank::Bronze).name, "برونزي");
        assert_eq!(get_rank_info(Rank::Silver).name, "فضي");
        assert_eq!(get_rank_info(Rank::Gold).name, "ذهبي");
        assert_eq!(get_rank_info(Rank::Platinum).name, "بلاتيني");
        assert_eq!(get_rank_info(Rank::Diamond).name, "ماسي");
        assert_eq!(get_rank_info(Rank::Diamond).color, "#B9F2FF");
        assert_eq!(
            get_rank_info(Rank::Platinum).glow,
            "rgba(229, 228, 226, 0.5)"
        );
        assert_eq!(rank_for_level(3), Rank::Bronze);
        assert_eq!(rank_for_level(4), Rank::Silver);
        assert_eq!(rank_for_level(6), Rank::Gold);
        assert_eq!(rank_for_level(8), Rank::Platinum);
        assert_eq!(rank_for_level(10), Rank::Diamond);
        assert_eq!(rank_for_level(12), Rank::Diamond);
    }
}
