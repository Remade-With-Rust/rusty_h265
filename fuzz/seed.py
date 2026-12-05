#!/usr/bin/env python3
"""Build the seed corpora for the fuzz targets.

    python fuzz/seed.py [--vectors DIR] [--max-bytes N]

Sources: the tracked x265 fixtures in crates/rusty_h265/tests/fixtures, plus the
first N bytes (default 12 KiB) of every JCT-VC conformance stream when the
corpus is present (hevc-vectors/, or $HEVC_VECTORS, or --vectors). Stdlib only.

Writes fuzz/corpus/<target>/seed-*. The corpus directories are untracked:
libFuzzer grows them, and CI regenerates the seeds from the fixtures.
"""

from __future__ import annotations

import argparse
import hashlib
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "crates" / "rusty_h265" / "tests" / "fixtures"


def split_annexb(data: bytes) -> list[bytes]:
    """NAL units (header + escaped payload), start codes stripped."""
    out, i, start = [], 0, None
    n = len(data)
    while i + 2 < n:
        if data[i] == 0 and data[i + 1] == 0 and data[i + 2] == 1:
            if start is not None:
                out.append(data[start:i].rstrip(b"\x00"))
            i += 3
            start = i
        else:
            i += 1
    if start is not None:
        out.append(data[start:].rstrip(b"\x00"))
    return [x for x in out if len(x) >= 2]


def nal_type(nal: bytes) -> int:
    return (nal[0] >> 1) & 0x3F


def write(target: str, payload: bytes) -> None:
    d = ROOT / "fuzz" / "corpus" / target
    d.mkdir(parents=True, exist_ok=True)
    name = "seed-" + hashlib.sha1(payload).hexdigest()[:16]
    (d / name).write_bytes(payload)


def streams(vectors: Path | None, max_bytes: int) -> list[bytes]:
    out = [p.read_bytes() for p in sorted(FIXTURES.glob("*.hevc"))]
    if vectors and vectors.is_dir():
        for p in sorted(vectors.glob("*.bit")):
            with p.open("rb") as f:
                out.append(f.read(max_bytes))
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--vectors", type=Path, default=None)
    ap.add_argument("--max-bytes", type=int, default=12 * 1024)
    args = ap.parse_args()
    vectors = args.vectors or Path(os.environ.get("HEVC_VECTORS", ROOT / "hevc-vectors"))

    count = 0
    for s in streams(vectors, args.max_bytes):
        nals = split_annexb(s)
        # decode_annexb: option byte + stream, both SEI settings.
        write("decode_annexb", b"\x00" + s)
        write("decode_annexb", b"\x01" + s)
        # decode_nal: [len_hi, len_lo, nal] records.
        rec = b"".join(len(n).to_bytes(2, "big") + n for n in nals if len(n) < 65536)
        write("decode_nal", rec)
        # parse_params: selector + escaped payload (header stripped).
        sps = pps = None
        for n in nals:
            t = nal_type(n)
            if t == 32:
                write("parse_params", b"\x00" + n[2:])
            elif t == 33:
                write("parse_params", b"\x01" + n[2:])
                sps = sps or n[2:]
            elif t == 34:
                write("parse_params", b"\x02" + n[2:])
                pps = pps or n[2:]
            elif t in (39, 40):
                write("parse_params", b"\x03" + n[2:])
                write("parse_params", b"\xc3" + n[2:])
            elif t < 32 and sps and pps:
                write("parse_params", b"\x04" + sps + b"\xa5" + pps + b"\xa5" + n[:64])
        count += 1
    # accel_kernels: one seed per dispatcher selector, plain geometry.
    for sel in range(24):
        write("accel_kernels", bytes([sel]) + bytes([0x40, 0x00] * 3) + bytes(range(3, 64)))
    print(f"seeded from {count} streams into {ROOT / 'fuzz' / 'corpus'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
