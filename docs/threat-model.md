# rusty_h265: threat model

**Scope**: the two published crates, `rusty_h265` (the decoder) and
`rusty_h265-accel` (its SIMD kernels), as released from this repository and as
vendored by `remade_ffmpeg_rs`. **Reviewed**: 2026-12-04, against `main` at
`c91b1b1` (0.8.0) plus branch `release/1.0-hardening`. **Re-review**: after any
new public entry point, any new `unsafe` kernel, any new runtime dependency, a
new coding tool from a later profile, or by 2027-03-04, whichever is first
(H-02).

## What the crates are

A from-scratch, pure-Rust HEVC / H.265 decoder: Main, Main 10, Main Still
Picture and the format range extensions (4:0:0 to 4:4:4, 8 to 12 bit). **No
runtime dependencies** outside the pair, **no I/O, no networking, no threads,
no FFI, no secrets.** It turns an Annex-B byte stream (or NAL units) into
decoded pictures, in memory, for whoever calls it.

- `rusty_h265` is `#![forbid(unsafe_code)]`.
- `rusty_h265-accel` is the one crate allowed `unsafe`: `#[target_feature]`
  SIMD kernels (SSE2 / SSE4.1 / AVX2 on x86-64, NEON on aarch64) behind safe
  dispatchers, each paired with a scalar twin it is tested against
  bit-exactly. With `--no-default-features` it is `forbid(unsafe_code)` too.
  Inventory: [`crates/rusty_h265-accel/UNSAFE.md`](../crates/rusty_h265-accel/UNSAFE.md).

Process-global state: relaxed atomic census counters, `OnceLock` caches of the
detected ISA and of `RH265_*` debugging environment variables. The
environment belongs to the process owner and is trusted (see "Out of scope").

## Assets

| Asset | Why it matters |
|---|---|
| Memory safety of the host process | The decoder runs in-process; a memory-safety bug is the host's bug, and a video decoder is a classic remote-code-execution surface. |
| Availability of the host | A panic, hang or unbounded allocation on a hostile stream takes the caller down. |
| Integrity of the output | Wrong pictures from a conforming stream are silent corruption downstream. |

There is no confidentiality asset: the crates hold no keys, credentials or
personal data, and return nothing but the caller's own media.

## Adversaries

1. **A malicious bitstream supplier.** Controls every byte the decoder sees: an
   uploaded file, a network stream, a demuxed track. The primary adversary.
2. **A careless or malicious caller of `rusty_h265-accel`.** Every kernel
   dispatcher is a safe `pub fn`, so it must stay sound for arguments the
   decoder would never pass (wrapping strides, zero or huge sizes).
3. **A compromised dependency.** There are no third-party runtime dependencies.
   The only optional one is our own `rusty_alloc-api`, behind the binary-only
   `bench-alloc` feature; `cargo vet` covers its closure.

Out of scope: an attacker who already runs code in the host process or
controls its environment variables (the `RH265_*` switches are developer
diagnostics, and `RH265_ISA=scalar` deliberately panics to stop a misleading
measurement); timing side channels (nothing secret is processed).

## Entry points (the untrusted surface)

| Entry point | Input | Notes |
|---|---|---|
| `Decoder::push_annexb(&[u8], pts)` | any byte chunk | start-code split, then `push_nal` per unit |
| `Decoder::push_nal(&[u8], pts)` | one NAL unit | the demuxer path (MP4 / Matroska length-prefixed samples) |
| `Decoder::flush` / `next_frame` | none | DPB bumping and output; drive the state a hostile stream left behind |
| `nal::split_annex_b`, `nal::unescape`, `nal::NalHeader::parse` | any bytes | byte layers, word-at-a-time fast paths |
| `ps::parse_vps` / `parse_sps` / `parse_pps`, `ps::TileLayout::new` | RBSP bytes | parameter sets: every range is checked against Annex A / §7.4 limits |
| `slice::parse_slice_header` | RBSP + active SPS/PPS | cross-checks against the parameter sets |
| `sei::parse_picture_hash` | RBSP bytes | the decoded-picture-hash SEI (only parsed when `verify_sei`) |
| every safe `pub fn` in `rusty_h265-accel` | slices + geometry | must reject any footprint that does not fit its slices |

## STRIDE pass

| Threat | Applies? | Analysis / mitigation |
|---|---|---|
| **S**poofing | No | No identities or authentication. |
| **T**ampering | Output integrity | A tampered stream yields wrong-but-valid pictures by design (HEVC has no integrity protection beyond the optional picture-hash SEI, which `verify_sei` checks). Conformance is gated bit-exact: 147/147 JCT-VC HEVC_v1 streams plus the RExt fixtures. |
| **R**epudiation | No | No actions to attribute. |
| **I**nformation disclosure | Memory reads | The only path is an out-of-bounds read. The decoder is safe Rust; the kernels read through raw pointers only after the dispatcher has proven the footprint with overflow-checked arithmetic (`accel::span` / `accel::fits`). |
| **D**enial of service | **Yes: the live threat** | (a) *Panics*: a panic on hostile input is a bug; four coverage-guided fuzz targets (ASan, and a separate overflow-checked build) run against every entry point above, daily in CI. (b) *Hangs*: every loop is bounded by picture geometry from a validated SPS (≤ 16888 x 16888, CTB 16 to 64) or by the NAL length. (c) *Memory*: a picture is allocated at activation from SPS geometry, so the decoder refuses pictures above `max_luma_samples` (default: the level 6.2 `MaxLumaPs`, 35,651,584 luma samples, about 214 MB per 4:4:4 16-bit picture); a host decoding untrusted input should lower it. The DPB is bounded by `sps_max_dec_pic_buffering` (≤ 16) plus the missing references a single picture can name; the output queue grows only until the caller drains it. |
| **E**levation of privilege | Memory corruption | Same surface as disclosure: kernel writes go only to footprints the dispatcher proved. No FFI, no `transmute` outside `accel`'s two documented same-layout reinterpretations, no raw allocation. |

## Highest-value attack path

A crafted stream (or a direct caller) that drives a SIMD kernel out of bounds,
for memory corruption. Mitigations: overflow-checked footprint proofs at every
dispatcher, scalar fallback whenever a proof fails, `*_matches_scalar` oracle
tests, the `accel_kernels` fuzz target with adversarial geometry, and ASan on
the decoder fuzz targets. Next: a crafted stream that panics, hangs or
exhausts memory (DoS), mitigated by the fuzz campaign, the `max_luma_samples`
cap, and bounds-checked safe Rust everywhere else.

## Residual risks

Tracked with owners and review dates in each crate's plan file:
[`crates/rusty_h265/docs/plans/use-protection-please.md`](../crates/rusty_h265/docs/plans/use-protection-please.md) and
[`crates/rusty_h265-accel/docs/plans/use-protection-please.md`](../crates/rusty_h265-accel/docs/plans/use-protection-please.md).
