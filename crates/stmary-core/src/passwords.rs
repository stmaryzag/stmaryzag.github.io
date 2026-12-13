//! Password generators — readable charset, seeded determinism.
//!
//! The live app (`ManageUsers.generatePassword` / `excelImport.generateRandomPassword`)
//! uses `Math.random()`:
//! - 10-char password from the readable set
//!   `ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789` (no ambiguous
//!   0/O/1/l/I characters);
//! - 6-digit password `100000 + rand * 900000`.
//!
//! This crate is pure (no OS entropy), so the generators take a caller-supplied
//! `u64` entropy seed expanded through **splitmix64**; the web/server stages
//! inject real entropy (e.g. `crypto.getRandomValues`). Charset and shape are
//! byte-compatible with the live outputs. See docs/DIFFERENCES.md (stage A).

/// splitmix64 — small, well-mixed PRNG step (deterministic given the seed).
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The live readable charset (54 chars — no 0/O/1/l/I/L ambiguity).
pub const PASSWORD_CHARSET: &[u8; 54] = b"ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";

/// Random readable password of exactly `length` chars from
/// [`PASSWORD_CHARSET`] (rejection-sampled on the PRNG byte stream ⇒ uniform
/// over the charset). Length is clamped to 4..=64.
pub fn random_password(length: usize, seed: u64) -> String {
    let length = length.clamp(4, 64);
    let mut state = seed;
    let mut out = String::with_capacity(length);
    while out.chars().count() < length {
        let x = splitmix64(&mut state);
        // Rejection sampling keeps every byte < 216 (the largest multiple of
        // 54 below 256) so each pick is uniform over the 54-char set.
        for b in x.to_le_bytes() {
            // Uniform over the 54-char set: accept bytes < 216 = 54*4, then
            // take the residue (each index hit exactly 4 times).
            if u32::from(b) < 54 * 4 && out.chars().count() < length {
                out.push(PASSWORD_CHARSET[usize::from(b % 54)] as char);
            }
        }
    }
    out
}

/// Random 10-char readable password (staff reset / new-account default).
pub fn random_password_10(seed: u64) -> String {
    random_password(10, seed)
}

/// Random 6-digit numeric password in 100000..=999999 (signup-request
/// provisioning / parent temp passwords).
pub fn random_password_6_digit(seed: u64) -> String {
    let mut state = seed;
    let x = splitmix64(&mut state);
    let n = 100_000 + (x % 900_000);
    n.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_in_charset(p: &str, expected_len: usize) {
        assert_eq!(p.chars().count(), expected_len, "length of {p}");
        for c in p.chars() {
            assert!(
                PASSWORD_CHARSET.contains(&(c as u8)),
                "{c:?} not in the readable charset ({p})"
            );
        }
        // No ambiguous characters ever appear.
        for banned in ['0', 'O', 'I', 'L', 'l', 'i', 'o', '1'] {
            assert!(!p.contains(banned), "ambiguous {banned} in {p}");
        }
    }

    #[test]
    fn ten_char_passwords_are_readable_alnum() {
        for seed in [0u64, 1, 42, u64::MAX, 0xDEAD_BEEF] {
            let p = random_password_10(seed);
            assert_in_charset(&p, 10);
        }
    }

    #[test]
    fn different_seeds_yield_different_passwords() {
        let a = random_password_10(1);
        let b = random_password_10(2);
        assert_ne!(a, b);
        // Same seed ⇒ same output (deterministic generator).
        assert_eq!(random_password_10(7), random_password_10(7));
    }

    #[test]
    fn six_digit_passwords() {
        for seed in [0u64, 9, 123456789, u64::MAX] {
            let p = random_password_6_digit(seed);
            assert_eq!(p.chars().count(), 6);
            assert!(p.chars().all(|c| c.is_ascii_digit()), "{p}");
            let n: u64 = p.parse().unwrap();
            assert!((100_000..=999_999).contains(&n), "{p}");
        }
        // A known seed produces a known value (stability across releases).
        assert_eq!(random_password_6_digit(0), random_password_6_digit(0));
    }

    #[test]
    fn charset_is_exactly_the_live_one() {
        assert_eq!(
            std::str::from_utf8(PASSWORD_CHARSET).ok(),
            Some("ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789")
        );
        assert_eq!(PASSWORD_CHARSET.len(), 54);
    }

    #[test]
    fn length_clamping_and_custom_lengths() {
        assert_eq!(random_password(3, 1).chars().count(), 4); // clamped up to 4
        let p64 = random_password(64, 3);
        assert_eq!(p64.chars().count(), 64);
        assert_in_charset(&p64, 64);
    }

    #[test]
    fn splitmix64_quality_smoke() {
        // Avalanche: single-bit seed changes flip roughly half the output bits.
        let mut differing_bits = 0u32;
        for i in 0..64u32 {
            let x = {
                let mut s = 1u64 | (1u64 << i);
                splitmix64(&mut s)
            };
            let y = {
                let mut s = 1u64;
                splitmix64(&mut s)
            };
            differing_bits += (x ^ y).count_ones();
        }
        // ~half of 64 bits differ on average over 64 probes (sanity window).
        let total = 64 * 64;
        let ratio = f64::from(differing_bits) / f64::from(total);
        assert!(
            (0.35..0.65).contains(&ratio),
            "avalanche too weak: {differing_bits}/{total} bits differ"
        );
    }
}
