//! Every crash the fuzz targets have ever found, replayed through the same
//! entry point that found it.
//!
//! `tests/fuzz_regressions/<target>-<hash>-<what>.bin` is the raw libFuzzer
//! input: `annexb-*` for `fuzz/fuzz_targets/decode_annexb.rs` (option byte +
//! Annex-B stream), `nal-*` for `decode_nal.rs` (`[len_hi, len_lo, nal]`
//! records). A file here must decode without panicking -- and, in the CI
//! `sanitizers` job, without an address-sanitizer report, which is what catches
//! the out-of-bounds READS these were (see each file's name and CHANGELOG).
//!
//! 2026-12-04, the first campaign, two root causes:
//! - `annexb-*` / `nal-*`: the SSE2 tail of the horizontal chroma filter loaded
//!   8 samples where its footprint held 4 more, reading past the end of the
//!   reference plane for a block in its bottom-right corner
//!   (`accel::mc::x86::fir_h_sse2_tail`) -- an ASan report, not a panic;
//! - `params-*` (`parse_params` format): `lt_idx_sps` indexed the SPS's
//!   long-term list unchecked, a panic reachable from `Decoder::push_annexb`.

use rusty_h265::bits::BitReader;
use rusty_h265::nal::{split_annex_b, unescape, NalHeader};
use rusty_h265::ps::{parse_pps, parse_sps, parse_vps, TileLayout};
use rusty_h265::{sei, slice, Decoder};

fn replay_annexb(data: &[u8]) {
    let Some((&opts, stream)) = data.split_first() else { return };
    let mut dec = Decoder::new();
    dec.max_luma_samples = 1 << 20;
    dec.verify_sei = opts & 1 != 0;
    dec.headers_only = opts & 2 != 0;
    let _ = dec.push_annexb(stream, Some(0));
    dec.flush();
    while let Ok(frame) = dec.next_frame() {
        let mut buf = Vec::new();
        frame.write_yuv(&mut buf);
        assert_ne!(buf.len(), 0);
    }
}

fn replay_nal(data: &[u8]) {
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
        while dec.next_frame().is_ok() {}
    }
    dec.flush();
    while dec.next_frame().is_ok() {}
}

/// `fuzz/fuzz_targets/parse_params.rs`, minus its round-trip assertions.
fn replay_params(data: &[u8]) {
    let Some((&sel, body)) = data.split_first() else { return };
    for nal in split_annex_b(body) {
        let _ = NalHeader::parse(nal);
    }
    let rbsp = unescape(body);
    match sel % 5 {
        0 => drop(parse_vps(&rbsp.data)),
        1 => drop(parse_sps(&rbsp.data)),
        2 => drop(parse_pps(&rbsp.data)),
        3 => drop(sei::parse_picture_hash(&rbsp.data, sel >> 6)),
        _ => {
            let mut parts = body.splitn(3, |&b| b == 0xA5);
            let (Some(s), Some(p)) = (parts.next(), parts.next()) else { return };
            let (Ok(sps), Ok(pps)) = (parse_sps(&unescape(s).data), parse_pps(&unescape(p).data)) else { return };
            let _ = TileLayout::new(&sps, &pps);
            if let Some(sh) = parts.next() {
                let Some(hdr) = NalHeader::parse(sh) else { return };
                let rb = unescape(&sh[2..]);
                let mut r = BitReader::new(&rb.data);
                let lookup = |id: u8| (id == pps.id && pps.sps_id == sps.id).then_some((&sps, &pps));
                let _ = slice::parse_slice_header(&mut r, &hdr, &lookup, None);
            }
        }
    }
}

#[test]
fn every_past_fuzz_crash_decodes_cleanly() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fuzz_regressions");
    let mut n = 0;
    let mut entries: Vec<_> = std::fs::read_dir(&dir).expect("tests/fuzz_regressions").flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(&p).unwrap();
        if name.starts_with("annexb-") {
            replay_annexb(&data);
        } else if name.starts_with("nal-") {
            replay_nal(&data);
        } else if name.starts_with("params-") {
            replay_params(&data);
        } else {
            continue;
        }
        n += 1;
    }
    assert!(n >= 4, "regression corpus went missing: {n} files replayed");
}
