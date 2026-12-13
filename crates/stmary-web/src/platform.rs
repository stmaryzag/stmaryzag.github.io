//! Platform shims (wasm vs host-test) for the two things the web layer
//! needs from JavaScript: **the clock** and **entropy**.
//!
//! On wasm these are `js_sys::Date` / `js_sys::Math::random` (the only
//! clock the web crate touches, plan §3.2). Off-wasm (the HOST test
//! target) those js_sys calls panic — "function not implemented on
//! non-wasm32 targets" — so pure helpers that host tests exercise must
//! not reach them. This module gives both sides one seam:
//!
//! - wasm  → the JS clock / Math.random (unchanged behavior);
//! - host  → `SystemTime` + a cheap counter/time entropy mix — good
//!   enough for tests that only assert shape (never asserted values).
//!
//! Business logic that needs deterministic tests takes an injected
//! `now_epoch_ms` parameter instead (the core streaks pattern); this
//! seam exists for the remaining id/password generators.

/// Epoch milliseconds (f64 — `js_sys::Date::now()` parity).
pub(crate) fn now_epoch_ms() -> f64 {
    #[cfg(target_family = "wasm")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        now_epoch_ms_i64() as f64
    }
}

/// Epoch milliseconds (i64).
pub(crate) fn now_epoch_ms_i64() -> i64 {
    #[cfg(target_family = "wasm")]
    {
        js_sys::Date::now() as i64
    }
    #[cfg(not(target_family = "wasm"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or_default()
    }
}

/// Web entropy for the deterministic core password/username generators
/// (two Math.random halves on wasm — the injected seed).
pub(crate) fn rand_u64() -> u64 {
    #[cfg(target_family = "wasm")]
    {
        let a = (js_sys::Math::random() * f64::from(u32::MAX)) as u64;
        let b = (js_sys::Math::random() * f64::from(u32::MAX)) as u64;
        (a << 32) | b
    }
    #[cfg(not(target_family = "wasm"))]
    {
        // Host tests only assert shape — a time/address mix is plenty, plus
        // a call counter so two draws in the same millisecond still differ.
        use std::sync::atomic::{AtomicU64, Ordering};
        static CALLS: AtomicU64 = AtomicU64::new(0);
        let n = CALLS.fetch_add(1, Ordering::Relaxed);
        let t = now_epoch_ms_i64() as u64;
        let addr = &t as *const u64 as u64;
        t.rotate_left(17) ^ addr.rotate_left(33) ^ n.rotate_left(47)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_advances() {
        // Host seam sanity: monotonic-ish, non-zero after a spin.
        let a = now_epoch_ms_i64();
        let mut b = a;
        while b == a {
            b = now_epoch_ms_i64();
        }
        assert!(b >= a);
    }

    #[test]
    fn entropy_is_sometimes_distinct() {
        // Two draws should eventually differ (probabilistic but 64-bit).
        let a = rand_u64();
        let mut b = a;
        let mut tries = 0;
        while b == a && tries < 64 {
            b = rand_u64();
            tries += 1;
        }
        assert!(b != a || a == 0);
    }
}
