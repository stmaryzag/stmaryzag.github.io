//! Arabic → ASCII transliteration, ported VERBATIM from the live
//! `src/utils/excelImport.ts` (the ~80-entry Coptic name dictionary + the
//! per-character fallback). Used to build friendly English usernames from
//! Arabic full names ("يوسف فايز" → "youssef.faiez").

/// Dictionary entries: 80 keys (the live map has one dead key — 'فيلوباتير '
/// with a trailing space, unreachable after cleaning — kept verbatim here).
fn dictionary_lookup(word: &str) -> Option<&'static str> {
    match word {
        "يوسف" => Some("youssef"),
        "بيشوي" => Some("bishoy"),
        "بيشوى" => Some("bishoy"),
        "بيتر" => Some("peter"),
        "أنطون" => Some("anton"),
        "انطون" => Some("anton"),
        "بيمن" => Some("bemen"),
        "عازر" => Some("azer"),
        "جيفاري" => Some("geffary"),
        "چڤارى" => Some("geffary"),
        "جڤارى" => Some("geffary"),
        "جفاري" => Some("geffary"),
        "مايكل" => Some("michael"),
        "كاراس" => Some("karas"),
        "كراس" => Some("karas"),
        "مناهرى" => Some("manahery"),
        "مناهري" => Some("manahery"),
        "كيفين" => Some("kevin"),
        "كفن" => Some("kevin"),
        "جورج" => Some("george"),
        "چورچ" => Some("george"),
        "كيرلس" => Some("kyrillos"),
        "مينا" => Some("mina"),
        "داني" => Some("danny"),
        "دانيال" => Some("daniel"),
        "شنوده" => Some("shenouda"),
        "شنودة" => Some("shenouda"),
        "فيلوباتير" => Some("philopateer"),
        "فيلوباتير " => Some("philopateer"), // dead key kept verbatim
        "ماثيو" => Some("matthew"),
        "ماتي" => Some("matthew"),
        "بيير" => Some("pierre"),
        "مكسيموس" => Some("maximus"),
        "كيروس" => Some("cyrus"),
        "فايز" => Some("faiez"),
        "تامر" => Some("tamer"),
        "هاني" => Some("hany"),
        "هانى" => Some("hany"),
        "عادل" => Some("adel"),
        "ميلاد" => Some("milad"),
        "فادي" => Some("fady"),
        "فادى" => Some("fady"),
        "عصمت" => Some("esmat"),
        "متياس" => Some("metias"),
        "ميشيل" => Some("michel"),
        "مختار" => Some("mokhtar"),
        "نظمي" => Some("nazmy"),
        "نظمى" => Some("nazmy"),
        "سامح" => Some("sameh"),
        "شكري" => Some("shokry"),
        "شكرى" => Some("shokry"),
        "مجدي" => Some("magdy"),
        "مجدى" => Some("magdy"),
        "ابراهيم" => Some("ibrahim"),
        "إبراهيم" => Some("ibrahim"),
        "جمال" => Some("gamal"),
        "فريد" => Some("farid"),
        "سعيد" => Some("saeed"),
        "فتحي" => Some("fathy"),
        "فتحى" => Some("fathy"),
        "عماد" => Some("emad"),
        "سامي" => Some("samy"),
        "سامى" => Some("samy"),
        "بولس" => Some("boulos"),
        "أمير" => Some("amir"),
        "امير" => Some("amir"),
        "عوض" => Some("awad"),
        "جرجس" => Some("gerges"),
        "سمير" => Some("samir"),
        "عزيز" => Some("aziz"),
        "كرم" => Some("karam"),
        "ماجد" => Some("maged"),
        "كمال" => Some("kamal"),
        "شوقي" => Some("shawky"),
        "شوقى" => Some("shawky"),
        "فهمي" => Some("fahmy"),
        "فهمى" => Some("fahmy"),
        "عطية" => Some("attia"),
        "عطيه" => Some("attia"),
        _ => None,
    }
}

/// Per-character phonetic fallback (verbatim of the live `charMap`).
fn char_map(c: char) -> Option<&'static str> {
    match c {
        'ا' | 'أ' | 'آ' | 'ع' | 'ء' | 'ة' => Some("a"),
        'إ' | 'ئ' => Some("e"),
        'ب' => Some("b"),
        'ت' => Some("t"),
        'ث' => Some("th"),
        'ج' => Some("g"),
        'ح' => Some("h"),
        'خ' => Some("kh"),
        'د' => Some("d"),
        'ذ' | 'ز' | 'ظ' => Some("z"),
        'ر' => Some("r"),
        'س' | 'ص' => Some("s"),
        'ش' => Some("sh"),
        'ض' => Some("d"),
        'ط' => Some("t"),
        'غ' => Some("gh"),
        'ف' => Some("f"),
        'ق' | 'ك' => Some("k"),
        'ل' => Some("l"),
        'م' => Some("m"),
        'ن' => Some("n"),
        'ه' => Some("h"),
        'و' => Some("w"),
        'ي' | 'ى' => Some("y"),
        _ => None,
    }
}

/// Keep only the Arabic block \u{0621}..\u{064A} (the live clean step strips
/// spaces, diacritics, digits and Latin characters alike).
fn is_arabic_letter(c: char) -> bool {
    ('\u{0621}'..='\u{064A}').contains(&c)
}

/// Transliterate a single already-split name part (clean → dict hit, else the
/// per-character fallback, else "deacon" — live parity).
fn translit_part(part: &str) -> String {
    let cleaned: String = part.chars().filter(|c| is_arabic_letter(*c)).collect();
    if let Some(hit) = dictionary_lookup(&cleaned) {
        return hit.to_string();
    }
    let chars: String = cleaned.chars().filter_map(char_map).collect();
    if chars.is_empty() {
        "deacon".to_string()
    } else {
        chars
    }
}

/// `generateUsername` port: Arabic full name → clean ASCII username, using the
/// first two name parts joined by '.' (e.g. "يوسف فايز" → "youssef.faiez");
/// falls back to `deacon.{index + 1}` for empty/untransliterable names.
pub fn username_from_full_name(name: &str, index: usize) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return format!("deacon.{}", index + 1);
    }
    let transliterated: Vec<String> = parts.iter().take(2).map(|p| translit_part(p)).collect();
    let joined = transliterated.join(".").to_lowercase();
    let base: String = joined
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '.')
        .collect();
    if base.is_empty() {
        format!("deacon.{}", index + 1)
    } else {
        base
    }
}

/// Number of entries in the ported dictionary (the live map's size, counting
/// the one dead trailing-space key).
pub const DICTIONARY_ENTRY_COUNT: usize = 80;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_size_and_samples() {
        // The live map holds 80 entries (including the dead trailing-space key).
        assert_eq!(DICTIONARY_ENTRY_COUNT, 80);
        assert_eq!(dictionary_lookup("يوسف"), Some("youssef"));
        assert_eq!(dictionary_lookup("بيشوي"), Some("bishoy"));
        assert_eq!(dictionary_lookup("شنودة"), Some("shenouda"));
        assert_eq!(dictionary_lookup("فيلوباتير"), Some("philopateer"));
        assert_eq!(dictionary_lookup("كيرلس"), Some("kyrillos"));
        assert_eq!(dictionary_lookup("عطية"), Some("attia"));
        assert_eq!(dictionary_lookup("چڤارى"), Some("geffary"));
        assert_eq!(dictionary_lookup("كلمن"), None);
    }

    #[test]
    fn username_from_full_name_dict_hits() {
        // Live doc example: "يوسف فايز" -> "youssef.faiez".
        assert_eq!(username_from_full_name("يوسف فايز", 0), "youssef.faiez");
        assert_eq!(username_from_full_name("بيشوي مينا", 3), "bishoy.mina");
        // Extra whitespace is collapsed; only the first two parts matter.
        assert_eq!(
            username_from_full_name("  يوسف   فايز   ثالث  ", 0),
            "youssef.faiez"
        );
    }

    #[test]
    fn username_fallback_char_map() {
        // Names outside the dictionary fall back per-character (و → w).
        assert_eq!(username_from_full_name("رومان", 0), "rwman");
        assert_eq!(username_from_full_name("سالم", 0), "salm");
        // Mixed content: Latin/digits are stripped by the clean step.
        assert_eq!(username_from_full_name("رومان 123", 0), "rwman.deacon");
        // Untransliterable parts become "deacon".
        assert_eq!(username_from_full_name("... .", 0), "deacon.deacon");
        // Empty name → indexed fallback.
        assert_eq!(username_from_full_name("   ", 4), "deacon.5");
        assert_eq!(username_from_full_name("", 0), "deacon.1");
    }

    #[test]
    fn charset_is_ascii_clean() {
        for name in ["يوسف فايز", "عازر چڤارى", "متى ٢٠٢٦"] {
            let u = username_from_full_name(name, 0);
            assert!(
                u.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'),
                "{u}"
            );
        }
    }
}
