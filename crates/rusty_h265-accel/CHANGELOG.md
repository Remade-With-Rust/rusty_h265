# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- **Angular prediction: reference index truncated through `i32`.** The
  angular kernels formed the reference index as `(off as i32 + ...) as usize`,
  so an `off` above `i32::MAX` (a reference buffer over 4 GiB) truncated and
  sent the kernel through a pointer outside the slice from a safe call. Not
  reachable from the decoder. The index is now formed in `usize`.

### Changed

- **Kernel arithmetic proved, not checked, on the hot paths** (hardening gate
  H-05: the workspace release profile now has overflow checks on). In-kernel
  pointer offsets go through `crate::at`, bounded by the dispatcher's
  overflow-checked footprint proof; the fused MC output carries its rounding
  offset precomputed; the transform's table row stride is formed once per
  call; the deblocking decision sums are bounded by the `u16` sample type.
  Each site carries its proof and a `debug_assert!`; output is unchanged.

## [1.0.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-accel-v0.8.0...rusty_h265-accel-v1.0.0) - 2026-12-04

The 1.0 hardening release. Every safe dispatcher is now sound for any
arguments; the `unsafe` inventory is in `UNSAFE.md`.

### Security

- **Wrapping footprint proofs.** Every dispatcher proved its footprint as
  `stride * (h - 1) + w` (and similar) without overflow checks, so a caller
  passing a huge stride or a zero height could make the bound wrap, pass the
  length check, and send a SIMD kernel through a wild pointer from safe code
  (e.g. `pixel::put_uni` with a 2^63 stride corrupted the heap). The decoder
  never passed such geometry. All proofs now go through overflow-checked
  helpers; the intra dispatchers also require power-of-two block sizes, which
  the kernels assume, and `angular`/`angular_t` now also check the LOW end of
  their reference footprint (a negative or out-of-range angle with a small
  `off` read before the slice; found by the same sweep under ASan in CI).
  Regression: `tests/dispatch_soundness.rs`.
- **SSE2 FIR tail over-read.** `mc`'s horizontal filter tail loaded 8 samples
  per tap pair where its 4 outputs use 4, reading up to 8 bytes past the
  contracted footprint (past the reference plane for a block in its
  bottom-right corner). Now 64-bit loads of exactly the lanes used;
  bit-identical. Regression: `tests/footprint_exact.rs`.

### Added

- `UNSAFE.md`; a `// SAFETY:` comment on every `unsafe` block and a
  `# Safety` section on every `unsafe fn`, enforced in CI.

## [0.7.1](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-accel-v0.7.0...rusty_h265-accel-v0.7.1) - 2026-11-08

### Other

- dual-plane chroma interpolation and edge-padding kernels (-4.5% Ir inter)

## [0.7.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-accel-v0.6.2...rusty_h265-accel-v0.7.0) - 2026-11-07

### Other

- [**breaking**] instruction-count campaign, 1.37-1.50x faster decode, bit-exact
