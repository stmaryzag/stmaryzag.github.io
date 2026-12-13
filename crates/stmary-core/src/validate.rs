//! Input validation & normalization (login usernames, emails, phones, names).
//!
//! Parity anchors:
//! - login: username OR email — a non-email is suffixed
//!   `@deacons-app.local` (AuthContext, `Login.tsx`);
//! - admin cross-check keys on the **lowercased** username or email-prefix;
//! - staff/parent account usernames are ASCII slugs (`p_<deaconUsername>`).

/// The synthetic email domain for username logins.
pub const LOCAL_EMAIL_DOMAIN: &str = "deacons-app.local";

/// Normalize a username-or-email login input into the Firebase email:
/// trimmed; already-an-email passes through; otherwise
/// `${input}@deacons-app.local`.
pub fn normalize_login_email(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.contains('@') {
        trimmed.to_string()
    } else {
        format!("{trimmed}@{LOCAL_EMAIL_DOMAIN}")
    }
}

/// Email prefix (the part before '@'), lowercased; empty when no '@'.
pub fn email_prefix(email: &str) -> String {
    match email.split_once('@') {
        Some((prefix, _)) => prefix.trim().to_lowercase(),
        None => String::new(),
    }
}

/// The admin-collection doc key for a username-or-email login (lowercased
/// username, or lowercased email prefix — plan §4).
pub fn admin_doc_key(login: &str) -> String {
    let trimmed = login.trim().to_lowercase();
    if trimmed.contains('@') {
        email_prefix(&trimmed)
    } else {
        trimmed
    }
}

/// Is it a valid app username? ASCII slug: 1..=64 chars from
/// `[a-z0-9._-]`, starting alphanumeric, no double dots.
pub fn is_valid_username(username: &str) -> bool {
    if username.is_empty() || username.chars().count() > 64 {
        return false;
    }
    if !username
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return false;
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
    {
        return false;
    }
    !username.contains("..")
}

/// Parent-account username convention: `p_<deaconUsername>`
/// (parentGenerator.ts: strips any previous `p_`/`parent.` prefix first).
pub fn parent_username(deacon_username: &str) -> String {
    let clean = deacon_username
        .trim()
        .trim_start_matches("p_")
        .trim_start_matches("parent.");
    let clean = if clean.is_empty() { "deacon" } else { clean };
    format!("p_{clean}")
}

/// Normalize a free-form value to an ASCII username slug (lowercase,
/// non-alphanumerics dropped — ManageUsers `suggestUsername`).
pub fn ascii_slug(full_name: &str) -> String {
    full_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Is it a plausible phone number? Digits (ASCII or Arabic-Indic) with
/// optional `+`, spaces, dashes or parentheses; 10..=15 digits; an Egyptian
/// mobile (`01…`) must be exactly 11 digits, an international Egyptian form
/// (`20…`) exactly 12.
pub fn is_valid_phone(phone: &str) -> bool {
    let normalized: String = phone
        .trim()
        .chars()
        .filter_map(|c| match c {
            '0'..='9' => Some(c),
            '٠' => Some('0'),
            '١' => Some('1'),
            '٢' => Some('2'),
            '٣' => Some('3'),
            '٤' => Some('4'),
            '٥' => Some('5'),
            '٦' => Some('6'),
            '٧' => Some('7'),
            '٨' => Some('8'),
            '٩' => Some('9'),
            '+' | ' ' | '-' | '(' | ')' => None, // tolerated decoration
            _ => Some('?'),                      // any other char invalidates the number
        })
        .collect();
    if normalized.contains('?') {
        return false;
    }
    let digits: String = normalized;
    let n = digits.chars().count();
    if !(10..=15).contains(&n) {
        return false;
    }
    if digits.starts_with("01") {
        return n == 11;
    }
    if digits.starts_with("20") {
        return n == 12;
    }
    true
}

/// Is it a sane human full name? Non-empty after trim, 2..=100 chars, at
/// least one letter (Arabic or Latin), no control characters, no digits.
pub fn is_sane_full_name(name: &str) -> bool {
    let t = name.trim();
    let count = t.chars().count();
    if !(2..=100).contains(&count) {
        return false;
    }
    if t.chars().any(|c| c.is_control() || c.is_ascii_digit()) {
        return false;
    }
    t.chars().any(|c| c.is_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_email_normalization() {
        assert_eq!(normalize_login_email("anton"), "anton@deacons-app.local");
        assert_eq!(
            normalize_login_email("  anton  "),
            "anton@deacons-app.local"
        );
        assert_eq!(
            normalize_login_email("anton@example.com"),
            "anton@example.com"
        );
        assert_eq!(normalize_login_email(""), "@deacons-app.local");
    }

    #[test]
    fn email_prefix_and_admin_key() {
        assert_eq!(email_prefix("Anton@deacons-app.local"), "anton");
        assert_eq!(email_prefix("no-at-sign"), "");
        assert_eq!(admin_doc_key("Anton"), "anton");
        assert_eq!(admin_doc_key("Anton@deacons-app.local"), "anton");
        assert_eq!(admin_doc_key("  ANTON "), "anton");
    }

    #[test]
    fn username_validity() {
        assert!(is_valid_username("anton"));
        assert!(is_valid_username("anton.adel"));
        assert!(is_valid_username("p_anton.adel"));
        assert!(is_valid_username("deacon123"));
        assert!(is_valid_username("a"));
        assert!(!is_valid_username(""));
        assert!(!is_valid_username("Anton")); // uppercase not a slug
        assert!(!is_valid_username("-anton"));
        assert!(!is_valid_username("an..ton"));
        assert!(!is_valid_username("ant on"));
        assert!(!is_valid_username("أnton")); // non-ASCII
        let long = "a".repeat(65);
        assert!(!is_valid_username(&long));
        assert!(is_valid_username(&"a".repeat(64)));
    }

    #[test]
    fn parent_username_convention() {
        assert_eq!(parent_username("anton.adel"), "p_anton.adel");
        assert_eq!(parent_username("p_anton.adel"), "p_anton.adel"); // idempotent
        assert_eq!(parent_username("parent.john"), "p_john");
        assert_eq!(parent_username(""), "p_deacon");
    }

    #[test]
    fn ascii_slug_from_names() {
        assert_eq!(ascii_slug("Anton Adel"), "antonadel");
        assert_eq!(ascii_slug(" مينا "), "");
        assert_eq!(ascii_slug("Jo-hn_D.2"), "johnd2");
    }

    #[test]
    fn phone_validation() {
        assert!(is_valid_phone("01001234567")); // Egyptian mobile 11 digits
        assert!(is_valid_phone("+201001234567")); // international Egyptian (12 digits)
        assert!(is_valid_phone("0100 123 4567"));
        assert!(is_valid_phone("(010) 1234-5678"));
        assert!(is_valid_phone("010٠١٢٣٤٥٦٧")); // Arabic-Indic digits tolerated
        assert!(is_valid_phone("0223456789")); // landline shape tolerated
        assert!(!is_valid_phone("0100123456")); // 10 digits starting 01
        assert!(!is_valid_phone("010012345678")); // 12 digits starting 01
        assert!(!is_valid_phone(""));
        assert!(!is_valid_phone("abc"));
        assert!(!is_valid_phone("12345")); // too short
        assert!(!is_valid_phone("01001234567x")); // stray letter
    }

    #[test]
    fn full_name_sanity() {
        assert!(is_sane_full_name("يوسف فايز"));
        assert!(is_sane_full_name("Anton"));
        assert!(!is_sane_full_name("  "));
        assert!(!is_sane_full_name("أ")); // single char
        assert!(!is_sane_full_name("يوسف 5")); // digits
        assert!(!is_sane_full_name("youssef\tfaiez")); // control char
        assert!(!is_sane_full_name(&"x".repeat(101)));
        assert!(is_sane_full_name(&"x".repeat(100)));
    }
}
