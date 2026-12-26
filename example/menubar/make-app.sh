#!/usr/bin/env bash
#
# 打包 macOS 菜单栏应用 MijiaMenuBar.app。
#
#   ./make-app.sh              编译 Rust 静态库 + Swift，产出 dist/MijiaMenuBar.app
#   ./make-app.sh --no-build   直接用已有产物重新组装
#   ./make-app.sh --open       打包后打开应用
#
# 应用直接链接 Rust 核心的 C ABI：没有本地服务、没有端口、没有子进程。
set -euo pipefail

cd "$(dirname "$0")"
ROOT="$(cd ../.. && pwd)"

APP_NAME="MijiaMenuBar"
BUNDLE_ID="dev.mijia.menubar"
OUT="dist"
BUILD=1
OPEN_APP=0

say() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33m!! %s\033[0m\n' "$*" >&2; }
die() { warn "$*"; exit 1; }

usage() {
  sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) BUILD=0; shift ;;
    --open) OPEN_APP=1; shift ;;
    --out) [ $# -ge 2 ] || die "--out 需要目录"; OUT="$2"; shift 2 ;;
    -h | --help) usage; exit 0 ;;
    *) die "未知参数: $1（用 --help 查看用法）" ;;
  esac
done

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
[ -n "$VERSION" ] || die "无法从 Cargo.toml 读取版本号"

if [ "$BUILD" = 1 ]; then
  say "编译 Rust 核心静态库（release）"
  extra=()
  if [ -n "${MIJIA_CARGO_ARGS:-}" ]; then
    read -r -a extra <<<"$MIJIA_CARGO_ARGS"
  fi
  # Keep the archive's deployment target in sync with Package.swift (macOS 13);
  # otherwise ring's asm objects trigger newer-than-target linker warnings.
  (cd "$ROOT" && MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --release "${extra[@]}")

  say "编译 MijiaMenuBar（release）"
  swift build -c release
fi

LIB="$ROOT/target/release/libmijia.a"
[ -f "$LIB" ] || die "缺少 $LIB，去掉 --no-build 重新编译"

BIN_DIR="$(swift build -c release --show-bin-path)"
APP_BIN="$BIN_DIR/$APP_NAME"
[ -x "$APP_BIN" ] || die "缺少 $APP_BIN，去掉 --no-build 重新编译"

APP="$OUT/$APP_NAME.app"
say "组装 $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$APP_BIN" "$APP/Contents/MacOS/$APP_NAME"
cp Info.plist "$APP/Contents/Info.plist"
[ -f assets/AppIcon.icns ] && cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
printf 'APPL????' >"$APP/Contents/PkgInfo"

PLIST="$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$PLIST"

codesign --force --sign - --timestamp=none "$APP" >/dev/null 2>&1
codesign --verify --strict "$APP" >/dev/null 2>&1 || die "签名校验失败"

say "完成"
printf '  %s\n' "$APP"
printf '  版本: %s\n' "$VERSION"
printf '  架构: %s\n' "$(lipo -archs "$APP/Contents/MacOS/$APP_NAME")"
printf '  核心: 静态链接 %s\n' "$(du -h "$LIB" | cut -f1 | tr -d ' ')"
printf '\n提示: 首次打开可在终端执行 open "%s"，或拖进「应用程序」。\n' "$APP"

if [ "$OPEN_APP" = 1 ]; then
  open "$APP"
fi
