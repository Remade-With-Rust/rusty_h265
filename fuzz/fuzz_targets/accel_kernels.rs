//! Soundness of `rusty_h265-accel`'s safe dispatchers under ANY arguments.
//!
//! The harness body is shared with the crate's `tests/dispatch_soundness.rs`
//! sweep: see `crates/rusty_h265-accel/tests/common/dispatch_harness.rs`.
//!
//! Linux only in practice: the harness catches the panics a malformed call is
//! allowed to raise, and on Windows MSVC an ASan + libFuzzer build cannot
//! unwind ("Rust panics must be rethrown"). Build WITHOUT `--debug-assertions`.
#![no_main]

use std::sync::Once;

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/rusty_h265-accel/tests/common/dispatch_harness.rs"]
mod harness;

static HOOK: Once = Once::new();

fuzz_target!(|data: &[u8]| {
    // libfuzzer-sys installs an abort-on-panic hook; a panic is an allowed
    // outcome of a malformed call, so swap in a silent one. A panic escaping
    // the harness still aborts through libfuzzer-sys's own catch_unwind.
    HOOK.call_once(|| std::panic::set_hook(Box::new(|_| {})));
    harness::run(data);
});
