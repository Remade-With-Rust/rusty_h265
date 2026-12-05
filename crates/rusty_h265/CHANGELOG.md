# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- **Release builds run with overflow checks on** (`overflow-checks = true` in
  the workspace `[profile.release]`; hardening gate H-05, now closed rather
  than waived). An arithmetic overflow anywhere in the decoder stops the
  process instead of producing a wrong picture. Turning the checks on first
  cost +9.4% CPU time (20/20 paired rounds, z = 4.47). The hot arithmetic was
  then proved in range -- a comment and a `debug_assert!` at each site, never
  a blind wrap -- until the checked build measured -0.36% against the
  unchecked 1.0.0 build (7/20 rounds slower, z = -1.34), inside the null arm
  (+0.15%), over 8 JCT-VC and 3 x265 streams. Still 147/147 JCT-VC HEVC_v1
  bit-exact with 6183/6183 SEI picture hashes, with overflow checks and debug
  assertions both on.

### Fixed

- **`coeff_abs_level_remaining` could overflow on a hostile stream.** It was
  evaluated in `u32`: a 31-bin prefix with `cRiceParam >= 3` is
  `2^31 + 16` before its 31-bit suffix, and persistent Rice adaptation lets
  `cRiceParam` reach 31, where the caller's `3 * (1 << rice)` overflowed too.
  Without overflow checks that wrapped into a garbage level; with them it
  would have aborted. Now evaluated in `u64` and rejected as `InvalidData`
  beyond any level a conforming stream can code. Regression tests in
  `ctu::residual::tests`.

## [1.0.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.8.0...rusty_h265-v1.0.0) - 2026-12-04

The 1.0 hardening release: audited against the house hardening standard
(`docs/plans/use-protection-please.md`), with every v1.0 gate closed or under a
written, time-bounded waiver. Still 147/147 JCT-VC HEVC_v1 bit-exact.

### Security

- **Out-of-bounds read in chroma motion compensation (via `rusty_h265-accel`).**
  The SSE2 tail of the horizontal interpolation filter, reached from the AVX2
  kernel for block widths that are not a multiple of 16, read up to 8 bytes
  past the end of the reference plane for a block in its bottom-right corner.
  Found by the new `decode_annexb` / `decode_nal` fuzz targets under
  AddressSanitizer; fixed in `rusty_h265-accel` 1.0.0, output unchanged.
  Regression inputs: `tests/fuzz_regressions/`.
- **Panic on a hostile slice header.** `lt_idx_sps` (read in Ceil(Log2(n))
  bits) indexed the SPS's long-term reference list unchecked, so a stream
  naming an entry past the list panicked the decoder. Now
  `Error::InvalidData`. Found by the `parse_params` fuzz target. Regression
  input: `tests/fuzz_regressions/params-*`.
- **Panic on a parameter set re-sent mid-picture.** A continuation slice was
  parsed against the SPS/PPS currently in the tables but decoded into the
  picture built from the activated ones; a re-sent SPS with a larger picture
  let `slice_segment_address` pass validation and index past the picture's
  tile maps. Continuation segments now parse against the activated sets, and
  the CTU loop checks the address locally. Found by `decode_annexb`.
- **Arithmetic overflow on a non-conforming CABAC start.** An initial
  `ivlOffset` of 510 or 511 (forbidden by §9.3.2.5) broke the engine's
  `offset < range` invariant; with overflow checks on this panicked, without
  them it decoded garbage. The offset is now clamped into range at
  (re)initialisation; conforming streams are unaffected. Found by
  `decode_nal`.
- New `Decoder::max_luma_samples` (default `DEFAULT_MAX_LUMA_SAMPLES`, the
  level 6.2 maximum of 35,651,584 luma samples): pictures larger than the limit
  are refused with `Error::Unsupported` at activation instead of being
  allocated. Lower it when decoding untrusted input.

### Added

- Threat model (`docs/threat-model.md`), `SECURITY.md`, `deny.toml`, a
  `cargo vet` store (15 of 15 dependencies audited), a committed `Cargo.lock`
  and a pinned toolchain.
- Four cargo-fuzz targets (`fuzz/`): `decode_annexb`, `decode_nal`,
  `parse_params` and `accel_kernels`, run daily in the new `hardening`
  workflow alongside clippy pedantic, AddressSanitizer, audit/deny/vet, SBOM
  generation, binary-hardening checks and weekly Miri.

### Changed

- Clippy pedantic + nursery lint policy at the workspace level (reasoned
  allow-list in `Cargo.toml`); mechanical lint fixes, no behaviour change.

## [0.8.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.4...rusty_h265-v0.8.0) - 2026-11-28

### Added

- *(decoder)* decode 4:2:2 and 4:4:4 (HEVC range extensions) ([#19](https://github.com/Remade-With-Rust/rusty_h265/pull/19))

## [0.7.4](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.3...rusty_h265-v0.7.4) - 2026-11-27

### Added

- *(decoder)* decode 4:0:0 (monochrome) streams ([#17](https://github.com/Remade-With-Rust/rusty_h265/pull/17))

## [0.7.3](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.2...rusty_h265-v0.7.3) - 2026-11-26

### Added

- *(decoder)* admit range-extensions profile streams that use no RExt tool ([#15](https://github.com/Remade-With-Rust/rusty_h265/pull/15))

## [0.7.2](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.1...rusty_h265-v0.7.2) - 2026-11-23

### Other

- update Cargo.toml dependencies

## [0.7.1](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.0...rusty_h265-v0.7.1) - 2026-11-08

### Other

- dual-plane chroma interpolation and edge-padding kernels (-4.5% Ir inter)

## [0.7.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.6.2...rusty_h265-v0.7.0) - 2026-11-07

### Other

- performance tables for the instruction-count release
- cargo fmt and clippy clean
- [**breaking**] instruction-count campaign, 1.37-1.50x faster decode, bit-exact

## [0.6.2](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.6.1...rusty_h265-v0.6.2) - 2026-10-17

### Other

- update Cargo.toml dependencies
