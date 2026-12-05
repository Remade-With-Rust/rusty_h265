# rusty_h265 — hardening audit

**Standard**: Remade-With-Rust recursive hardening process — see the skill's `STANDARD.md`
**Registry**: 41 H-gates / phases 0–11 + 14 C-gates / phase 12 (`use-protection-please` v1)
**Unit**: `crates/rusty_h265` — library crate (HEVC / H.265 decoder) plus the bundled `rusty_h265` conformance-harness binary, published on crates.io
**Tier**: critical-path — it decodes untrusted bitstreams (any media a host is handed)
**Mirrors**: the repository landing page `README.md` (relative link) and https://crates.io/crates/rusty_h265 (renders `crates/rusty_h265/README.md` on publish; absolute link) — every one of these carries the generated block and **must be
re-rendered in the same pass as this file**; a stale mirror reports a posture the unit no
longer has (SKILL.md §3.1). Render all faces with `python tools/hardening/render_tables.py`.
**Compliance**: none — a pure in-memory decoder: no persistence, no network, no personal-data handling of its own (scope triage: the skill's `COMPLIANCE.md` §1)
**Architect**: Tim Almond — accountable for this unit's security design; rendered
at the foot of the block in every README and mirror
**Audit depth**: deep
**Audited**: 2026-12-04 by Claude (for Tim Almond) · **Next review**: 2027-03-04

> Source of truth for this unit's hardening status. The README's status table is
> **generated from this file** — edit here, then run:
> `python tools/hardening/render_tables.py` (or `python <skills>/use-protection-please/scripts/render_readme_table.py --plan docs/plans/use-protection-please.md --readme README.md`)

**Status tokens**: `Completed` (evidenced pass) · `Scheduled` (owner + date in Target) ·
`Incomplete` (not done, or not evidenced) · `N/A` (out of tier — reason required in
Evidence; excluded from the totals).

---

## Threat sketch

*Assets* — memory safety and availability of the host process; integrity of the decoded pictures
*Adversaries* — a malicious bitstream supplier (controls every byte); a careless or malicious direct caller of the kernel crate; a compromised dependency (none at runtime)
*Highest-value attack path* — a crafted stream driving a SIMD kernel out of bounds (memory corruption / disclosure); next, a crafted stream that panics, hangs or exhausts memory (DoS)
*Full model* — [`docs/threat-model.md`](../../../../docs/threat-model.md)

---

## Checklist

`★` = v1.0.0-blocking. Full probe and pass criteria per gate: the skill's `CHECKLIST.md`.

### Phase 0 — Threat modeling

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-01 | ★ Threat model documented and linked from README | Completed | `docs/threat-model.md`: assets, 3 adversaries, entry-point table, STRIDE pass, highest-value path; linked from the README "Security" section (landing page and crate README) | |
| H-02 | Threat model revisited after last major change | Completed | model dated 2026-12-04 = date of the last `src/` change (this pass: `max_luma_samples`, kernel fixes); re-review triggers + 2027-03-04 deadline written in the model | |

### Phase 1 — Toolchain

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-03 | Toolchain pinned (`rust-toolchain.toml`) | Completed | repo-root `rust-toolchain.toml`: `channel = "1.100.0"`, components rustfmt + clippy, profile minimal; CI jobs pin the same version (MSRV stays `rust-version = 1.85`) | |
| H-04 | Committed `.cargo/config.toml` hardening defaults | Completed | `.cargo/config.toml`: Linux x86-64/aarch64 force frame pointers + `-z relro -z now` + `-z noexecstack`; Windows MSVC linker defaults (ASLR, high-entropy VA, DEP) read back from the built PE by `tools/hardening/check_binary.py`: `DllCharacteristics = 0x8160` (DYNAMICBASE, HIGH_ENTROPY_VA, NX_COMPAT) on `rusty_h265.exe` (2026-12-04); the ELF read-back runs in CI (`binary-hardening`) | |
| H-05 | ★ Release profile hardened (overflow-checks, LTO, panic policy) | Completed | `[profile.release]`: **`overflow-checks = true`**, `codegen-units = 1`, `panic = "abort"` (the bundled binary's explicit panic strategy), `opt-level = 3`; no LTO (two crates, `codegen-units = 1` already gives whole-crate optimisation; consumers choose their own profile). **Closed on cost, not waived (2026-12-05).** Turning the checks on cost **+9.4% CPU time** (median paired ratio 1.0939 over 20 rotating-ABBA rounds of the 8 largest JCT-VC streams, slower in 20/20, z = 4.47; null arm -0.09%, 8/20), re-measured in the final session as +9.23% (20/20, z = 4.47) over those 8 plus three x265-encoded real-content streams (Xiph `720p50_shields_ter`: 8-bit, 10-bit, all-intra). The cost was located -- per-crate split (decoder about 5%, kernels about 4%), a stage profile, and the overflow-branch census of the emitted assembly (`panic_const_*_overflow` targets resolved to their source line) -- and removed site by site: the CABAC engine (register invariants R/L/N/C in `cabac.rs`), kernel pointer offsets (`accel::at`, bounded by the dispatcher's checked `span`), the transform's per-coefficient offsets, coefficient dequantisation and `coeff_abs_level_remaining`, the `PicState`/`Plane` index helpers, intra reference gather and projection, MC geometry, merge/AMVP neighbours, deblocking decisions and constants. Each site is proved in range by a comment plus a `debug_assert!` (fuzzing and the conformance gate run with debug assertions on) or by its operand types; intended modular arithmetic (the spec's MV wrap, sign-hiding parity) uses `wrapping_*` as such; nothing is wrapped blind, and unproved arithmetic keeps its check. Overflow branches in the emitted code: 10,444 -> 3,020 (decoder 2,599 -> 1,014; kernels 7,845 -> 2,006, 1,582 of them in the MC filters' unrolled scalar remainder loops, which only 2-wide chroma blocks reach). Result: the checked release measures **-0.36%** against the unchecked 1.0.0 baseline (median paired ratio 0.9964, slower in 7/20 rounds, z = -1.34; per stream -0.54%, 85/217), inside the null arm (a byte-identical copy of the baseline: +0.15%, 12/19, z = 1.15); the unchecked build of the same tree is not slower (+0.17%, 13/20, z = 1.34; per stream 0.00%, 106/214). Method: five arms rotated per stream and per round, each run pinned to one P-core at High priority, timed by the decoder's own `decode_ms`, 20 rounds x 11 streams (2,260 frames and 960 SEI MD5s per arm per round), allocator guard (`alloc=rusty`), exit/error/SEI/frame-count parity checked on every arm. Residual on all-intra real content: +1.5% per stream in that run and +0.85% against a +0.71% null in a focused 30-round run, i.e. within that stream's null noise. The checked build decodes 147/147 conformance streams bit-exact with 6183/6183 SEI picture hashes, with overflow checks AND debug assertions on. The pass found and fixed one latent overflow the checks would have turned into an abort (`coeff_abs_level_remaining` in `u32`, regression tests) | |
| H-06 | Security toolchain available to CI and developers | Completed | `.github/workflows/hardening.yml` installs cargo-audit 0.22.2, cargo-deny 0.19.9, cargo-vet 0.10.2, cargo-cyclonedx 0.5.9, cargo-fuzz 0.13.2 via `taiki-e/install-action` (SHA-pinned); same versions used locally for this audit | |

### Phase 2 — Supply chain

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-07 | ★ `Cargo.lock` committed | Completed | `Cargo.lock` now tracked (was `.gitignore`d): 17 packages — the two crates + the optional `rusty_alloc-api` closure (`bench-alloc`). Manifest requirements are caret ranges (`rusty_alloc-api = "2.6.0"`, `rusty_h265-accel = "1.0.0"`), no `=` pins | |
| H-08 | ★ `deny.toml` policy present and enforced | Completed | `deny.toml`: advisories (yanked = deny), licenses (Apache-2.0, MIT only), bans (`wildcards = "deny"`), sources (unknown registry/git = deny, `allow-git = []`), graph = all features. `cargo deny check` → advisories ok, bans ok, licenses ok, sources ok (2026-12-04); per-PR in `hardening.yml` | |
| H-09 | ★ Vulnerability scan clean (`cargo audit`) | Completed | `cargo audit --deny warnings` over the 17-crate lock → exit 0, no advisories (RustSec DB of 2026-12-04, 1,617 advisories); per-PR + daily in `hardening.yml` | |
| H-10 | ★ `cargo vet` coverage complete | Completed | `supply-chain/`: `cargo vet --locked` → **15 fully audited, 0 exempted** (2026-12-04). Imports: google, mozilla, bytecode-alliance, zcash. Trust entries carried over from the rusty_mp3 store (owner decisions): kennykerr (windows-*), rust-lang libc, portable-atomic's GitHub trusted-publishing workflow, first-party Ttimmahlax (rusty_alloc*). Zero third-party runtime deps — the closure is the optional `bench-alloc` allocator | |
| H-11 | Unsafe inventory measured and trending down (geiger) | Completed | `#![forbid(unsafe_code)]`; `cargo geiger --all-features` (2026-12-04): this crate 0 unsafe; its one unsafe dependency is `rusty_h265-accel` at 86/86 functions, 6494/6494 expressions, 0 impls (baseline archived in `crates/rusty_h265-accel/UNSAFE.md` + its plan file) | |
| H-12 | ★ SBOM generated and published with releases | Incomplete | CycloneDX 1.5 SBOM generated per PR (`hardening.yml` → `sbom` artifact; verified locally: 6 components for `rusty_h265` with all features, 0 for the accel crate) and attached to every GitHub release by a new step in `release-plz.yml` (runs when `releases_created`). The latest release (0.8.0) predates the step, so no published release carries one yet. **Waiver ACCEPTED** (Tim Almond, 2026-12-05) until the 1.0.0 release attaches it | waiver accepted to 2026-12-31 |
| H-13 | Git deps pinned; no unknown registries or sources | Completed | no git dependencies (lock: 17 registry/path entries, 0 git); `[sources]` denies unknown registry and git; `cargo deny check sources` → ok | |
| H-14 | Dependency freshness reviewed, human-in-the-loop updates | Completed | `.github/dependabot.yml`: weekly cargo + github-actions, monthly for `fuzz/`; merged by a human after CI. Triage 2026-12-04: zero runtime deps; the optional `rusty_alloc-api` is at the current 2.x line; actions bumped to the SHAs the mp3 hardening workflow pins | |

### Phase 3 — Code level

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-15 | ★ Workspace lint policy set and clean | Completed | `[workspace.lints]` in `Cargo.toml`: clippy pedantic + nursery at warn with a reasoned allow-list (integer casts in spec arithmetic, SIMD pointer casts, spec notation, transcribed tables, API-shape lints) + `unsafe_op_in_unsafe_fn = "deny"`; mechanical fixes applied (use_self, doc_markdown, …), the rest fixed or justified at the site. `cargo clippy --workspace --all-targets -- -D warnings` clean under `--all-features`, default and `--no-default-features` (2026-12-04); per-PR in `hardening.yml`. 147/147 still bit-exact | |
| H-16 | ★ `unsafe` isolated, SAFETY-commented, inventoried | Completed | the crate is `#![forbid(unsafe_code)]` (pattern rule R7 keeps it so); all `unsafe` lives in `rusty_h265-accel`, inventoried in its `UNSAFE.md` | |
| H-17 | Arithmetic safety explicit | Incomplete | untrusted lengths range-checked where read (`read_ue_max` against the §7.4 limits; SPS size ≤ 16888, CTB 16–64; `max_luma_samples`); kernel footprints overflow-checked; fuzzing with overflow checks on: 0 overflow panics. But the cast lints are allowed crate-wide, not re-enabled in the parsing modules as the standard asks | |
| H-18 | ★ No `unwrap`/`expect`/panic on untrusted paths; typed errors | Completed | typed `Error` (`InvalidData` / `Unsupported` / control flow) on every public entry point; every `unwrap`/`expect` left in the parsing and decoding modules carries a `Cannot fail` justification (pattern rule R3, 9 sites: fixed-width `try_into`, cache-hit/just-built tables, resolved reference lists); the 3 index panics fuzzing found are fixed (typed `InvalidData`); fuzzing with ASan + overflow checks + debug assertions: Windows MSVC, ASan + overflow checks + debug assertions (Linux runs daily in CI): `decode_annexb` **106,989** execs (45 + 10 + 35 min, 7/6/9 workers), `decode_nal` **152,364** execs (same sessions), `parse_params` **4,697,158** execs (40 min, 7 workers); the final 35-minute decode session and the whole `parse_params` session ran on the fixed code with **0 crashes**; `accel_kernels` harness as the ASan soundness sweep (400,000 adversarial calls per CI run under ASan on Linux; 60,000 locally under ASan on Windows) — 0 panics; property P1 (600 mutated/random streams per run) 0 panics | |
| H-19 | Input validation — external bytes treated as hostile | Completed | every parameter-set field range-checked at parse (`read_ue_max`, Annex A / §7.4 limits; conformance window, CTB/TB size constraints, PCM limits); new `Decoder::max_luma_samples` (default level 6.2 `MaxLumaPs`) bounds per-picture allocation before any CTU is parsed; indexing is bounds-checked safe Rust; no deserialization | |
| H-20 | ★ Secrets zeroized; never logged | N/A | the crate handles no key material, credentials or personal data (threat model: no confidentiality asset) | |
| H-21 | Concurrency discipline | Completed | no threads, no `static mut`, no manual `Send`/`Sync`; process-global state is relaxed atomic census counters and `OnceLock` caches | |

### Phase 4 — Static analysis

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-22 | Static analysis beyond the default linter runs on every PR | Completed | `tools/hardening/pattern_rules.py` in `hardening.yml` on every PR: R1 SAFETY comment on every `unsafe` block, R2 `# Safety` on every `unsafe fn`, R3 justified `unwrap`/`expect` on input paths, R4 no `static mut`/`Box::leak`/`mem::forget`/`transmute`, R5 reasoned `#[allow]`, R6 no unchecked footprint arithmetic in kernel bounds proofs, R7 decoder stays `forbid(unsafe_code)`. Clean | |

### Phase 5 — Dynamic analysis

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-23 | ★ Tests pass under Miri | Completed | `cargo +nightly miri test -p rusty_h265 --no-default-features --lib`, one process per test (Windows, nightly-2026-11-10, 2026-12-04): **43 passed**, 2 ignored under Miri (`silent_zero_guards` reads the source tree; Miri isolation blocks filesystem access); the randomized CABAC test runs a reduced count under Miri. The integration tests read fixture files and are not run under isolation. The kernel crate's own Miri pass covers the SSE2 kernels (31 passed). Weekly Miri job in `hardening.yml` | |
| H-24 | Critical paths pass the sanitizers (ASan/MSan/TSan) | Incomplete | ASan: every fuzz campaign is ASan-instrumented (Windows MSVC, ASan + overflow checks + debug assertions (Linux runs daily in CI): `decode_annexb` **106,989** execs (45 + 10 + 35 min, 7/6/9 workers), `decode_nal` **152,364** execs (same sessions), `parse_params` **4,697,158** execs (40 min, 7 workers); the final 35-minute decode session and the whole `parse_params` session ran on the fixed code with **0 crashes**; `accel_kernels` harness as the ASan soundness sweep (400,000 adversarial calls per CI run under ASan on Linux; 60,000 locally under ASan on Windows)); the workspace test suite runs under ASan per PR in `hardening.yml` (`sanitizers`). TSan not applicable (no threads). MSan not run (Linux-only; the WSL host was unavailable for this pass) | |
| H-25 | `cargo careful test` green | Incomplete | `cargo careful` not run in this pass (the Windows host's CPU went to the fuzz and Miri campaigns; WSL unavailable) | |

### Phase 6 — Fuzzing and properties

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-26 | ★ Fuzz target per public parser, decoder, or message handler | Completed | `fuzz/`: `decode_annexb` (`Decoder::push_annexb` + flush/drain, SEI and headers-only options), `decode_nal` (`push_nal` per unit, drained between units), `parse_params` (`NalHeader::parse`, `split_annex_b`, `unescape`/`escape_into` round trip, VPS/SPS/PPS, `TileLayout::new`, slice header, picture-hash SEI), plus `accel_kernels` for the kernel crate. Seeds: `fuzz/seed.py` (the 9 tracked fixtures + the first bytes of all 147 conformance streams) | |
| H-27 | ★ Continuous fuzzing with no open crashes | Incomplete | first campaign 2026-12-04 found **4 root causes, all fixed with regression tests**: (1) out-of-bounds read in the chroma FIR tail (ASan; `rusty_h265-accel`), (2) `lt_idx_sps` index panic, (3) index panic when an SPS/PPS is re-sent mid-picture, (4) CABAC offset overflow on a non-conforming start (overflow-checked build) — inputs in `tests/fuzz_regressions/`, synthetic reproducers `parameter_set_swapped_mid_picture_does_not_panic` and `cabac::tests::offset_at_or_above_range_is_survivable` (each verified to fail without its fix). Windows MSVC, ASan + overflow checks + debug assertions (Linux runs daily in CI): `decode_annexb` **106,989** execs (45 + 10 + 35 min, 7/6/9 workers), `decode_nal` **152,364** execs (same sessions), `parse_params` **4,697,158** execs (40 min, 7 workers); the final 35-minute decode session and the whole `parse_params` session ran on the fixed code with **0 crashes**; `accel_kernels` harness as the ASan soundness sweep (400,000 adversarial calls per CI run under ASan on Linux; 60,000 locally under ASan on Windows); daily 10-minute sessions per target in `hardening.yml` carry the corpus between runs. 30 days cannot exist on day one: **waiver ACCEPTED** (Tim Almond, 2026-12-05) (see Waivers) | waiver accepted to 2027-01-04 |
| H-28 | Property tests cover the documented invariants | Completed | `tests/properties.rs` (dependency-free, seeded): P1 decoder never panics on any bytes (600 mutated/random streams), P2 emulation prevention round-trips, P3 `push_annexb` == `push_nal` per unit, P4 chunking invariance, P5 `max_luma_samples` exact; plus the kernel crate's soundness sweep and `*_matches_scalar` oracles | |
| H-29 | Mutation and/or differential testing on critical modules | Incomplete | differential vs the reference decoder: 147/147 JCT-VC HEVC_v1 streams bit-exact against the published HM md5s, 6183/6183 SEI picture hashes (2026-12-04, local); CI cannot fetch the 381 MB corpus, so the differential is not yet in CI; no mutation score | |

### Phase 7 — Formal verification

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-30 | Proof of panic-freedom / UB-freedom per `unsafe` module | N/A | the crate is `#![forbid(unsafe_code)]`: it has no `unsafe` module (the kernel crate's row covers its own) | |

### Phase 8 — Build and binary

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-31 | ★ Binary hardening applied and verified | Completed | `tools/hardening/check_binary.py` on the built binary, CI job `binary-hardening` ([run](https://github.com/Remade-With-Rust/rusty_h265/actions/runs/47477842332)): ELF `hardening OK` — PIE, `PT_GNU_RELRO` + `BIND_NOW` (full RELRO), non-executable `PT_GNU_STACK` (flags from `.cargo/config.toml`); PE `DllCharacteristics 0x8160` — ASLR, high-entropy VA, DEP; both per PR | |
| H-32 | Build is reproducible or fully auditable | Incomplete | toolchain pinned and `Cargo.lock` committed, but the binary is not built with `cargo auditable` and no reproducible-build procedure is documented | |

### Phase 9 — Runtime privilege

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-33 | Least privilege documented and tested | Incomplete | the bundled binary is a conformance-harness CLI (reads one file, writes one file or stdout); it applies no sandbox or privilege drop. Documented as out of scope in `SECURITY.md`, but not sandboxed | |

### Phase 10 — Cryptography

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-34 | Vetted crypto only; no bespoke primitives | N/A | no cryptography: `md5.rs` is the H.265 decoded-picture-hash checksum (§D.3.19), an integrity check against encoder bugs, not a security primitive | |
| H-35 | Side-channel discipline (constant-time, no secret branches) | N/A | no secrets processed | |
| H-36 | Post-quantum migration plan for long-lived keys | N/A | no keys | |

### Phase 11 — CI/CD, release, and operations

| ID | Gate | Status | Evidence | Target |
|---|---|---|---|---|
| H-37 | CI runs the hardening gate on every PR | Completed | `.github/workflows/hardening.yml` on every PR and push to main: fmt, clippy pedantic `-D warnings` (all / no default features), pattern rules, README-table `--check`, audit + deny + vet + CycloneDX SBOM, ELF/PE hardening read-back, ASan test suites (incl. the 400k-case soundness sweep), fuzz seed replay; daily 10-minute fuzz session per target + advisory scan, weekly Miri. Actions pinned by commit SHA in every workflow, read-only tokens (`ci.yml` now too). First green run: [47478518367](https://github.com/Remade-With-Rust/rusty_h265/actions/runs/47478518367) | |
| H-38 | Releases signed, attested, and changelogged for security | Incomplete | `CHANGELOG.md` 1.0.0 lists security changes first; tags are created by release-plz and are not signed; no provenance attestation | |
| H-39 | ★ `SECURITY.md` with a coordinated disclosure process | Completed | repo-root `SECURITY.md`: private GitHub advisory channel, 5-business-day acknowledgement, 90-day default disclosure, GHSA + RustSec for confirmed issues, scope (decoder + kernels in scope); linked from the README | |
| H-40 | Advisory monitoring and scheduled re-audit | Completed | owner: Tim Almond; quarterly re-audit (next 2027-03-04, in the header); advisory monitoring = daily scheduled `cargo audit` + `cargo deny` in `hardening.yml`, plus Dependabot | |
| H-41 | ★ Residual risks listed and accepted; waivers time-bounded | Completed | register and waivers below, each with owner Tim Almond and a review/expiry date; **accepted by Tim Almond on 2026-12-05** | |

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

Remaining work, in proposed order. Owner and Target are left blank: committing to
them is the project lead's step, not the auditor's.

| # | Gates | Work | Owner | Target | Notes |
|---|---|---|---|---|---|
| 1 | H-41 | Review and accept (or amend) the risk register and the two proposed waivers | | | done 2026-12-05 |
| 2 | H-12 | Confirm the 1.0.0 GitHub releases carry the CycloneDX SBOMs; retire the waiver | | | automatic on release |
| 3 | H-27 | Daily CI fuzzing accrues 30 days; retire the waiver | | | automatic once clean |
| 4 | H-29 | Conformance differential in CI (cached corpus fetch) | | | not v1.0-blocking |
| 5 | H-17 | Re-enable the cast lints in the parsing modules (`bits`, `nal`, `ps`, `slice`, `sei`) | | | not v1.0-blocking |
| 6 | H-24 / H-25 | MSan run on Linux; `cargo careful` in CI | | | not v1.0-blocking |
| 7 | H-32 / H-33 / H-38 | `cargo auditable` builds, sandbox note for the CLI, signed tags | | | not v1.0-blocking |

---

## Residual risk register

Every open risk carries an owner, an acceptance, and a review date (H-41).
**All acceptances below were granted by Tim Almond on 2026-12-05.**

| ID | Risk | Likelihood | Impact | Mitigation status | Accepted by | Review date |
|---|---|---|---|---|---|---|
| R-001 | A panic, hang or over-allocation on a hostile stream not yet reached by fuzzing (DoS of the host) | Low | Medium | first campaign: 4 targets, ASan + overflow checks, 4 root causes found and fixed; daily CI fuzzing; `max_luma_samples` bounds allocation | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |
| R-002 | Arithmetic wrap in release builds (overflow checks off) yields wrong pictures rather than a panic | Low | Low | **closed 2026-12-05**: release builds run with overflow checks (H-05); an unproved overflow now aborts, which is the DoS class R-001 covers; every arithmetic site that was taken off the checked path carries its range proof and a `debug_assert!` that fuzzing exercises | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |
| R-003 | A SIMD kernel out-of-bounds access not yet found (see the accel plan's R-001) | Low | High | overflow-checked footprint proofs, ASan fuzzing, soundness sweep, scalar oracles; one over-read found and fixed this pass; no Kani proof | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |
| R-004 | The bundled CLI runs unsandboxed (H-33) | Low | Low | it reads one file chosen by the person running it; not a service | Accepted — Tim Almond, 2026-12-05 | 2027-03-04 |

---

## Waivers

Time-bounded only. An expired waiver is an `Incomplete` gate, not a `Completed` one.
**Both were accepted by Tim Almond on 2026-12-05.** (H-05's waiver was withdrawn on 2026-12-05: the gate is closed.)

| Gate | Reason | Granted by | Expires |
|---|---|---|---|
| H-12 | No release has been cut since the SBOM step was added to `release-plz.yml`; the 1.0.0 release is the first that will carry one. Compensating: the SBOM is generated and archived as a CI artifact on every PR. | Accepted — Tim Almond, 2026-12-05 | 2026-12-31 |
| H-27 | 30 days of continuous fuzzing cannot exist on day one. Daily scheduled fuzzing in `hardening.yml` accrues it; at proposal: Windows MSVC, ASan + overflow checks + debug assertions (Linux runs daily in CI): `decode_annexb` **106,989** execs (45 + 10 + 35 min, 7/6/9 workers), `decode_nal` **152,364** execs (same sessions), `parse_params` **4,697,158** execs (40 min, 7 workers); the final 35-minute decode session and the whole `parse_params` session ran on the fixed code with **0 crashes**; `accel_kernels` harness as the ASan soundness sweep (400,000 adversarial calls per CI run under ASan on Linux; 60,000 locally under ASan on Windows), 0 open crashers, all 4 past root causes fixed with regression tests. | Accepted — Tim Almond, 2026-12-05 | 2027-01-04 |

---

## Audit log

Append one line per pass; never rewrite history. The trend is the point.

| Date | Depth | Auditor | Completed / Scheduled / Incomplete | ★ met | Note |
|---|---|---|---|---|---|
| 2026-12-04 | deep | Claude | see README block | 12 of 16; H-05, H-12, H-27 under PROPOSED waivers; H-41 awaiting acceptance | first pass, for 1.0.0: threat model, SECURITY.md, deny/vet/lockfile, lint policy, fuzz targets + campaign (found + fixed 4 root causes: chroma FIR over-read, two index panics, CABAC offset overflow), `max_luma_samples`, property tests, hardening CI; three waivers PROPOSED |
| 2026-12-05 | targeted (H-05) | Claude | see README block | 13 of 16; H-12, H-27 under PROPOSED waivers; H-41 awaiting acceptance | H-05 closed on cost, not waived: `overflow-checks = true` in the release profile; checked build +9.4% -> -0.36% against the unchecked baseline (null +0.15%); overflow branches 10,444 -> 3,020; found + fixed a latent `u32` overflow in `coeff_abs_level_remaining` (would have aborted under checks) and, in the kernel crate, the angular `off as i32` truncation; H-05 waiver withdrawn |
| 2026-12-05 | targeted (H-41) | Claude | see README block | H-41 Completed; H-12, H-27 under ACCEPTED waivers | Tim Almond accepted the residual-risk register and the H-12 / H-27 waivers for 1.0.0 |
