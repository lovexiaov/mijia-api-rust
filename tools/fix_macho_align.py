#!/usr/bin/env python3
"""Fix macOS 27 (ld-27106) mis-aligned Mach-O string pool.

Newer ld64 emits LC_SYMTAB.stroff with only 4-byte alignment, which the
macOS 27 dyld rejects at dlopen time with:

    mis-aligned LINKEDIT string pool, fileOffset=0x...

This tool inserts padding right before the string pool and bumps every
offset that points at or past it, so the pool starts 8-byte aligned.

Usage:
    python3 fix_macho_align.py <dylib> [--dry-run]

The binary is modified in place. Re-sign afterwards, e.g.:
    codesign --remove-signature <dylib> && python3 fix_macho_align.py <dylib> && codesign -f -s - <dylib>
"""

import struct
import sys

LC_SEGMENT_64 = 0x19
LC_SYMTAB = 0x2
LC_DYSYMTAB = 0xB
LC_CODE_SIGNATURE = 0x1D
LC_SEGMENT_SPLIT_INFO = 0x1E
LC_FUNCTION_STARTS = 0x1F
LC_DATA_IN_CODE = 0x29
LC_DYLIB_CODE_SIGN_DRS = 0x2B
LC_DYLD_INFO = 0x22
LC_DYLD_INFO_ONLY = 0x80000022
LC_DYLD_EXPORTS_TRIE = 0x80000033
LC_DYLD_CHAINED_FIXUPS = 0x80000034
LC_ENCRYPTION_INFO_64 = 0x2C

# linkedit_data_command: cmd, cmdsize, dataoff, datasize
LINKEDIT_DATA_CMDS = {
    LC_CODE_SIGNATURE,
    LC_SEGMENT_SPLIT_INFO,
    LC_FUNCTION_STARTS,
    LC_DATA_IN_CODE,
    LC_DYLIB_CODE_SIGN_DRS,
    LC_DYLD_EXPORTS_TRIE,
    LC_DYLD_CHAINED_FIXUPS,
}


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    path = argv[1]
    dry = "--dry-run" in argv

    data = bytearray(open(path, "rb").read())
    magic = struct.unpack_from("<I", data, 0)[0]
    if magic != 0xFEEDFACF:
        print(f"{path}: not a 64-bit little-endian Mach-O")
        return 1

    ncmds = struct.unpack_from("<I", data, 16)[0]
    off = 32
    symtab_off = None
    linkedit_off = None
    signature_size = 0
    targets = []  # (field_offset, kind)

    for _ in range(ncmds):
        cmd, cmdsize = struct.unpack_from("<II", data, off)
        if cmd == LC_SYMTAB:
            symtab_off = off
        elif cmd == LC_SEGMENT_64:
            name = bytes(data[off + 8:off + 24]).rstrip(b"\0")
            if name == b"__LINKEDIT":
                linkedit_off = off
        elif cmd in LINKEDIT_DATA_CMDS:
            if cmd == LC_CODE_SIGNATURE:
                signature_size = struct.unpack_from("<I", data, off + 12)[0]
            targets.append((off + 8, "linkedit_data"))
        elif cmd == LC_DYLD_INFO or cmd == LC_DYLD_INFO_ONLY:
            # rebase_off, bind_off, weak_bind_off, lazy_bind_off, export_off
            for i in range(5):
                targets.append((off + 8 + i * 8, "dyld_info"))
        elif cmd == LC_DYSYMTAB:
            # tocoff, modtaboff, extrefsymoff, indirectsymoff, extreloff, locreloff
            for i in range(6):
                targets.append((off + 32 + i * 8, "dysymtab"))
        elif cmd == LC_ENCRYPTION_INFO_64:
            targets.append((off + 8, "cryptoff"))
        off += cmdsize

    if symtab_off is None:
        print(f"{path}: no LC_SYMTAB")
        return 1

    symoff, nsyms, stroff, strsize = struct.unpack_from("<IIII", data, symtab_off + 8)
    pad = (-stroff) % 8
    print(f"{path}: symoff={symoff} nsyms={nsyms} stroff={stroff} strsize={strsize}")
    print(f"  string pool mod 8 = {stroff % 8}, padding needed = {pad}")
    if pad == 0:
        print("  already aligned, nothing to do")
        return 0
    if dry:
        return 0
    if signature_size:
        print(
            "  error: dylib is still signed; run `codesign --remove-signature <dylib>` first",
            file=sys.stderr,
        )
        return 1

    # Insert padding immediately before the string pool.
    data[stroff:stroff] = b"\0" * pad

    # String pool moves forward.
    struct.pack_into("<I", data, symtab_off + 16, stroff + pad)

    # Grow __LINKEDIT to cover the inserted bytes.
    if linkedit_off is not None:
        vmsize_off = linkedit_off + 32
        filesize_off = linkedit_off + 48
        vmsize = struct.unpack_from("<Q", data, vmsize_off)[0]
        filesize = struct.unpack_from("<Q", data, filesize_off)[0]
        struct.pack_into("<Q", data, filesize_off, filesize + pad)
        if vmsize < filesize + pad:
            struct.pack_into("<Q", data, vmsize_off, filesize + pad)

    # Bump every offset that now sits at/after the insertion point.
    for field_off, kind in targets:
        value = struct.unpack_from("<I", data, field_off)[0]
        if value == 0:
            continue
        if value >= stroff:
            struct.pack_into("<I", data, field_off, value + pad)
            print(f"  {kind} @ {field_off}: {value} -> {value + pad}")

    open(path, "wb").write(data)
    print(f"  patched, new stroff = {stroff + pad} (mod 8 = {(stroff + pad) % 8})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
