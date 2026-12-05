//! Kernels read only the footprint their contract names -- checked with
//! buffers allocated to EXACTLY that footprint, so any over-read runs off the
//! end of the allocation. Under the CI `sanitizers` job (address sanitizer) an
//! over-read is a report; without it this pins the arithmetic of the contract.
//!
//! Regression for the first fuzz campaign (2026-12-04): the SSE2 tail of the
//! horizontal FIR, reached from the AVX2 kernel for widths that are not a
//! multiple of 16, loaded 8 samples per tap pair where its 4 outputs need 4,
//! reading up to four samples past `w + N - 1` on the last row.

use rusty_h265_accel::mc;

fn plane(len: usize, seed: u32) -> Vec<u16> {
    let mut s = seed;
    (0..len)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 22) as u16 & 0x3ff
        })
        .collect()
}

#[test]
fn interp_reads_only_its_footprint() {
    let mut checked = 0;
    for n in [4usize, 8] {
        for w in [2usize, 4, 6, 8, 12, 20, 24, 28, 36] {
            for h in [1usize, 2, 4, 7] {
                for fx in 1..4usize {
                    for fy in [0usize, 1] {
                        let stride = w + n - 1 + 5;
                        // Rows `0 ..= h + n - 2`, the last one only `w + n - 1` long.
                        let len = stride * (h + n - 2) + w + n - 1;
                        let src = plane(len, (w * 131 + h * 7 + fx) as u32);
                        let mut dst = vec![0i16; w * h];
                        let mut tmp = vec![0i16; w * (h + n - 1)];
                        if n == 4 {
                            mc::interp_chroma(&src, stride, fx, fy, w, h, 10, &mut dst, &mut tmp, mc::Out::Pred);
                        } else {
                            mc::interp_luma(&src, stride, fx, fy, w, h, 10, &mut dst, &mut tmp, mc::Out::Pred);
                        }
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 400);
}
