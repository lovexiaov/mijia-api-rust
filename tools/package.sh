#!/usr/bin/env bash
#
# Build distributable libraries for macOS / iOS / Android / Linux / Windows.
#
#   ./tools/package.sh                      # 所有当前可构建的平台
#   ./tools/package.sh --targets macos,ios  # 指定平台
#   OUT=dist TARGETS=android ./tools/package.sh
#
# 产物：dist/mijia-core-<version>-<platform>.tar.gz
# 每个包内含 lib/、include/mijia.h、VERSION。
#
# 缺少工具链的平台会明确 skip，不会产出半成品。
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
OUT="${OUT:-dist}"
TARGETS="${TARGETS:-all}"
WORK="$OUT/.work"

case "${1:-}" in
  -h|--help) sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
esac
while [ $# -gt 0 ]; do
  case "$1" in
    --targets) TARGETS="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

mkdir -p "$OUT"
rm -rf "$WORK"
mkdir -p "$WORK"

BUILT=()
SKIPPED=()

have() { command -v "$1" >/dev/null 2>&1; }
say() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33m!! %s\033[0m\n' "$*" >&2; }
skip() { warn "skip $1: $2"; SKIPPED+=("$1 ($2)"); }

enabled() {
  case ",$TARGETS," in
    *",$1,"*|*",all,"*) return 0 ;;
    *) return 1 ;;
  esac
}

stage() {
  local d="$1"
  mkdir -p "$d/include" "$d/lib"
  cp include/mijia.h "$d/include/"
  [ -f include/module.modulemap ] && cp include/module.modulemap "$d/include/"
  {
    echo "mijia-core $VERSION"
    echo "upstream: https://github.com/lovexiaov/mijia-api-rust"
  } > "$d/VERSION"
}

pack() {
  local d="$1" name="$2" file
  file="mijia-core-$VERSION-$name.tar.gz"
  ( cd "$WORK" && tar -czf "../$file" "$(basename "$d")" )
  BUILT+=("$file")
  say "packed $file"
}

upper() { printf '%s' "$1" | tr 'a-z-' 'A-Z_'; }
under() { printf '%s' "$1" | tr '-' '_'; }

# ---------------------------------------------------------------- macOS

build_macos() {
  [ "$(uname -s)" = Darwin ] || { skip macos "requires macOS + Xcode"; return; }
  say "macOS universal"
  local arm=aarch64-apple-darwin x86=x86_64-apple-darwin
  rustup target add "$arm" "$x86" >/dev/null 2>&1 || true
  cargo build --release --target "$arm"
  cargo build --release --target "$x86"

  local d="$WORK/macos-universal"
  stage "$d"

  local thin_arm="$WORK/thin-arm64.dylib" thin_x86="$WORK/thin-x86_64.dylib"
  cp "target/$arm/release/libmijia.dylib" "$thin_arm"
  cp "target/$x86/release/libmijia.dylib" "$thin_x86"
  for f in "$thin_arm" "$thin_x86"; do
    codesign --remove-signature "$f" 2>/dev/null || true
    python3 tools/fix_macho_align.py "$f" >/dev/null
  done

  lipo -create "$thin_arm" "$thin_x86" -output "$d/lib/libmijia.dylib"
  codesign -f -s - "$d/lib/libmijia.dylib"
  lipo -create "target/$arm/release/libmijia.a" "target/$x86/release/libmijia.a" \
    -output "$d/lib/libmijia.a"

  python3 - "$d/lib/libmijia.dylib" <<'PY'
import ctypes, sys
lib = ctypes.CDLL(sys.argv[1])
lib.mijia_abi_version.restype = ctypes.c_uint32
print(f"   dlopen ok, ABI v{lib.mijia_abi_version()}")
PY
  pack "$d" macos-universal
}

# ---------------------------------------------------------------- iOS

build_ios() {
  [ "$(uname -s)" = Darwin ] || { skip ios "requires macOS + Xcode"; return; }
  have xcodebuild || { skip ios "xcodebuild not found"; return; }
  say "iOS XCFramework"
  local dev=aarch64-apple-ios sim_arm=aarch64-apple-ios-sim sim_x86=x86_64-apple-ios
  rustup target add "$dev" "$sim_arm" "$sim_x86" >/dev/null 2>&1 || true
  for t in "$dev" "$sim_arm" "$sim_x86"; do
    cargo build --release --target "$t"
  done

  local d="$WORK/ios"
  stage "$d"
  mkdir -p "$WORK/ios-sim"
  lipo -create "target/$sim_arm/release/libmijia.a" "target/$sim_x86/release/libmijia.a" \
    -output "$WORK/ios-sim/libmijia.a"

  rm -rf "$d/MijiaCore.xcframework"
  xcodebuild -create-xcframework \
    -library "target/$dev/release/libmijia.a" -headers include \
    -library "$WORK/ios-sim/libmijia.a" -headers include \
    -output "$d/MijiaCore.xcframework" >/dev/null

  cp "target/$dev/release/libmijia.a" "$d/lib/libmijia-ios-arm64.a"
  cp "$WORK/ios-sim/libmijia.a" "$d/lib/libmijia-ios-simulator.a"

  # Assemble a ready-to-use Swift package: binary target + Swift shell.
  local swift="$d/swift"
  mkdir -p "$swift/Sources/Mijia" "$swift/Artifacts"
  cp bindings/ios/Package.swift.template "$swift/Package.swift"
  cp bindings/ios/Mijia.swift "$swift/Sources/Mijia/"
  cp bindings/ios/README.md "$swift/" 2>/dev/null || true
  mv "$d/MijiaCore.xcframework" "$swift/Artifacts/MijiaCore.xcframework"
  ln -s "swift/Artifacts/MijiaCore.xcframework" "$d/MijiaCore.xcframework"

  pack "$d" ios
}

# ---------------------------------------------------------------- Android

android_ndk() {
  if [ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ]; then
    printf '%s' "$ANDROID_NDK_HOME"
  elif [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME/ndk" ]; then
    ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -n1
  elif [ -d "$HOME/Library/Android/sdk/ndk" ]; then
    ls -d "$HOME/Library/Android/sdk/ndk/"* 2>/dev/null | sort -V | tail -n1
  fi
}

build_android() {
  local ndk
  ndk="$(android_ndk)"
  [ -n "$ndk" ] || { skip android "ANDROID_NDK_HOME / ANDROID_HOME not set"; return; }

  local host
  case "$(uname -s)" in
    Darwin) host=darwin-x86_64 ;;
    Linux) host=linux-x86_64 ;;
    *) skip android "unsupported host $(uname -s)"; return ;;
  esac
  local bin="$ndk/toolchains/llvm/prebuilt/$host/bin"
  [ -d "$bin" ] || { skip android "NDK toolchain missing: $bin"; return; }

  say "Android (NDK $(basename "$ndk"))"
  local d="$WORK/android"
  stage "$d"
  local api=21

  build_one() {
    local t="$1" abi="$2" cc="$3"
    echo "   -> $abi ($t)"
    rustup target add "$t" >/dev/null 2>&1 || true
    env \
      "CARGO_TARGET_$(upper "$t")_LINKER=$bin/$cc" \
      "CC_$(under "$t")=$bin/$cc" \
      "AR_$(under "$t")=$bin/llvm-ar" \
      "RANLIB_$(under "$t")=$bin/llvm-ranlib" \
      cargo build --release --target "$t"
    mkdir -p "$d/jniLibs/$abi" "$d/lib/$abi"
    cp "target/$t/release/libmijia.so" "$d/lib/$abi/"
    # Bundle the Rust static library into one JNI .so per ABI.
    "$bin/$cc" -shared -fPIC -O2 \
      -I include \
      bindings/android/jni/mijia_jni.c \
      "target/$t/release/libmijia.a" \
      -o "$d/jniLibs/$abi/libmijiajni.so" \
      -llog -ldl -lm
  }

  build_one aarch64-linux-android arm64-v8a "aarch64-linux-android${api}-clang"
  build_one armv7-linux-androideabi armeabi-v7a "armv7a-linux-androideabi${api}-clang"
  build_one i686-linux-android x86 "i686-linux-android${api}-clang"
  build_one x86_64-linux-android x86_64 "x86_64-linux-android${api}-clang"

  mkdir -p "$d/kotlin"
  cp -R bindings/android/kotlin/. "$d/kotlin/"
  cp bindings/android/README.md "$d/" 2>/dev/null || true

  pack "$d" android
}

# ---------------------------------------------------------------- Linux

build_linux() {
  say "Linux (glibc)"
  local d="$WORK/linux"
  stage "$d"
  mkdir -p "$d/lib/x86_64" "$d/lib/aarch64"
  local got=0

  if [ "$(uname -s)" = Linux ]; then
    cargo build --release
    cp target/release/libmijia.so target/release/libmijia.a "$d/lib/x86_64/"
    got=1
    if have aarch64-linux-gnu-gcc; then
      rustup target add aarch64-unknown-linux-gnu >/dev/null 2>&1 || true
      env \
        CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
        CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
        cargo build --release --target aarch64-unknown-linux-gnu
      cp target/aarch64-unknown-linux-gnu/release/libmijia.so \
         target/aarch64-unknown-linux-gnu/release/libmijia.a "$d/lib/aarch64/"
    fi
  elif have cargo-zigbuild && have zig; then
    rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu >/dev/null 2>&1 || true
    cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.17
    cargo zigbuild --release --target aarch64-unknown-linux-gnu.2.17
    cp target/x86_64-unknown-linux-gnu/release/libmijia.so \
       target/x86_64-unknown-linux-gnu/release/libmijia.a "$d/lib/x86_64/"
    cp target/aarch64-unknown-linux-gnu/release/libmijia.so \
       target/aarch64-unknown-linux-gnu/release/libmijia.a "$d/lib/aarch64/"
    got=1
  else
    skip linux "need Linux host, or cargo-zigbuild + zig"
    return
  fi

  [ "$got" = 1 ] && pack "$d" linux
}

# ---------------------------------------------------------------- Windows

build_windows() {
  say "Windows x86_64"
  local t suffix d
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
      t=x86_64-pc-windows-msvc
      suffix=msvc
      ;;
    *)
      if have cargo-xwin; then
        t=x86_64-pc-windows-msvc
        suffix=msvc
      elif have x86_64-w64-mingw32-gcc; then
        t=x86_64-pc-windows-gnu
        suffix=gnu
      else
        skip windows "need a Windows host, cargo-xwin, or mingw-w64"
        return
      fi
      ;;
  esac

  d="$WORK/windows-x86_64-$suffix"
  stage "$d"

  case "$suffix" in
    msvc)
      local base
      case "$(uname -s)" in
        MINGW*|MSYS*|CYGWIN*)
          cargo build --release
          base=target/release
          ;;
        *)
          cargo xwin build --release --target "$t"
          base="target/$t/release"
          ;;
      esac
      cp "$base/mijia.dll" "$d/lib/"
      [ -f "$base/mijia.dll.lib" ] && cp "$base/mijia.dll.lib" "$d/lib/"
      [ -f "$base/mijia.lib" ] && cp "$base/mijia.lib" "$d/lib/"
      ;;
    gnu)
      rustup target add "$t" >/dev/null 2>&1 || true
      env \
        "CC_$(under "$t")=x86_64-w64-mingw32-gcc" \
        "AR_$(under "$t")=x86_64-w64-mingw32-ar" \
        cargo build --release --target "$t"
      cp "target/$t/release/mijia.dll" "$d/lib/"
      [ -f "target/$t/release/libmijia.dll.a" ] && cp "target/$t/release/libmijia.dll.a" "$d/lib/"
      [ -f "target/$t/release/libmijia.a" ] && cp "target/$t/release/libmijia.a" "$d/lib/"
      ;;
  esac

  pack "$d" "windows-x86_64-$suffix"
}

# ---------------------------------------------------------------- main

enabled macos && build_macos
enabled ios && build_ios
enabled android && build_android
enabled linux && build_linux
enabled windows && build_windows

say "summary"
for f in "${BUILT[@]:-}"; do [ -n "$f" ] && printf '  built   %s\n' "$f"; done
for f in "${SKIPPED[@]:-}"; do [ -n "$f" ] && printf '  skipped %s\n' "$f"; done

if [ "${#BUILT[@]}" -gt 0 ]; then
  ( cd "$OUT" && shasum -a 256 ./*.tar.gz > SHA256SUMS 2>/dev/null || sha256sum ./*.tar.gz > SHA256SUMS )
  say "checksums"
  cat "$OUT/SHA256SUMS"
fi

rm -rf "$WORK"
