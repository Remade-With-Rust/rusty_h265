# rusty_h265-accel: `unsafe` inventory

**Audited**: 2026-12-04 (1.0 hardening pass) · **Next audit**: with every new
kernel, and by 2027-03-04 · **Gate**: use-protection-please H-16 / H-11

`rusty_h265` (the decoder) is `#![forbid(unsafe_code)]`. This crate is the one
place `unsafe` is allowed, and with `--no-default-features` (no `simd`) it is
`forbid(unsafe_code)` too. Every line of it falls in the classes below.

## Classes

| Class | Where | Purpose | Why it is sound |
|---|---|---|---|
| **A. Raw-pointer SIMD loads/stores** | `deblock.rs`, `intra.rs`, `itx.rs`, `mc.rs`, `pixel.rs`, `sao.rs` (the `x86` / `arm` modules) | `loadu`/`storeu`/`loadl` intrinsics and `ptr.add(crate::at(i, stride, x))` inside `#[target_feature]` kernels | Each kernel is an `unsafe fn` whose `# Safety` doc names its footprint. Its only callers are the safe dispatchers in the same file, which prove the footprint first with **overflow-checked** arithmetic (`crate::span` / `crate::fits`, `edge_in_bounds`, `reach`, `pad_geometry_ok`) and otherwise take the scalar twin. The in-kernel offsets go through `crate::at`, which is `wrapping_*` because that proof already bounds every offset below the checked span (an offset that overflowed would break the kernel's contract first); it `debug_assert!`s the no-overflow half on every call. |
| **B. Register-only intrinsics** | the same kernels and their `#[inline(always)]` helpers | arithmetic / shuffle intrinsics, which are `unsafe` to call only because of the CPU-feature requirement | The CPU feature is the x86-64 (SSE2) / aarch64 (NEON) baseline, or was detected at runtime (`is_x86_feature_detected!`, cached in `detect`) before the dispatcher selected the kernel. AVX2-only helpers are private and only reachable from AVX2 kernels. |
| **C. Same-layout reinterpretation** | `mc.rs::as_i16` | `&[u16]` viewed as `&[i16]` (one `slice::from_raw_parts`) | Identical size and alignment; length and lifetime carried over; every HEVC sample is below 2^14, so the bit pattern is the same non-negative value. |

No `transmute`, no `static mut`, no `unsafe impl`, no FFI, no inline assembly,
no allocation through raw pointers.

## Per-file counts (source scan, 2026-12-04)

| File | `unsafe {}` blocks | `unsafe fn` | `#[target_feature]` fns | Dispatchers (safe `pub fn`) |
|---|--:|--:|--:|---|
| `deblock.rs` | 38 | 7 | 1 | `luma_edge` |
| `intra.rs` | 108 | 14 | 14 | `angular`, `angular_t`, `planar`, `dc_fill`, `transpose` |
| `itx.rs` | 62 | 10 | 11 | `idct_block`, `accum`, `shift_clip`, `accum_butterfly`, `transform_skip` (pixel) |
| `mc.rs` | 150 | 22 | 17 | `interp_luma`, `interp_chroma`, `interp_chroma2` (via `copy_shift`, `fir_h`, `fir_v*`, `dual8_2d`, `resolve_out`) |
| `pixel.rs` | 205 | 23 | 20 | `put_uni`, `put_bi`, `add_residual`, `pad_footprint`, `pad_footprint2`, `avg_block`, `put_bi_fp`, `add_residual_const`, `weighted_uni`, `weighted_bi`, `transform_skip` |
| `sao.rs` | 92 | 12 | 10 | `sao_band`, `sao_edge` |
| **Total** | **655** | **88** | **73** | 27 |

Every `unsafe {}` block carries a `// SAFETY:` comment and every `unsafe fn` a
`# Safety` section: `tools/hardening/pattern_rules.py` (R1, R2) enforces both
in CI. Inside kernels the comment names the class (A: "inside `<fn>`'s
`# Safety` contract", B: "register-only"); at the dispatchers it names the
check that discharges the kernel's contract.

## Verification

- **Oracle tests**: every kernel has a `*_matches_scalar` test against its safe
  scalar twin (bit-exact, `assert_eq!`), on x86-64 and aarch64.
- **Soundness sweep**: `tests/dispatch_soundness.rs` drives every dispatcher
  with adversarial geometry (wrapping strides, zero sizes, offsets near
  `usize::MAX`, unaligned widths); `tests/footprint_exact.rs` allocates
  buffers to exactly the contracted footprint. Both run under
  AddressSanitizer in the `hardening` workflow.
- **Fuzzing**: `fuzz/fuzz_targets/accel_kernels.rs` (the sweep harness,
  coverage-guided) and the three decoder targets under ASan.
- **Conformance**: 147/147 JCT-VC HEVC_v1 streams bit-exact with the kernels on.

## Findings fixed in this pass (2026-12-04)

1. **Wrapping footprint proofs (class A, reachable from safe code).** Every
   dispatcher proved its footprint as `stride * (h - 1) + w` (and similar)
   without overflow checks. A caller passing a huge stride or a zero height
   wrapped the bound small, the check passed, and the kernel wrote through a
   wild pointer: `pixel::put_uni(&mut dst, 1 << 63, &src, 8, 3, 8)` corrupted
   the heap (`STATUS_HEAP_CORRUPTION`). The decoder never passes such
   geometry; a direct user of this crate could. All proofs now use the
   overflow-checked helpers; the intra dispatchers also require a power-of-two
   block size, which the kernels assume, and `angular`/`angular_t` check the
   low end of the reference footprint (`angle_footprint_ok`: angle in
   `-32..=32`, `off + (n * angle >> 5) >= 0`) -- a negative angle with a small
   `off` read before `refb` (ASan, 400k-case sweep in CI). Regression:
   `tests/dispatch_soundness.rs`.
2. **SSE2 FIR tail over-read (class A, reachable from a hostile stream).**
   `mc::x86::fir_h_sse2_tail` loaded 8 samples per tap pair where its 4
   outputs use 4, reading up to four samples (8 bytes) past the contracted
   `w + N - 1` footprint -- past the end of the reference plane for a block in
   its bottom-right corner. Found by `decode_annexb` / `decode_nal` under ASan
   (12 reports, one root cause). Fixed with 64-bit loads of exactly the lanes
   used; output bit-identical. Regressions:
   `crates/rusty_h265/tests/fuzz_regressions/`, `tests/footprint_exact.rs`.

## Findings fixed in the H-05 pass (2026-12-05)

3. **Angular reference index truncated through `i32` (class A, reachable from
   safe code).** The angular kernels formed the reference index as
   `(off as i32 + iidx + 1) as usize`. `angle_footprint_ok` and the length
   check accept any `off` the slice can hold, so an `off` above `i32::MAX` -- a
   caller with a reference buffer over 4 GiB -- truncated, and the kernel read
   through a pointer outside `refb`. Not reachable from the decoder (its `off`
   is at most 32). The index is now formed in `usize`
   (`off.wrapping_add_signed(iidx + 1)`, bounded by `angle_footprint_ok`; the
   scalar twins use the checked form), and `angle_footprint_ok`'s doc carries
   the range proof.

## Geiger baseline (H-11)

See the plan file's H-11 row for the `cargo geiger --all-features` numbers
archived with this audit. The next pass must not exceed them without a row
here explaining the new `unsafe`.
