# rusty_h265-accel — hardening audit

**Standard**: Remade-With-Rust recursive hardening process — see the skill's `STANDARD.md`
**Registry**: 41 H-gates / phases 0–11 + 14 C-gates / phase 12 (`use-protection-please` v1)
**Unit**: `crates/rusty_h265-accel` — library crate (the decoder's SIMD kernels: the one crate allowed `unsafe`), published on crates.io
**Tier**: critical-path — its kernels run on untrusted bitstream data and every dispatcher is a safe `pub fn` reachable with arbitrary arguments
**Mirrors**: https://crates.io/crates/rusty_h265-accel (renders `crates/rusty_h265-accel/README.md` on publish; absolute link) — every one of these carries the generated block and **must be
re-rendered in the same pass as this file**; a stale mirror reports a posture the unit no
longer has (SKILL.md §3.1). Render all faces with `python tools/hardening/render_tables.py`.
**Compliance**: none — pure in-memory kernels: no persistence, no network, no personal data (scope triage: the skill's `COMPLIANCE.md` §1)
**Architect**: Tim Almond — accountable for this unit's security design; rendered
at the foot of the block in every README and mirror
**Audit depth**: deep
**Audited**: 2026-12-04 by Claude (for Tim Almond) · **Next review**: 2027-03-04

> Source of truth for this unit's hardening status. The README's status table is
> **generated from this file** — edit here, then run:
> `python tools/hardening/render_tables.py`

**Status tokens**: `Completed` (evidenced pass) · `Scheduled` (owner + date in Target) ·
`Incomplete` (not done, or not evidenced) · `N/A` (out of tier — reason required in
Evidence; excluded from the totals).

---

## Threat sketch

*Assets* — memory safety of the host process (the kernels dereference raw pointers)
*Adversaries* — a malicious bitstream supplier (through the decoder); a careless or malicious direct caller of the safe dispatchers
*Highest-value attack path* — geometry that makes a dispatcher's footprint proof pass while the kernel walks off the slice (memory corruption from safe code)
*Full model* — [`docs/threat-model.md`](../../../../docs/threat-model.md); inventory: [`UNSAFE.md`](../../UNSAFE.md)

---

## Checklist

`★` = v1.0.0-blocking. Full probe and pass criteria per gate: the skill's `CHECKLIST.md`.

### Phase 0 — Threat modeling

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-01 | ★ Threat model documented and linked from README | Completed | `docs/threat-model.md` covers both crates (the accel crate is adversary 2 and the highest-value path); linked from this crate's README "Security" section | |
| H-02 | Threat model revisited after last major change | Completed | model dated 2026-12-04 = date of the last `src/` change (the footprint-proof and FIR-tail fixes) | |

### Phase 1 — Toolchain

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-03 | Toolchain pinned (`rust-toolchain.toml`) | Completed | workspace `rust-toolchain.toml`: `1.100.0` + rustfmt + clippy | |
| H-04 | Committed `.cargo/config.toml` hardening defaults | Completed | workspace `.cargo/config.toml` (frame pointers + RELRO/BIND_NOW/noexecstack on Linux); the crate ships no binary of its own | |
| H-05 | ★ Release profile hardened (overflow-checks, LTO, panic policy) | Completed | workspace `[profile.release]`: **`overflow-checks = true`**, `codegen-units = 1`, `panic = "abort"`; closed on cost with the decoder (its plan, H-05, has the numbers and method). In this crate: in-kernel pointer offsets go through `crate::at` (wrapping, bounded by the dispatcher's overflow-checked `span`/`fits`, `debug_assert!`ed per call), the fused MC output's rounding offset is precomputed by the dispatcher, the transform's table row stride is formed once per call, the angular kernels' per-row index arithmetic is bounded by `angle_footprint_ok` (and no longer truncates `off` through `i32` -- a safe-call out-of-slice pointer for `off > i32::MAX`, fixed), and the deblocking decision sums are bounded by the `u16` sample type. Footprint proofs themselves stay explicitly checked (`span`/`fits`) regardless of the profile. Kernel crate overflow branches: 7,845 -> 2,006, 1,582 of them in the MC filters' unrolled scalar remainder loops (only 2-wide chroma blocks reach them) | |
| H-06 | Security toolchain available to CI and developers | Completed | `hardening.yml` installs the pinned tool set (shared with the decoder) | |

### Phase 2 — Supply chain

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-07 | ★ `Cargo.lock` committed | Completed | workspace `Cargo.lock` tracked; this crate has **zero dependencies** | |
| H-08 | ★ `deny.toml` policy present and enforced | Completed | workspace `deny.toml` (advisories, licenses, bans with `wildcards = "deny"`, sources); `cargo deny check` → all ok (2026-12-04) | |
| H-09 | ★ Vulnerability scan clean (`cargo audit`) | Completed | `cargo audit --deny warnings` → exit 0 (2026-12-04); the crate has no dependencies | |
| H-10 | ★ `cargo vet` coverage complete | Completed | zero dependencies; the workspace store `cargo vet --locked` → 15 fully audited, 0 exempted | |
| H-11 | Unsafe inventory measured and trending down (geiger) | Completed | `cargo geiger --all-features` (2026-12-04): **functions 86/86, expressions 6494/6494** (every intrinsic call counts), impls 0/0, traits 0/0; `UNSAFE.md` per-file counts (655 `unsafe {}` blocks, 88 `unsafe fn`, 73 `#[target_feature]` fns). First pass — the baseline the next must not exceed without an `UNSAFE.md` row | |
| H-12 | ★ SBOM generated and published with releases | Incomplete | CycloneDX SBOM generated per PR (0 components) and attached to every release by `release-plz.yml` from 1.0.0 on; no published release carries one yet. **Waiver ACCEPTED** (Tim Almond, 2026-12-05) (decoder plan, H-12) | waiver accepted to 2026-12-31 |
| H-13 | Git deps pinned; no unknown registries or sources | Completed | no dependencies at all; `[sources]` denies unknown registry and git | |
| H-14 | Dependency freshness reviewed, human-in-the-loop updates | Completed | no dependencies to update; Dependabot covers the workspace and the pinned actions | |

### Phase 3 — Code level

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-15 | ★ Workspace lint policy set and clean | Completed | inherits the workspace pedantic + nursery policy (`[lints] workspace = true`) plus `#![deny(unsafe_op_in_unsafe_fn)]`; `cargo clippy --workspace --all-targets -- -D warnings` clean with `--all-features`, default and `--no-default-features` (2026-12-04) | |
| H-16 | ★ `unsafe` isolated, SAFETY-commented, inventoried | Completed | `UNSAFE.md` (audited 2026-12-04): three classes (raw-pointer SIMD loads/stores, register-only intrinsics, one same-layout `u16`→`i16` view), per-file counts, 27 dispatchers. All 655 `unsafe {}` blocks carry a `// SAFETY:` comment and all 88 `unsafe fn` a `# Safety` section (pattern rules R1/R2, 0 violations, CI-enforced). The dispatchers were audited by hand and rewritten to prove footprints with overflow-checked arithmetic (finding 1 below) | |
| H-17 | Arithmetic safety explicit | Completed | every footprint proof goes through `span`/`fits`/`edge_in_bounds`/`reach`/`pad_geometry_ok` (checked mul/add, rejects empty and wrapping geometry); pattern rule R6 forbids the old unchecked `len() >= s * (h - 1) + w` form; `pad_footprint`'s `i32` coordinate arithmetic is range-guarded | |
| H-18 | ★ No `unwrap`/`expect`/panic on untrusted paths; typed errors | Completed | no `unwrap`/`expect` in library code; a dispatcher handed geometry that does not fit routes to the scalar twin, whose slice indexing panics on a malformed **call** (documented contract, not reachable from the decoder: the decoder fuzz campaign drives every kernel through real streams with 0 panics) | |
| H-19 | Input validation — external bytes treated as hostile | Completed | every dispatcher validates slice lengths, strides, sizes, offsets and directions before any raw-pointer access; intra kernels additionally require power-of-two block sizes and a reference footprint whose low end stays in `refb` (angle in `-32..=32`); SAO edge directions must be unit steps | |
| H-20 | ★ Secrets zeroized; never logged | N/A | no key material, credentials or personal data | |
| H-21 | Concurrency discipline | Completed | no threads, no `static mut`, no `unsafe impl Send/Sync`; global state is relaxed atomics (ISA cache, census counters) and `OnceLock` switches | |

### Phase 4 — Static analysis

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-22 | Static analysis beyond the default linter runs on every PR | Completed | `tools/hardening/pattern_rules.py` per PR: R1 (SAFETY on every block), R2 (`# Safety` on every `unsafe fn`), R4 (no `transmute`/`static mut`/leaks), R5 (reasoned `#[allow]`), R6 (no unchecked footprint arithmetic) — clean | |

### Phase 5 — Dynamic analysis

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-23 | ★ Tests pass under Miri | Completed | `cargo +nightly miri test -p rusty_h265-accel --lib`, one process per test (Windows, nightly-2026-11-10, 2026-12-04): **SIMD path 31 passed** (Miri reports no AVX2/SSE4.1, so the SSE2 kernels and their raw-pointer loads/stores run under the interpreter), **scalar path (`--no-default-features`) 30 passed**; in both, 1 ignored (a timing bench) and `interp_chroma2_matches_two_calls` exceeded 20 min under the interpreter (now `cfg_attr(miri, ignore)`; `interp_chroma_matches_scalar` covers the same kernels). Weekly Miri job in `hardening.yml` | |
| H-24 | Critical paths pass the sanitizers (ASan/MSan/TSan) | Incomplete | ASan (Windows MSVC, nightly): `dispatch_soundness` sweep 400,000 per CI run on Linux (it found the angular low-end read; clean since the fix) + 60,000 locally on Windows adversarial calls + `footprint_exact` clean; decoder fuzz campaign is ASan-instrumented (found the FIR-tail over-read); CI runs the suites under ASan per PR. TSan not applicable (no threads); MSan not run | |
| H-25 | `cargo careful test` green | Incomplete | `cargo careful` not run in this pass | |

### Phase 6 — Fuzzing and properties

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-26 | ★ Fuzz target per public parser, decoder, or message handler | Completed | the crate parses nothing; its untrusted surface is the 27 safe dispatchers, all driven by `fuzz/fuzz_targets/accel_kernels.rs` (arbitrary geometry, panics allowed, memory errors not) — the harness is shared with `tests/dispatch_soundness.rs`, with 24 per-dispatcher seeds. The decoder targets reach every kernel through real streams | |
| H-27 | ★ Continuous fuzzing with no open crashes | Incomplete | the ASan soundness sweep (400,000 per CI run on Linux (it found the angular low-end read; clean since the fix) + 60,000 locally on Windows calls, 0 findings after the fix) stands in on Windows, where an ASan + libFuzzer build cannot unwind the panics this target allows; the coverage-guided `accel_kernels` target runs daily on Linux in `hardening.yml`. The kernels' one stream-reachable bug (FIR-tail over-read) was found by the decoder targets and is fixed with regression tests. **Waiver ACCEPTED** (Tim Almond, 2026-12-05) (decoder plan, H-27) | waiver accepted to 2027-01-04 |
| H-28 | Property tests cover the documented invariants | Completed | every kernel's documented invariant "bit-identical to the scalar twin" has a `*_matches_scalar` property test (32 lib tests); soundness for any arguments: `tests/dispatch_soundness.rs`; footprint exactness: `tests/footprint_exact.rs` | |
| H-29 | Mutation and/or differential testing on critical modules | Completed | differential in every `cargo test`: each SIMD kernel against its scalar twin, `assert_eq!` (bit-exact, x86-64 SSE2/SSE4.1/AVX2 rungs via `RH265_ISA`, aarch64 NEON in CI); end-to-end 147/147 conformance with the kernels on | |

### Phase 7 — Formal verification

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-30 | Proof of panic-freedom / UB-freedom per `unsafe` module | Incomplete | no Kani harnesses; the footprint helpers (`span`, `fits`, `edge_in_bounds`) are the natural first proof targets | |

### Phase 8 — Build and binary

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-31 | ★ Binary hardening applied and verified | N/A | library crate — ships no binary | |
| H-32 | Build is reproducible or fully auditable | N/A | `bin` tier — library ships source only | |

### Phase 9 — Runtime privilege

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-33 | Least privilege documented and tested | N/A | `bin` tier — a library has no process to sandbox | |

### Phase 10 — Cryptography

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-34 | Vetted crypto only; no bespoke primitives | N/A | no cryptography | |
| H-35 | Side-channel discipline (constant-time, no secret branches) | N/A | no secrets processed | |
| H-36 | Post-quantum migration plan for long-lived keys | N/A | no keys | |

### Phase 11 — CI/CD, release, and operations

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-37 | CI runs the hardening gate on every PR | Completed | `.github/workflows/hardening.yml` on every PR and push to main: fmt, clippy pedantic `-D warnings` (all / no default features), pattern rules, README-table `--check`, audit + deny + vet + CycloneDX SBOM, ELF/PE hardening read-back, ASan test suites (incl. the 400k-case soundness sweep), fuzz seed replay; daily 10-minute fuzz session per target + advisory scan, weekly Miri. Actions pinned by commit SHA in every workflow, read-only tokens (`ci.yml` now too). First green run: [47478518367](https://github.com/Remade-With-Rust/rusty_h265/actions/runs/47478518367) | |
| H-38 | Releases signed, attested, and changelogged for security | Incomplete | `CHANGELOG.md` 1.0.0 lists both security fixes first; tags unsigned, no attestation | |
| H-39 | ★ `SECURITY.md` with a coordinated disclosure process | Completed | repo-root `SECURITY.md` names this crate in scope ("any out-of-bounds access reachable from a safe `pub fn`, with any arguments"); linked from the README | |
| H-40 | Advisory monitoring and scheduled re-audit | Completed | owner: Tim Almond; quarterly re-audit (next 2027-03-04); daily `cargo audit` in `hardening.yml` | |
| H-41 | ★ Residual risks listed and accepted; waivers time-bounded | Completed | register below with owner and review date; **accepted by Tim Almond on 2026-12-05** | |

### Phase 12 — Compliance controls

Only in play when a framework is declared in scope above. With none in scope, every row is
`N/A` — reason: "no compliance framework in scope". Mapping: the skill's `COMPLIANCE.md`.

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| C-01 | Data inventory — personal/health/card data touched | N/A | no compliance framework in scope | |
| C-02 | Data-flow map including third-party egress | N/A | no compliance framework in scope | |
| C-03 | Encryption in transit for all egress | N/A | no compliance framework in scope | |
| C-04 | Encryption at rest for stored sensitive data | N/A | no compliance framework in scope | |
| C-05 | Key management — generation, storage, rotation, destruction | N/A | no compliance framework in scope | |
| C-06 | Retention limits and honoured deletion | N/A | no compliance framework in scope | |
| C-07 | Audit logging of security-relevant events | N/A | no compliance framework in scope | |
| C-08 | Log hygiene — no PII, secrets, or card data in logs | N/A | no compliance framework in scope | |
| C-09 | Least-privilege access to sensitive data | N/A | no compliance framework in scope | |
| C-10 | Subprocessor and third-party inventory | N/A | no compliance framework in scope | |
| C-11 | Incident response and breach notification path | N/A | no compliance framework in scope | |
| C-12 | Change management — reviewed, approved, traceable | N/A | no compliance framework in scope | |
| C-13 | Availability commitments and their evidence | N/A | no compliance framework in scope | |
| C-14 | Machine-readable SBOM + provenance for regulators | N/A | no compliance framework in scope | |

---

## Scheduled work

Proposed order; Owner and Target are the project lead's to fill.

| # | Gates | Work | Owner | Target | Notes |
|---|---|---|---|---|---|
| 1 | H-41 | Review and accept (or amend) the register and the proposed waivers | | | done 2026-12-05 |
| 2 | H-12, H-27 | Retire the shared waivers (SBOM on the 1.0.0 release; 30 days of daily fuzzing) | | | automatic |
| 3 | H-30 | Kani harnesses for `span` / `fits` / `edge_in_bounds` and one kernel footprint | | | not v1.0-blocking |
| 4 | H-24 / H-25 | MSan on Linux; `cargo careful` in CI | | | not v1.0-blocking |

---

## Residual risk register

Every open risk carries an owner, an acceptance, and a review date (H-41).
**All acceptances below were granted by Tim Almond on 2026-12-05.**

| ID | Risk | Likelihood | Impact | Mitigation status | Accepted by | Review date |
|---|---|---|---|---|---|---|
| R-001 | A kernel reads or writes outside the footprint its contract names, on geometry the decoder can produce (the class of the FIR-tail over-read) | Low | High | ASan fuzzing through the decoder, `footprint_exact`, scalar oracles; one instance found and fixed this pass; no formal proof (H-30) | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |
| R-002 | A dispatcher accepts geometry its kernel cannot handle (the class of the wrapping-stride hole) | Very low | High | overflow-checked proofs everywhere, rule R6, ASan soundness sweep, daily coverage-guided `accel_kernels` on Linux | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |
| R-003 | A direct caller passes malformed geometry and the scalar twin panics (DoS of that caller) | Low | Low | documented contract; never reached from the decoder | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |

---

## Waivers

Time-bounded only. An expired waiver is an `Incomplete` gate, not a `Completed` one.
The waivers for H-12 and H-27 are shared with the decoder and written out in
full in [its plan file](../../../rusty_h265/docs/plans/use-protection-please.md#waivers).
**All were accepted by Tim Almond on 2026-12-05.**

| Gate | Reason | Granted by | Expires |
|---|---|---|---|
| H-12 | no release yet carries the SBOM the new release step attaches | Accepted — Tim Almond, 2026-12-05 | 2026-12-31 |
| H-27 | 30 days of continuous fuzzing cannot exist on day one | Accepted — Tim Almond, 2026-12-05 | 2027-01-04 |

---

## Audit log

Append one line per pass; never rewrite history. The trend is the point.

| Date | Depth | Auditor | Completed / Scheduled / Incomplete | ★ met | Note |
|---|---|---|---|---|---|
| 2026-12-04 | deep | Claude | see README block | 11 of 15; H-05, H-12, H-27 under PROPOSED waivers; H-41 awaiting acceptance | first pass, for 1.0.0: found + fixed the wrapping footprint proofs (heap corruption from safe code), the angular low-end footprint (read before `refb`) and the FIR-tail over-read; SAFETY comments on all 655 blocks; UNSAFE.md; soundness sweep + fuzz target |
| 2026-12-05 | targeted (H-05) | Claude | see README block | 12 of 15; H-12, H-27 under PROPOSED waivers; H-41 awaiting acceptance | H-05 closed on cost with the decoder; kernel overflow branches 7,845 -> 2,006 (`crate::at`, precomputed MC rounding, hoisted transform row stride, deblocking decision sums); fixed the angular reference index truncating `off` through `i32` (out-of-slice pointer from a safe call for `off > i32::MAX`); H-05 waiver withdrawn |
| 2026-12-05 | targeted (H-41) | Claude | see README block | H-41 Completed; H-12, H-27 under ACCEPTED waivers | Tim Almond accepted the residual-risk register and the H-12 / H-27 waivers for 1.0.0 |
