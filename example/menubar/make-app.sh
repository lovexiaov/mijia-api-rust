#!/usr/bin/env bash
#
# 打包 macOS 菜单栏应用 MijiaMenuBar.app。
#
#   ./make-app.sh              编译 Rust + Swift，产出 dist/MijiaMenuBar.app
#   ./make-app.sh --no-build   直接用已有产物重新组装
#   ./make-app.sh --open       打包后打开应用
#
# 应用只是一个薄壳：内嵌的 mijia-web 负责全部协议与页面，菜单栏外壳负责
# 启停本地服务、切换试运行、展示日志。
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
  say "编译 mijia-web（release）"
  extra=()
  if [ -n "${MIJIA_CARGO_ARGS:-}" ]; then
    read -r -a extra <<<"$MIJIA_CARGO_ARGS"
  fi
  if [ ${#extra[@]} -gt 0 ]; then
    (cd "$ROOT" && cargo build --release -p mijia-web "${extra[@]}")
  else
    (cd "$ROOT" && cargo build --release -p mijia-web)
  fi

  say "编译 MijiaMenuBar（release）"
  swift build -c release
fi

WEB_BIN="$ROOT/target/release/mijia-web"
[ -x "$WEB_BIN" ] || die "缺少 $WEB_BIN，去掉 --no-build 重新编译"

BIN_DIR="$(swift build -c release --show-bin-path)"
APP_BIN="$BIN_DIR/$APP_NAME"
[ -x "$APP_BIN" ] || die "缺少 $APP_BIN，去掉 --no-build 重新编译"

APP="$OUT/$APP_NAME.app"
say "组装 $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$APP_BIN" "$APP/Contents/MacOS/$APP_NAME"
cp "$WEB_BIN" "$APP/Contents/Resources/mijia-web"
cp Info.plist "$APP/Contents/Info.plist"
printf 'APPL????' >"$APP/Contents/PkgInfo"

PLIST="$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$PLIST"

# 先签内嵌的可执行文件，再签外层 bundle，避免 Resources 里的代码没有签名。
codesign --force --sign - --timestamp=none "$APP/Contents/Resources/mijia-web" >/dev/null 2>&1
codesign --force --sign - --timestamp=none "$APP" >/dev/null 2>&1
codesign --verify --strict "$APP" >/dev/null 2>&1 || die "签名校验失败"

say "完成"
printf '  %s\n' "$APP"
printf '  版本: %s\n' "$VERSION"
printf '  架构: %s\n' "$(lipo -archs "$APP/Contents/MacOS/$APP_NAME")"
printf '  内置服务: %s\n' "$(lipo -archs "$APP/Contents/Resources/mijia-web")"
printf '\n提示: 首次打开可在终端执行 open "%s"，或拖进「应用程序」。\n' "$APP"

if [ "$OPEN_APP" = 1 ]; then
  open "$APP"
fi
