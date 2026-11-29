#!/usr/bin/env bash
# Build the Rust core and make the macOS dylib loadable.
#
# macOS 27's ld64 (ld-27106) emits LC_SYMTAB.stroff with 4-byte alignment,
# which dyld rejects. We strip the linker signature, insert padding before
# the string pool, then re-sign ad-hoc.
set -euo pipefail

cd "$(dirname "$0")/.."

PROFILE="${PROFILE:-release}"
cargo build --profile "$PROFILE" "$@"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "built (no Mach-O fixup needed on $(uname -s))"
  exit 0
fi

LIB="target/$PROFILE/libmijia.dylib"
if [[ ! -f "$LIB" ]]; then
  echo "missing $LIB" >&2
  exit 1
fi

codesign --remove-signature "$LIB" 2>/dev/null || true
python3 tools/fix_macho_align.py "$LIB"
codesign -f -s - "$LIB"

echo "ready: $LIB"
python3 - "$LIB" <<'PY'
import ctypes, sys
lib = ctypes.CDLL(sys.argv[1])
lib.mijia_abi_version.restype = ctypes.c_uint32
print(f"dlopen ok, ABI v{lib.mijia_abi_version()}")
PY
