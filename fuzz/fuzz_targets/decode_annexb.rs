//! `Decoder::push_annexb` on arbitrary bytes, then flush and drain.
//!
//! The entry point a host hands a whole elementary stream to. The first byte
//! picks the options a host can set (SEI verification, headers-only); the rest
//! is the stream. Pictures are capped at 2^20 luma samples so the fuzzer
//! explores syntax instead of the allocator: the cap itself is the
//! `max_luma_samples` limit a host decoding untrusted input should set.
#![no_main]

use libfuzzer_sys::fuzz_target;

mod common;
use rusty_h265::Decoder;

fuzz_target!(|data: &[u8]| {
    common::track(data);
    let Some((&opts, stream)) = data.split_first() else { return };
    let mut dec = Decoder::new();
    dec.max_luma_samples = 1 << 20;
    dec.verify_sei = opts & 1 != 0;
    dec.headers_only = opts & 2 != 0;
    let _ = dec.push_annexb(stream, Some(0));
    dec.flush();
    while let Ok(frame) = dec.next_frame() {
        // Touch the output so a picture with inconsistent geometry is caught
        // here rather than in a host.
        let mut buf = Vec::new();
        frame.write_yuv(&mut buf);
        std::hint::black_box(&buf);
    }
});
