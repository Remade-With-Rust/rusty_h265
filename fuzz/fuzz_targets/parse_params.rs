//! The public parsing functions on their own: NAL header, emulation
//! prevention, Annex-B splitting, VPS / SPS / PPS, tile geometry, slice
//! header and the decoded-picture-hash SEI.
//!
//! These are `pub` API in their own right (a demuxer or analyser can call
//! them without a `Decoder`), so each must survive arbitrary bytes on its own,
//! not only the inputs the decoder happens to route to it. One property is
//! checked as well as "no panic": escape/unescape round-trips, and every
//! recorded emulation-prevention position lies inside the escaped payload.
#![no_main]

use libfuzzer_sys::fuzz_target;

mod common;
use rusty_h265::bits::BitReader;
use rusty_h265::nal::{escape_into, split_annex_b, unescape, NalHeader};
use rusty_h265::ps::{parse_pps, parse_sps, parse_vps, TileLayout};
use rusty_h265::{sei, slice};

fuzz_target!(|data: &[u8]| {
    common::track(data);
    let Some((&sel, body)) = data.split_first() else { return };

    // Always: the byte-level layers every NAL passes through.
    for nal in split_annex_b(body) {
        let _ = NalHeader::parse(nal);
    }
    let rbsp = unescape(body);
    let mut esc = Vec::new();
    escape_into(&rbsp.data, &mut esc);
    assert_eq!(unescape(&esc).data, rbsp.data, "escape/unescape round trip");
    for &p in &rbsp.epb_pos {
        assert!(p < body.len());
        let _ = rbsp.escaped_to_rbsp(p);
    }

    match sel % 5 {
        0 => {
            let _ = parse_vps(&rbsp.data);
        }
        1 => {
            let _ = parse_sps(&rbsp.data);
        }
        2 => {
            let _ = parse_pps(&rbsp.data);
        }
        3 => {
            let _ = sei::parse_picture_hash(&rbsp.data, sel >> 6);
        }
        _ => {
            // SPS, PPS and a slice header from three length-prefixed pieces,
            // so the cross-checks between them (tile geometry, slice address
            // range, RPS indices) see consistent and inconsistent pairs alike.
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
});
