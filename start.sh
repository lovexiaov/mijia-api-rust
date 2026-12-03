#!/usr/bin/env bash
#
# 启动米家 Web 控制台。
#
#   ./start.sh                          # 自动选择凭证，release 启动
#   ./start.sh --dry-run                # 试运行：写入/动作/场景只模拟，不碰真机
#   ./start.sh --auth /path/to/auth.json # 指定凭证
#   ./start.sh --restart                # 停掉当前端口的旧实例再启动
#   ./start.sh --stop                   # 只停止当前端口的实例
#
# 其余参数见 --help。
set -euo pipefail

cd "$(dirname "$0")"

if [ -t 1 ]; then
  C_BOLD=$'\033[1m'
  C_YELLOW=$'\033[33m'
  C_RESET=$'\033[0m'
else
  C_BOLD=""
  C_YELLOW=""
  C_RESET=""
fi

DRY_RUN="${MIJIA_DRY_RUN:-}"
AUTH="${MIJIA_AUTH:-}"
ADDR="${MIJIA_WEB_ADDR:-127.0.0.1:8787}"
PROFILE="release"
BUILD="auto" # auto | always | never
OPEN_BROWSER=0
STOP=0
RESTART=0

usage() {
  sed -n '3,11p' "$0" | sed 's/^# \{0,1\}//'
  cat <<'EOF'

参数:
  --dry-run, --safe       试运行，属性写入 / 动作 / 场景不会下发到设备
  --live, --real          关闭试运行（覆盖环境变量 MIJIA_DRY_RUN）
  --auth PATH             凭证文件或目录，等价于 MIJIA_AUTH
  --addr HOST:PORT        监听地址，默认 127.0.0.1:8787
  --debug                 使用 debug 构建
  --build                 强制重新编译
  --no-build              直接运行已有二进制
  --open                  启动后打开浏览器
  --stop                  停止监听当前端口的 mijia-web
  --restart               先停止旧实例再启动
  -h, --help              显示本帮助

环境变量:
  MIJIA_AUTH              凭证路径
  MIJIA_WEB_ADDR          监听地址
  MIJIA_DRY_RUN           1 / true / yes / on 时开启试运行
  MIJIA_CARGO_ARGS        追加给 cargo 的参数，例如 --config 'http.proxy=""'
  RUST_LOG                日志级别
EOF
}

say() { printf '\n%s==> %s%s\n' "$C_BOLD" "$*" "$C_RESET"; }
warn() { printf '%s!! %s%s\n' "$C_YELLOW" "$*" "$C_RESET" >&2; }
die() { warn "$*"; exit 1; }

flag_on() {
  case "$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')" in
    1 | true | yes | on) return 0 ;;
    *) return 1 ;;
  esac
}

while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run | --safe) DRY_RUN=1; shift ;;
    --live | --real) DRY_RUN=0; shift ;;
    --auth) [ $# -ge 2 ] || die "--auth 需要路径"; AUTH="$2"; shift 2 ;;
    --addr) [ $# -ge 2 ] || die "--addr 需要 HOST:PORT"; ADDR="$2"; shift 2 ;;
    --debug) PROFILE="debug"; shift ;;
    --build) BUILD="always"; shift ;;
    --no-build) BUILD="never"; shift ;;
    --open) OPEN_BROWSER=1; shift ;;
    --stop) STOP=1; shift ;;
    --restart) RESTART=1; shift ;;
    -h | --help) usage; exit 0 ;;
    *) die "未知参数: $1（用 --help 查看用法）" ;;
  esac
done

PORT="${ADDR##*:}"
case "$PORT" in
  '' | *[!0-9]*) die "无法从 $ADDR 解析端口" ;;
esac

port_pids() {
  if command -v lsof >/dev/null 2>&1; then
    lsof -tiTCP:"$PORT" -sTCP:LISTEN 2>/dev/null || true
  fi
}

all_mijia_pids() {
  pgrep -f 'target/(release|debug)/mijia-web' 2>/dev/null || true
}

stop_server() {
  local pids pid cmd killed=0 list_fn=port_pids
  if command -v lsof >/dev/null 2>&1; then
    pids="$(port_pids)"
  else
    list_fn=all_mijia_pids
    pids="$(all_mijia_pids)"
  fi
  if [ -z "$pids" ]; then
    say "端口 $PORT 没有正在监听的实例"
    return 0
  fi

  for pid in $pids; do
    cmd="$(ps -p "$pid" -o command= 2>/dev/null || true)"
    case "$cmd" in
      *mijia-web*)
        kill "$pid" 2>/dev/null || true
        killed=1
        ;;
      *)
        die "端口 $PORT 被其他进程占用（PID $pid）: $cmd"
        ;;
    esac
  done

  if [ "$killed" = 1 ]; then
    for _ in 1 2 3 4 5 6; do
      [ -z "$($list_fn)" ] && break
      sleep 0.5
    done
    for pid in $($list_fn); do
      kill -9 "$pid" 2>/dev/null || true
    done
    say "已停止端口 $PORT 上的 mijia-web"
  fi
}

if [ "$STOP" = 1 ]; then
  stop_server
  exit 0
fi
if [ "$RESTART" = 1 ]; then
  stop_server
fi

# 凭证优先级：--auth / MIJIA_AUTH → ./auth.json → ../mijia/poc/auth.json →
# ~/.config/mijia-api/auth.json → 核心默认（可在页面上扫码登录）。
if [ -z "$AUTH" ] && [ -f auth.json ]; then
  AUTH="$(pwd)/auth.json"
fi
if [ -z "$AUTH" ]; then
  for candidate in ../mijia/poc/auth.json ../poc/auth.json ../../poc/auth.json; do
    if [ -f "$candidate" ]; then
      AUTH="$(cd "$(dirname "$candidate")" && pwd)/$(basename "$candidate")"
      break
    fi
  done
fi
if [ -z "$AUTH" ] && [ -f "$HOME/.config/mijia-api/auth.json" ]; then
  AUTH="$HOME/.config/mijia-api/auth.json"
fi

if [ "$PROFILE" = "release" ]; then
  BIN="target/release/mijia-web"
  BUILD_ARGS=(--release -p mijia-web)
else
  BIN="target/debug/mijia-web"
  BUILD_ARGS=(-p mijia-web)
fi

needs_build=0
case "$BUILD" in
  always) needs_build=1 ;;
  never)
    [ -x "$BIN" ] || die "找不到 $BIN，且指定了 --no-build"
    ;;
  auto)
    if [ ! -x "$BIN" ]; then
      needs_build=1
    else
      newer="$(find src example/src example/assets example/index.html \
        Cargo.toml Cargo.lock example/Cargo.toml -newer "$BIN" -print -quit 2>/dev/null || true)"
      [ -n "$newer" ] && needs_build=1
    fi
    ;;
esac

if [ "$needs_build" = 1 ]; then
  say "编译 mijia-web（$PROFILE）"
  extra=()
  if [ -n "${MIJIA_CARGO_ARGS:-}" ]; then
    read -r -a extra <<<"$MIJIA_CARGO_ARGS"
  fi
  if [ ${#extra[@]} -gt 0 ]; then
    cargo build "${BUILD_ARGS[@]}" "${extra[@]}"
  else
    cargo build "${BUILD_ARGS[@]}"
  fi
fi

[ -n "$AUTH" ] && export MIJIA_AUTH="$AUTH"
export MIJIA_WEB_ADDR="$ADDR"
[ -n "$DRY_RUN" ] && export MIJIA_DRY_RUN="$DRY_RUN"

case "$ADDR" in
  0.0.0.0:*) URL="http://127.0.0.1:$PORT" ;;
  "[::]:"*) URL="http://127.0.0.1:$PORT" ;;
  *) URL="http://$ADDR" ;;
esac

say "启动米家控制台"
printf '  地址: %s\n' "$URL"
printf '  凭证: %s\n' "${AUTH:-默认路径（可在页面上扫码登录）}"
if flag_on "$DRY_RUN"; then
  printf '  模式: %s试运行%s（写入 / 动作 / 场景不会下发）\n' "$C_YELLOW" "$C_RESET"
else
  printf '  模式: 正常\n'
fi
printf '  停止: Ctrl+C\n\n'

if [ -n "$(port_pids)" ]; then
  die "端口 $PORT 已被占用；用 --restart 停止旧实例，或 --addr 换一个端口"
fi

case "$ADDR" in
  0.0.0.0:* | "[::]:"*) warn "正在监听所有网卡；示例没有鉴权，不要暴露到公网" ;;
esac

if [ "$OPEN_BROWSER" = 1 ]; then
  (
    sleep 1
    if command -v open >/dev/null 2>&1; then
      open "$URL"
    elif command -v xdg-open >/dev/null 2>&1; then
      xdg-open "$URL"
    elif command -v cmd.exe >/dev/null 2>&1; then
      cmd.exe /c start "" "$URL"
    fi
  ) >/dev/null 2>&1 &
fi

exec "$BIN"
