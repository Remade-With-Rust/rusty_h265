#!/usr/bin/env python3
"""Pattern rules for rusty_h265 beyond what clippy checks (use-protection-please H-22).

    python tools/hardening/pattern_rules.py

Each rule encodes a hardening invariant of these crates that clippy cannot see.
Exits 1 and lists every violation if any rule fails.

  R1  every `unsafe { ... }` block and `unsafe impl` has a `// SAFETY:` comment
      on its line or within the six lines above it (a dispatcher's one comment
      above a `match` covers the arms it guards).
  R2  every `unsafe fn` has a `# Safety` section in its doc comment.
  R3  in the decoder modules that parse untrusted bytes, every `.unwrap()` /
      `.expect(` outside test code carries a `Cannot fail` justification within
      the three lines above it.
  R4  no `static mut`, `Box::leak`, `mem::forget` or `transmute` in library code.
  R5  every inline `#[allow(...)]` in library code states a reason, in a
      comment on the same line or the line(s) directly above.
  R6  no unchecked footprint arithmetic in the kernel crate's bounds proofs: a
      `.len() >=` comparison against a raw `* (h - 1)`-style product is how the
      pre-1.0 wrapping-stride hole was written; proofs go through `crate::fits`
      / `crate::span` (overflow-checked).
  R7  the decoder crate stays `#![forbid(unsafe_code)]`.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
CRATES = [ROOT / "crates" / "rusty_h265", ROOT / "crates" / "rusty_h265-accel"]
PARSERS = {
    "rusty_h265/src/bits.rs", "rusty_h265/src/nal.rs", "rusty_h265/src/ps.rs",
    "rusty_h265/src/slice.rs", "rusty_h265/src/sei.rs", "rusty_h265/src/decoder.rs",
    "rusty_h265/src/cabac.rs", "rusty_h265/src/ctu.rs", "rusty_h265/src/ctu/inter.rs",
    "rusty_h265/src/ctu/residual.rs", "rusty_h265/src/filters.rs",
}
violations = []


def preceding(lines, i, limit=12):
    """Comment / attribute lines directly above index i (nearest first)."""
    out = []
    j = i - 1
    while j >= 0 and len(out) < limit:
        s = lines[j].strip()
        if s.startswith("//") or s.startswith("#[") or s.startswith("#!["):
            out.append(s)
            j -= 1
            continue
        break
    return out


for crate in CRATES:
    for path in sorted(crate.glob("src/**/*.rs")):
        rel = path.relative_to(crate.parent).as_posix()
        lines = path.read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")
        in_test = False
        for i, line in enumerate(lines):
            n = i + 1
            s = line.strip()
            if s.startswith("#[cfg(test)]"):
                in_test = True
            if s.startswith("//"):
                continue
            above = preceding(lines, i)
            # R1
            if re.search(r"\bunsafe\s*\{", s) or s.startswith("unsafe impl"):
                window = "\n".join(lines[max(0, i - 6):i + 1])
                if "SAFETY:" not in window and not in_test:
                    violations.append(f"R1 {rel}:{n}: unsafe without a SAFETY comment: {s[:80]}")
            # R2
            if re.match(r"(pub(\([a-z]+\))?\s+)?unsafe fn\b", s) and not in_test:
                doc = []
                j = i - 1
                while j >= 0 and (lines[j].strip().startswith("///") or lines[j].strip().startswith("#[")):
                    doc.append(lines[j])
                    j -= 1
                if not any("# Safety" in d for d in doc):
                    violations.append(f"R2 {rel}:{n}: unsafe fn without a `# Safety` doc section")
            if in_test or "/src/bin/" in "/" + rel:
                continue
            # R3
            if rel in PARSERS and (".unwrap()" in s or ".expect(" in s):
                window = "\n".join(lines[max(0, i - 3):i + 1])
                if "Cannot fail" not in window:
                    violations.append(f"R3 {rel}:{n}: unwrap/expect on an input path without a `Cannot fail` justification")
            # R4
            for pat in ("static mut ", "Box::leak(", "mem::forget(", "transmute"):
                if pat in s:
                    violations.append(f"R4 {rel}:{n}: forbidden `{pat.strip('( ')}`")
            # R5
            if s.startswith("#[allow(") or s.startswith("#![allow("):
                if "//" not in line and not any(a.startswith("//") for a in above):
                    violations.append(f"R5 {rel}:{n}: #[allow] without a stated reason")
            # R6
            if rel.startswith("rusty_h265-accel/") and re.search(r"\.len\(\)\s*>=?\s*[^;]*\*\s*\([a-z_]+\s*[-+]", s):
                violations.append(f"R6 {rel}:{n}: unchecked footprint arithmetic (use crate::fits / crate::span)")

lib = (ROOT / "crates" / "rusty_h265" / "src" / "lib.rs").read_text(encoding="utf-8")
if "#![forbid(unsafe_code)]" not in lib:
    violations.append("R7 rusty_h265/src/lib.rs: `#![forbid(unsafe_code)]` is missing")

if violations:
    print("\n".join(violations))
    print(f"\n{len(violations)} pattern-rule violation(s)")
    sys.exit(1)
print("pattern rules R1-R7: clean")
