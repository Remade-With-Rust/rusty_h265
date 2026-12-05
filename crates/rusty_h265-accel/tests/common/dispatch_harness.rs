// Shared by `tests/dispatch_soundness.rs` (a seeded sweep, every `cargo test`)
// and `fuzz/fuzz_targets/accel_kernels.rs` (coverage-guided, Linux CI): one
// byte string drives one dispatcher call with arbitrary geometry.
//
// Every `pub fn` in the kernel crate is safe, so no combination of slice
// lengths, strides, offsets and block sizes may reach a SIMD kernel with an
// out-of-bounds footprint. The decoder only ever passes consistent geometry;
// this passes everything else too -- huge strides that make
// `stride * (h - 1) + w` wrap, zero heights, offsets near `usize::MAX`, widths
// that are not a multiple of the vector width.
//
// A dispatcher may PANIC on geometry its scalar twin cannot index (a malformed
// call), so panics are caught and ignored. What it may not do is touch memory
// outside the slices it was given: a wild stride is a segfault, a small
// overrun is an AddressSanitizer report.
//
// Run WITHOUT debug assertions: the dispatchers `debug_assert!` the geometry
// the decoder guarantees, and this deliberately violates it.

use std::panic::{catch_unwind, AssertUnwindSafe};

use rusty_h265_accel::{deblock, intra, itx, mc, pixel, sao};

struct Cur<'a>(&'a [u8]);

impl Cur<'_> {
    fn u8(&mut self) -> u8 {
        let Some((&b, rest)) = self.0.split_first() else { return 0 };
        self.0 = rest;
        b
    }
    fn small(&mut self, max: usize) -> usize {
        usize::from(self.u8()) % (max + 1)
    }
    /// A geometry value: usually small, sometimes adversarial.
    fn geo(&mut self) -> usize {
        match self.u8() % 8 {
            0 => usize::MAX - self.small(64),
            1 => (1usize << (self.small(63))).wrapping_add(self.small(8)),
            2 => usize::MAX / (2 + self.small(16)),
            _ => self.small(200),
        }
    }
    fn i32(&mut self) -> i32 {
        i32::from_le_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }
    fn len(&mut self) -> usize {
        usize::from(u16::from_le_bytes([self.u8(), self.u8()])) % 8192
    }
}

fn quiet<F: FnOnce()>(f: F) {
    let _ = catch_unwind(AssertUnwindSafe(f));
}

/// Number of dispatchers `run` selects between (the first byte, modulo this).
pub const DISPATCHERS: u8 = 24;

/// One dispatcher call, chosen and parameterised by `data`.
pub fn run(data: &[u8]) {
    let mut c = Cur(data);
    let which = c.u8();
    let (la, lb, lc) = (c.len(), c.len(), c.len());
    let mut a16 = vec![0x1234u16; la];
    let mut b16 = vec![0x0101u16; lb];
    let mut ai16 = vec![7i16; la];
    let bi16 = vec![-3i16; lb];
    let mut ci16 = vec![1i16; lc];
    let mut ai32 = vec![5i32; la];
    let mut bi32 = vec![-9i32; lb];
    let max = (c.i32() & 0x3fff).max(1);
    match which % DISPATCHERS {
        0 => {
            let (s, x, y, d) = (c.geo(), c.geo(), c.geo(), c.small(1));
            let (beta, tc) = (c.i32() & 127, c.i32() & 63);
            let (np, nq) = (c.u8() & 1 != 0, c.u8() & 1 != 0);
            quiet(|| deblock::luma_edge(&mut a16, s, x, y, d, beta, tc, np, nq, max));
        }
        1 => {
            let (s, n, off, ang) = (c.geo(), c.small(80), c.geo(), c.i32() % 40);
            quiet(|| intra::angular(&mut a16, s, n, &bi16, off, ang, max));
        }
        2 => {
            let (s, n, off, ang) = (c.geo(), c.small(80), c.geo(), c.i32() % 40);
            quiet(|| intra::angular_t(&mut a16, s, n, &bi16, off, ang, max));
        }
        3 => {
            let (s, n, l2) = (c.geo(), c.small(80), c.small(8) as u32);
            quiet(|| intra::planar(&mut a16, s, n, &ai16, &bi16, l2));
        }
        4 => {
            let (s, n) = (c.geo(), c.small(80));
            quiet(|| intra::dc_fill(&mut a16, s, n, 77));
        }
        5 => {
            let (ds, ss, n) = (c.geo(), c.geo(), c.small(80));
            quiet(|| intra::transpose(&mut a16, ds, &b16, ss, n));
        }
        6 => {
            let (n, zw, zh, sh, dst) = (c.small(40), c.small(40), c.small(40), c.small(20) as u32, c.u8() & 1 != 0);
            let tab = vec![3i16; c.len()];
            let dtab = vec![2i16; c.len()];
            quiet(|| {
                let _ = itx::idct_block(&mut ai32, &mut bi32, n, zw, zh, sh, dst, &tab, &dtab);
            });
        }
        7 => {
            let (s_in, tstep, k0, kstep, nz, len) = (c.geo(), c.geo(), c.geo(), c.geo(), c.geo(), c.small(40));
            let tab = vec![3i16; c.len()];
            let src = bi32.clone();
            quiet(|| itx::accum(&mut ai32, &src, s_in, &tab, tstep, k0, kstep, nz, len));
        }
        8 => {
            let (n, sh) = (c.geo(), c.small(40) as u32);
            let src = bi32.clone();
            quiet(|| itx::shift_clip::<true>(&mut ai32, &src, n, sh, -max, max));
        }
        9 => {
            let (s_in, tstep, nz, n) = (c.geo(), c.geo(), c.geo(), c.small(40));
            let tab = vec![3i16; c.len()];
            let src = bi32.clone();
            quiet(|| itx::accum_butterfly(&mut ai32, &src, s_in, &tab, tstep, nz, n));
        }
        10 => {
            let (s, w, h, bd) = (c.geo(), c.small(80), c.small(80), 8 + c.small(8) as u8);
            quiet(|| pixel::put_uni(&mut a16, s, &bi16, w, h, bd));
        }
        11 => {
            let (s, w, h, bd) = (c.geo(), c.small(80), c.small(80), 8 + c.small(8) as u8);
            quiet(|| pixel::put_bi(&mut a16, s, &ai16, &bi16, w, h, bd));
        }
        12 => {
            let (s, w, h) = (c.geo(), c.small(80), c.small(80));
            quiet(|| pixel::add_residual(&mut a16, s, &bi32, w, h, max));
        }
        13 => {
            let (ds, ss, w, h) = (c.geo(), c.geo(), c.small(80), c.small(80));
            quiet(|| pixel::copy_block(&mut a16, ds, &b16, ss, w, h));
        }
        14 => {
            let (s, wd, ht, fw, fh) = (c.geo(), c.small(200), c.small(200), c.small(90), c.small(90));
            let (x0, y0) = (c.i32() % 4096, c.i32() % 4096);
            quiet(|| pixel::pad_footprint(&mut a16, &b16, s, wd, ht, x0, y0, fw, fh));
        }
        15 => {
            let (ds, as_, bs, w, h) = (c.geo(), c.geo(), c.geo(), c.small(80), c.small(80));
            let bb = b16.clone();
            quiet(|| pixel::avg_block(&mut a16, ds, &bb, as_, &b16, bs, w, h));
        }
        16 => {
            let (ds, ss, w, h, bd) = (c.geo(), c.geo(), c.small(80), c.small(80), 8 + c.small(8) as u8);
            quiet(|| pixel::put_bi_fp(&mut a16, ds, &b16, ss, &bi16, w, h, bd));
        }
        17 => {
            let (s, w, h) = (c.geo(), c.small(80), c.small(80));
            quiet(|| pixel::add_residual_const(&mut a16, s, 99, &bi32, w, h, max));
        }
        18 => {
            let (s, w, h, wt, off, l2) = (c.geo(), c.small(80), c.small(80), c.i32() % 256, c.i32() % 4096, c.small(14) as i32);
            quiet(|| pixel::weighted_uni(&mut a16, s, &bi16, w, h, wt, off, l2, max));
        }
        19 => {
            let (s, w, h, w0, w1, ob, l2) = (c.geo(), c.small(80), c.small(80), c.i32() % 256, c.i32() % 256, c.i32() % 4096, c.small(14) as i32);
            quiet(|| pixel::weighted_bi(&mut a16, s, &ai16, &bi16, w, h, w0, w1, ob, l2, max));
        }
        20 => {
            let (n, sh) = (c.small(40), c.small(40) as u32);
            quiet(|| pixel::transform_skip(&mut ai32, n, sh));
        }
        21 => {
            let (s, x0, y0, w, h, sh, pos) = (c.geo(), c.geo(), c.geo(), c.small(80), c.small(80), c.small(16) as u32, c.u8());
            let mut band = [0i16; 32];
            for v in band.iter_mut() {
                *v = i16::from(c.u8() as i8);
            }
            quiet(|| sao::sao_band(&mut a16, &b16, s, x0, y0, w, h, sh, pos, &band, max));
        }
        22 => {
            let (s, x0, y0, w, h) = (c.geo(), c.geo(), c.geo(), c.small(80), c.small(80));
            let da = (c.i32() % 3 - 1, c.i32() % 3 - 1);
            let db = (c.i32() % 3 - 1, c.i32() % 3 - 1);
            let offs = [i16::from(c.u8() as i8), i16::from(c.u8() as i8), i16::from(c.u8() as i8), i16::from(c.u8() as i8)];
            quiet(|| sao::sao_edge(&mut a16, &b16, s, x0, y0, w, h, da, db, &offs, max));
        }
        _ => {
            let (s, fx, fy, w, h, bd) = (c.geo(), c.small(8), c.small(8), c.small(80), c.small(80), 8 + c.small(8) as u8);
            let ps = c.geo();
            let mode = c.u8() % 3;
            let chroma = c.u8() & 1 != 0;
            let other = bi16.clone();
            quiet(|| {
                let out = match mode {
                    0 => mc::Out::Pred,
                    1 => mc::Out::Uni { pic: &mut b16, stride: ps },
                    _ => mc::Out::Bi {
                        pic: &mut b16,
                        stride: ps,
                        other: &other,
                    },
                };
                if chroma {
                    mc::interp_chroma(&a16, s, fx, fy, w, h, bd, &mut ai16, &mut ci16, out);
                } else {
                    mc::interp_luma(&a16, s, fx, fy, w, h, bd, &mut ai16, &mut ci16, out);
                }
            });
        }
    }
}
