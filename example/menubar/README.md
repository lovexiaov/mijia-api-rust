# MijiaMenuBar

macOS 原生菜单栏应用。点状态栏图标弹出 SwiftUI 面板，直接控制米家设备；
协议、登录、签名和设备语义仍然只在 Rust 核心里，界面不加载网页，也不启动本地服务。

- 状态栏图标 + 原生 SwiftUI 面板，`LSUIElement`，没有 Dock 图标。
- 设备按房间分组，支持搜索、快捷开关、属性编辑、动作和场景执行。
- 支持扫码登录、试运行开关、运行日志。
- 直接链接 Rust 静态库（C ABI）：没有端口、没有子进程、没有 HTTP 中转。
- 退出应用即结束，不会留下后台服务。

## 架构

```
SwiftUI 面板  ──JSON / C ABI──▶  libmijia.a（Rust 核心）──▶ 米家云
```

`example/menubar` 只负责界面和状态；所有设备调用都通过 `mijia_call` 跨 C ABI
进入核心，复用 `bindings/ios/Mijia.swift` 里的 `MijiaClient` 封装。Web 控制台
（`example/` + `start.sh`）仍然可以独立运行，两边共用同一份核心实现，但菜单栏
不再依赖、也不再启动 Web 服务。

## 构建

要求 macOS 13+、Xcode Command Line Tools（Swift 5.9+）和 Rust 工具链。

```bash
cd example/menubar
./make-app.sh --open
```

脚本会：

1. 在仓库根目录 `cargo build --release`，产出 `target/release/libmijia.a`；
2. `swift build -c release`，把静态库直接链进可执行文件；
3. 组装 `dist/MijiaMenuBar.app`；
4. ad-hoc 签名整个 bundle。

只想重新组装、不重新编译：

```bash
./make-app.sh --no-build
```

产物是 ad-hoc 签名，没有经过 Apple 公证。仓库内本地构建直接 `open` 即可；
如果通过网盘 / 浏览器下载后提示「无法验证开发者」，右键 → 打开，或执行
`xattr -dr com.apple.quarantine dist/MijiaMenuBar.app`。

## 使用

首次启动会读取凭证并加载设备。之后可以：

- 点击设备行打开详情：按服务分组显示属性，布尔量用开关，枚举用菜单，
  数值用步进器 / 滑块，字符串用输入框；动作按参数生成表单。
- 「场景」标签页直接执行米家场景。
- 「试运行」开关：切换后重建核心，写入 / 动作 / 场景只模拟，不碰真机。
- 「日志」：查看最近 200 行调用记录。
- 凭证不可用时显示「扫码登录」，用米家 App 扫码并在手机上确认。

需要网页版时，仍然用仓库根目录的 `./start.sh` 单独启动 Web 控制台。

### 配置

| 配置 | 说明 |
| --- | --- |
| `MIJIA_MENUBAR_SHOW` | `1` 强制弹出面板，`0` 不自动弹出 |
| `MIJIA_DRY_RUN` | `1` 开启试运行 |
| `MIJIA_AUTH` | 凭证文件或目录 |
| `MIJIA_SLEEP` | 设备操作间隔秒数，默认 `0.5` |
| `MIJIA_DEVICE_TTL` | 设备列表缓存秒数，默认 `30` |

从 Finder 启动时拿不到 shell 环境变量，可以用 `defaults` 固定：

```bash
defaults write dev.mijia.menubar authPath /path/to/auth.json
defaults write dev.mijia.menubar dryRun -bool true
```

删除配置：

```bash
defaults delete dev.mijia.menubar authPath
defaults delete dev.mijia.menubar dryRun
```

凭证查找顺序：`MIJIA_AUTH` → `defaults` 的 `authPath` → 仓库根目录 `auth.json` →
`../mijia/poc/auth.json` → `~/.config/mijia-api/auth.json`。都找不到时页面会显示
「扫码登录」。凭证只在运行时读取，不会被打进 `.app`。

### 开发时直接跑

```bash
cd example/menubar
cargo build --release          # 先生成 target/release/libmijia.a
MIJIA_DRY_RUN=1 MIJIA_MENUBAR_SHOW=1 swift run
```

`swift build` 会链接仓库的 `target/release/libmijia.a`，所以每次改了 Rust 核心
都要先重新 `cargo build --release`。

## 自测

不要用真实设备做写入测试。用假凭证 + 试运行就能验证启动、UI 降级和 C ABI 链路：

```bash
MIJIA_DRY_RUN=1 \
MIJIA_AUTH=/nonexistent/auth.json \
MIJIA_MENUBAR_SHOW=0 \
  ./dist/MijiaMenuBar.app/Contents/MacOS/MijiaMenuBar &

pgrep -fl "mijia-web" || echo "没有后台服务"
lsof -nP -iTCP:8787 -sTCP:LISTEN || echo "没有监听端口"
```

此时面板会显示「需要登录」，说明核心已经加载但凭证不可用。给应用发 `SIGTERM`
即可退出。离线的 C ABI 冒烟测试也可以用 `bindings/c/demo.c` 或直接调用
`mijia_call` 的 `ping` / `build_info` / `run_scene`（试运行下不联网）。

## 结构

```
menubar/
├── Package.swift
├── Info.plist
├── make-app.sh
└── Sources/
    ├── MijiaCore/                 C ABI 模块（modulemap + include/mijia.h 符号链接）
    └── MijiaMenuBar/
        ├── MijiaMenuBarApp.swift  入口，accessory 应用
        ├── AppDelegate.swift      状态栏、popover、信号处理
        ├── ServerModel.swift      UI 状态、刷新、试运行、写入
        ├── CoreClient.swift       C ABI 客户端（JSON / 串行队列）
        ├── MijiaClient.swift      共享 Swift 封装（符号链接到 bindings/ios）
        ├── Models.swift           JSON 值、设备、属性、动作、场景
        ├── RootView.swift         主面板、设备 / 场景列表
        ├── DeviceDetailView.swift 属性控制与动作表单
        ├── LoginView.swift        扫码登录
        └── LogView.swift          运行日志
```
