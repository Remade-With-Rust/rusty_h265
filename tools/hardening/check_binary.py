#!/usr/bin/env python3
"""Read the hardening properties back out of a built binary (H-31).

    python tools/hardening/check_binary.py target/release/rusty_h265[.exe]

ELF (Linux): PIE (ET_DYN with an interpreter), full RELRO (PT_GNU_RELRO plus
BIND_NOW), and a non-executable stack (PT_GNU_STACK without PF_X).
PE (Windows): DYNAMICBASE (ASLR), HIGH_ENTROPY_VA and NX_COMPAT (DEP) in the
optional header's DllCharacteristics.

Exits 1 and names every missing property. Stdlib only: the point is to check
the bytes the linker wrote, not to trust the flags we asked it for.
"""

import struct
import sys
from pathlib import Path


def check_elf(b: bytes) -> list[str]:
    bad = []
    if b[4] != 2 or b[5] != 1:
        return ["only 64-bit little-endian ELF is checked"]
    e_type = struct.unpack_from("<H", b, 16)[0]
    e_phoff = struct.unpack_from("<Q", b, 32)[0]
    e_phentsize, e_phnum = struct.unpack_from("<HH", b, 54)
    phdrs = []
    for i in range(e_phnum):
        off = e_phoff + i * e_phentsize
        p_type, p_flags = struct.unpack_from("<II", b, off)
        p_offset, _vaddr, _paddr, p_filesz = struct.unpack_from("<QQQQ", b, off + 8)
        phdrs.append((p_type, p_flags, p_offset, p_filesz))
    types = {p[0] for p in phdrs}
    PT_DYNAMIC, PT_INTERP, PT_GNU_STACK, PT_GNU_RELRO = 2, 3, 0x6474E551, 0x6474E552
    if not (e_type == 3 and PT_INTERP in types):
        bad.append("not PIE (want ET_DYN with PT_INTERP)")
    if PT_GNU_RELRO not in types:
        bad.append("no PT_GNU_RELRO (no RELRO)")
    stack = [p for p in phdrs if p[0] == PT_GNU_STACK]
    if not stack or stack[0][1] & 1:
        bad.append("stack is executable (PT_GNU_STACK missing or PF_X set)")
    # BIND_NOW: DT_FLAGS & DF_BIND_NOW, or DT_FLAGS_1 & DF_1_NOW.
    now = False
    for p_type, _f, off, size in phdrs:
        if p_type != PT_DYNAMIC:
            continue
        for k in range(off, off + size, 16):
            tag, val = struct.unpack_from("<qQ", b, k)
            if tag == 0:
                break
            if (tag == 30 and val & 0x8) or (tag == 0x6FFFFFFB and val & 0x1):
                now = True
    if not now:
        bad.append("no BIND_NOW (partial RELRO only)")
    return bad


def check_pe(b: bytes) -> list[str]:
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    if b[pe:pe + 4] != b"PE\0\0":
        return ["not a PE image"]
    opt = pe + 24
    magic = struct.unpack_from("<H", b, opt)[0]
    if magic != 0x20B:
        return ["only PE32+ is checked"]
    chars = struct.unpack_from("<H", b, opt + 70)[0]
    bad = []
    for bit, name in ((0x40, "DYNAMICBASE (ASLR)"), (0x20, "HIGH_ENTROPY_VA"), (0x100, "NX_COMPAT (DEP)")):
        if not chars & bit:
            bad.append(f"missing {name}")
    print(f"DllCharacteristics = {chars:#06x}")
    return bad


def main() -> int:
    path = Path(sys.argv[1])
    b = path.read_bytes()
    if b[:4] == b"\x7fELF":
        kind, bad = "ELF", check_elf(b)
    elif b[:2] == b"MZ":
        kind, bad = "PE", check_pe(b)
    else:
        print(f"{path}: unknown format")
        return 1
    if bad:
        for x in bad:
            print(f"{path} ({kind}): {x}")
        return 1
    print(f"{path} ({kind}): hardening OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
