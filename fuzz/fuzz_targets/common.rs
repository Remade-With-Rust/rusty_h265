// Shared by the decoder fuzz targets.
//
// On Windows MSVC, libfuzzer-sys's abort-on-panic hook ends the process with
// `__fastfail`, which bypasses libFuzzer's handlers: a panicking input is
// reported on stderr but never written as an artifact. This hook writes the
// input first (`panic-<hash>` in the current directory, or under
// `$RH265_FUZZ_ARTIFACTS`), then defers to the previous hook, which aborts. On
// Linux it is redundant with libFuzzer's own `crash-*` file, and harmless.

use std::cell::RefCell;
use std::sync::Once;

thread_local! {
    static CURRENT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

static HOOK: Once = Once::new();

pub fn track(data: &[u8]) {
    HOOK.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            CURRENT.with(|c| {
                let bytes = c.borrow();
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for &b in bytes.iter() {
                    h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                }
                let dir = std::env::var("RH265_FUZZ_ARTIFACTS").unwrap_or_else(|_| ".".into());
                let _ = std::fs::write(format!("{dir}/panic-{h:016x}"), &*bytes);
            });
            prev(info);
        }));
    });
    CURRENT.with(|c| {
        let mut c = c.borrow_mut();
        c.clear();
        c.extend_from_slice(data);
    });
}
