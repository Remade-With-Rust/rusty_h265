//! Seeded, dependency-free property tests for the decoder's documented
//! invariants (hardening gate H-28). No `proptest`: the published crates keep
//! a dependency closure `cargo vet` fully covers.
//!
//! P1  the decoder never panics on any byte string: random bytes, and the
//!     tracked fixtures under bit flips, byte overwrites, truncation and
//!     splicing (the fuzz targets explore the same space coverage-guided).
//! P2  emulation prevention round-trips: `unescape(escape(x)) == x`.
//! P3  `push_annexb(stream)` decodes exactly what `push_nal` per unit does.
//! P4  chunking invariance: feeding the stream in arbitrary Annex-B-aligned
//!     chunks yields the same pictures as one call.
//! P5  `max_luma_samples` refuses every picture above the limit, and only those.

use rusty_h265::nal::{escape_into, split_annex_b, unescape};
use rusty_h265::Decoder;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn fixtures() -> Vec<Vec<u8>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .expect("fixtures")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "hevc"))
        .collect();
    v.sort();
    v.into_iter().map(|p| std::fs::read(p).unwrap()).collect()
}

fn decode_all(stream: &[u8]) -> Vec<(i32, Vec<u8>)> {
    let mut dec = Decoder::new();
    dec.max_luma_samples = 1 << 20;
    let _ = dec.push_annexb(stream, None);
    dec.flush();
    let mut out = Vec::new();
    while let Ok(f) = dec.next_frame() {
        let mut b = Vec::new();
        f.write_yuv(&mut b);
        out.push((f.poc, b));
    }
    out
}

#[test]
fn p1_never_panics_on_any_bytes() {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    let fx = fixtures();
    assert!(fx.len() >= 5, "fixtures went missing");
    let cases = if cfg!(debug_assertions) { 60 } else { 600 };
    for i in 0..cases {
        let mut s = fx[i % fx.len()].clone();
        match i % 5 {
            0 => {
                for _ in 0..=rng.below(16) {
                    let k = rng.below(s.len());
                    s[k] ^= 1 << rng.below(8);
                }
            }
            1 => {
                for _ in 0..=rng.below(8) {
                    let k = rng.below(s.len());
                    s[k] = rng.next() as u8;
                }
            }
            2 => s.truncate(rng.below(s.len())),
            3 => {
                let other = &fx[rng.below(fx.len())];
                let cut = rng.below(s.len());
                let from = rng.below(other.len());
                s.truncate(cut);
                s.extend_from_slice(&other[from..]);
            }
            _ => {
                s = (0..rng.below(4096)).map(|_| rng.next() as u8).collect();
                // Give random bytes a chance to look like NAL units.
                for _ in 0..rng.below(8) {
                    let k = rng.below(s.len().max(4));
                    if k + 3 < s.len() {
                        s[k..k + 3].copy_from_slice(&[0, 0, 1]);
                    }
                }
            }
        }
        let _ = decode_all(&s);
    }
}

#[test]
fn p2_emulation_prevention_round_trips() {
    let mut rng = Rng(0xE5C4_9E00_0000_0002);
    for _ in 0..2000 {
        // Zero-heavy payloads, which is where emulation prevention lives.
        let x: Vec<u8> = (0..rng.below(300))
            .map(|_| match rng.below(4) {
                0 | 1 => 0,
                2 => rng.below(4) as u8,
                _ => rng.next() as u8,
            })
            .collect();
        let mut esc = Vec::new();
        escape_into(&x, &mut esc);
        assert!(!esc.windows(3).any(|w| w[0] == 0 && w[1] == 0 && w[2] <= 2), "escaped stream contains a start-code prefix");
        let back = unescape(&esc);
        assert_eq!(back.data, x);
        assert_eq!(back.epb_pos.len(), esc.len() - x.len());
    }
}

#[test]
fn p3_annexb_equals_per_nal() {
    for s in fixtures() {
        let a = decode_all(&s);
        let mut dec = Decoder::new();
        dec.max_luma_samples = 1 << 20;
        for nal in split_annex_b(&s) {
            let _ = dec.push_nal(nal, None);
        }
        dec.flush();
        let mut b = Vec::new();
        while let Ok(f) = dec.next_frame() {
            let mut y = Vec::new();
            f.write_yuv(&mut y);
            b.push((f.poc, y));
        }
        assert_ne!(a.len(), 0);
        assert_eq!(a, b);
    }
}

#[test]
fn p4_chunking_invariance() {
    let mut rng = Rng(0xC4C4_0000_0000_0004);
    for s in fixtures() {
        let whole = decode_all(&s);
        let nals = split_annex_b(&s);
        let mut dec = Decoder::new();
        dec.max_luma_samples = 1 << 20;
        let mut out = Vec::new();
        let mut i = 0;
        while i < nals.len() {
            let n = 1 + rng.below(4);
            let mut chunk = Vec::new();
            for nal in &nals[i..(i + n).min(nals.len())] {
                chunk.extend_from_slice(&[0, 0, 0, 1]);
                chunk.extend_from_slice(nal);
            }
            let _ = dec.push_annexb(&chunk, None);
            while let Ok(f) = dec.next_frame() {
                let mut y = Vec::new();
                f.write_yuv(&mut y);
                out.push((f.poc, y));
            }
            i += n;
        }
        dec.flush();
        while let Ok(f) = dec.next_frame() {
            let mut y = Vec::new();
            f.write_yuv(&mut y);
            out.push((f.poc, y));
        }
        assert_eq!(whole, out);
    }
}

#[test]
fn p5_max_luma_samples_is_exact() {
    for s in fixtures() {
        let full = decode_all(&s);
        let first = full.first().map(|_| ()).is_some();
        assert!(first);
        // Probe the geometry with an unlimited decoder, then sit on the limit.
        let mut dec = Decoder::new();
        let _ = dec.push_annexb(&s, None);
        dec.flush();
        let f = dec.next_frame().expect("a picture");
        // `Frame` is cropped; the limit applies to the coded size, which is
        // at least the cropped size and at most one CTB larger per side.
        let cropped = (f.width * f.height) as u64;
        let mut tight = Decoder::new();
        tight.max_luma_samples = cropped - 1;
        let _ = tight.push_annexb(&s, None);
        tight.flush();
        assert!(tight.next_frame().is_err(), "a picture above max_luma_samples was decoded");
        let mut roomy = Decoder::new();
        roomy.max_luma_samples = cropped + 64 * (f.width + f.height) as u64 + 64 * 64;
        let _ = roomy.push_annexb(&s, None);
        roomy.flush();
        assert!(roomy.next_frame().is_ok(), "a picture within max_luma_samples was refused");
    }
}
