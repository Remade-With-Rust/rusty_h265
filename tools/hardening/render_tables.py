#!/usr/bin/env python3
"""Render (or --check) every hardening status block in this repository.

    python tools/hardening/render_tables.py          # write
    python tools/hardening/render_tables.py --check  # exit 1 if any README is stale

One plan file per published crate, rendered into each of its faces:

  crates/rusty_h265/docs/plans/use-protection-please.md
      -> crates/rusty_h265/README.md   (the crates.io page: absolute link)
      -> README.md                     (the repository landing page)
  crates/rusty_h265-accel/docs/plans/use-protection-please.md
      -> crates/rusty_h265-accel/README.md (the crates.io page: absolute link)

The renderer itself is the vendored `use-protection-please` script
(`render_hardening_table.py`, stdlib only).
"""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RENDER = ROOT / "tools" / "hardening" / "render_hardening_table.py"
BLOB = "https://github.com/Remade-With-Rust/rusty_h265/blob/main/"

FACES = [
    ("crates/rusty_h265/docs/plans/use-protection-please.md", "crates/rusty_h265/README.md", True),
    ("crates/rusty_h265/docs/plans/use-protection-please.md", "README.md", False),
    ("crates/rusty_h265-accel/docs/plans/use-protection-please.md", "crates/rusty_h265-accel/README.md", True),
]


def main() -> int:
    check = "--check" in sys.argv[1:]
    rc = 0
    for plan, readme, absolute in FACES:
        cmd = [sys.executable, str(RENDER), "--plan", str(ROOT / plan), "--readme", str(ROOT / readme)]
        if absolute:
            cmd += ["--link", BLOB + plan]
        if check:
            cmd.append("--check")
        rc |= subprocess.call(cmd)
    return rc


if __name__ == "__main__":
    sys.exit(main())
