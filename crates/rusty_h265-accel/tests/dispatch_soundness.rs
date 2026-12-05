//! Every safe dispatcher stays in bounds for adversarial geometry.
//!
//! A seeded sweep over the same harness the `accel_kernels` fuzz target runs
//! (`tests/common/dispatch_harness.rs`). Before 1.0 the dispatchers proved
//! their footprints with `stride * (h - 1) + w` evaluated without overflow
//! checks: a huge stride or a zero height wrapped it small, the length check
//! passed, and a SIMD kernel walked a raw pointer off the slice -- a segfault
//! here, memory corruption in a host. The proofs now go through the
//! overflow-checked `span`/`fits`, and this sweep is the regression test.
//!
//! Debug builds `debug_assert!` the geometry the decoder guarantees, which this
//! deliberately breaks, so the sweep runs in release only
//! (`cargo test --release`), where the soundness question actually lives.

#[cfg(not(debug_assertions))]
#[path = "common/dispatch_harness.rs"]
mod harness;

// Both tests install a silent panic hook and never restore it: the hook is
// process-global, and restoring it from one test while the other is still
// sweeping would print every expected panic of the other.
#[cfg(not(debug_assertions))]
#[test]
fn dispatchers_are_sound_for_adversarial_geometry() {
    std::panic::set_hook(Box::new(|_| {}));
    // `SOUND_CASES` / `SOUND_SEED` lengthen and vary the sweep for a campaign
    // run (e.g. under ASan:
    // `RUSTFLAGS=-Zsanitizer=address cargo +nightly test --release --target <host>`).
    let cases: usize = std::env::var("SOUND_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(if cfg!(miri) { 200 } else { 60_000 });
    let seed: u64 = std::env::var("SOUND_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut state = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut buf = [0u8; 64];
    for i in 0..cases {
        for b in buf.iter_mut() {
            *b = next() as u8;
        }
        // Visit every dispatcher in turn so none is starved by the PRNG.
        buf[0] = (i % usize::from(harness::DISPATCHERS)) as u8;
        if std::env::var_os("SOUND_TRACE").is_some() {
            eprintln!("case {i}: {:02x?}", &buf[..40]);
        }
        harness::run(&buf);
    }
}

/// The two shapes the sweep found, pinned individually.
#[cfg(not(debug_assertions))]
#[test]
fn wrapping_stride_regressions() {
    use rusty_h265_accel::{intra, pixel};
    std::panic::set_hook(Box::new(|_| {}));
    // `dst_stride * (h - 1) + w` with dst_stride = 2^63, h = 3 wraps to `w`.
    let mut dst = vec![0u16; 64];
    let src = vec![1i16; 64];
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pixel::put_uni(&mut dst, 1 << 63, &src, 8, 3, 8)));
    assert!(r.is_err(), "a wrapping stride must be refused, not dispatched");
    // `dst_stride * (n - 1) + n` with n = 4 and a stride of usize::MAX / 3 + 1.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| intra::dc_fill(&mut dst, usize::MAX / 3 + 1, 4, 9)));
    assert!(r.is_err(), "a wrapping stride must be refused, not dispatched");
}
