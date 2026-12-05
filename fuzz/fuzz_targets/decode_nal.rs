//! `Decoder::push_nal` one NAL unit at a time, draining between units.
//!
//! The entry point a demuxer (MP4 / Matroska `hvcC` length-prefixed samples)
//! uses. Input is a sequence of `[len_hi, len_lo, payload...]` records; the
//! decoder is drained after every unit, as a streaming host would, so the
//! DPB bumping and output paths run interleaved with parsing.
#![no_main]

use libfuzzer_sys::fuzz_target;

mod common;
use rusty_h265::Decoder;

fuzz_target!(|data: &[u8]| {
    common::track(data);
    let mut dec = Decoder::new();
    dec.max_luma_samples = 1 << 20;
    dec.verify_sei = true;
    let mut rest = data;
    let mut pts = 0i64;
    while rest.len() >= 2 {
        let len = (usize::from(rest[0]) << 8 | usize::from(rest[1])).min(rest.len() - 2);
        let (nal, tail) = rest[2..].split_at(len);
        rest = tail;
        let _ = dec.push_nal(nal, Some(pts));
        pts += 1;
        while let Ok(frame) = dec.next_frame() {
            std::hint::black_box(frame.poc);
        }
    }
    dec.flush();
    while let Ok(frame) = dec.next_frame() {
        std::hint::black_box(frame.poc);
    }
});
