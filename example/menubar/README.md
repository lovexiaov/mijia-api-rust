# MijiaMenuBar

macOS 原生菜单栏应用。点状态栏图标弹出 SwiftUI 面板，直接控制米家设备；
协议、登录、签名和设备语义仍然只在 Rust 核心里，界面不加载任何网页。

- 状态栏图标 + 原生 SwiftUI 面板，`LSUIElement`，没有 Dock 图标。
- 设备按房间分组，支持搜索、快捷开关、属性编辑、动作和场景执行。
- 支持扫码登录、试运行开关、服务日志。
- 启动 / 停止 / 重启本地 `mijia-web`；端口上已有服务时直接连接。
- 退出应用时会终止它自己启动的子进程。

## 架构

```
SwiftUI 面板  ──HTTP/JSON──▶  mijia-web（Rust） ──▶ 米家云
```

`example/menubar` 只负责界面和进程生命周期，所有设备调用都通过本地
`mijia-web` 的 JSON API 完成。这样 Web 控制台和菜单栏应用共用同一套后端行为，
不需要在 Swift 里重写协议。

## 构建

要求 macOS 13+、Xcode Command Line Tools（Swift 5.9+）。

```bash
cd example/menubar
./make-app.sh --open
```

脚本会：

1. 在仓库根目录 `cargo build --release -p mijia-web`；
2. `swift build -c release`；
3. 组装 `dist/MijiaMenuBar.app`，把 `mijia-web` 放进 `Contents/Resources`；
4. 先签内嵌二进制，再 ad-hoc 签名整个 bundle。

只想重新组装、不重新编译：

```bash
./make-app.sh --no-build
```

产物是 ad-hoc 签名，没有经过 Apple 公证。仓库内本地构建直接 `open` 即可；
如果通过网盘 / 浏览器下载后提示「无法验证开发者」，右键 → 打开，或执行
`xattr -dr com.apple.quarantine dist/MijiaMenuBar.app`。

## 使用

首次启动会自动尝试连接 `127.0.0.1:8787`；没有服务就自己起一个。之后可以：

- 点击设备行打开详情：按服务分组显示属性，布尔量用开关，枚举用菜单，
  数值用步进器 / 滑块，字符串用输入框；动作按参数生成表单。
- 「场景」标签页直接执行米家场景。
- 「试运行」开关：切换后自动重启服务，写入 / 动作 / 场景只模拟。
- 「浏览器」：用默认浏览器打开同一个后端提供的 Web 控制台。
- 「日志」：查看最近 200 行服务日志。
- 凭证不可用时显示「扫码登录」，用米家 App 扫码并在手机上确认。

### 配置

| 配置 | 说明 |
| --- | --- |
| `MIJIA_MENUBAR_PORT` | 监听端口，默认 `8787` |
| `MIJIA_MENUBAR_SHOW` | `1` 强制弹出面板，`0` 不自动弹出 |
| `MIJIA_WEB_BIN` | 指定 `mijia-web` 路径（开发时用） |
| `MIJIA_DRY_RUN` | `1` 开启试运行 |
| `MIJIA_AUTH` | 凭证文件或目录 |

从 Finder 启动时拿不到 shell 环境变量，可以用 `defaults` 固定：

```bash
defaults write dev.mijia.menubar authPath /path/to/auth.json
defaults write dev.mijia.menubar port -int 8790
defaults write dev.mijia.menubar dryRun -bool true
```

删除配置：

```bash
defaults delete dev.mijia.menubar authPath
defaults delete dev.mijia.menubar port
defaults delete dev.mijia.menubar dryRun
```

凭证查找顺序：`MIJIA_AUTH` → `defaults` 的 `authPath` → 仓库根目录 `auth.json` →
`../mijia/poc/auth.json` → `~/.config/mijia-api/auth.json`。都找不到时页面会显示
「扫码登录」。

### 开发时直接跑

```bash
cd example/menubar
swift build
MIJIA_DRY_RUN=1 MIJIA_MENUBAR_SHOW=1 swift run
```

`swift run` 会依次找 `MIJIA_WEB_BIN`、bundle 内的 `mijia-web`、
仓库的 `target/release/mijia-web` 和 `target/debug/mijia-web`。

## 试用与自测

不要用真实设备做写入测试。用假的凭证路径 + 试运行即可验证完整链路：

```bash
MIJIA_MENUBAR_PORT=8791 \
MIJIA_DRY_RUN=1 \
MIJIA_AUTH=/nonexistent/auth.json \
MIJIA_MENUBAR_SHOW=0 \
  ./dist/MijiaMenuBar.app/Contents/MacOS/MijiaMenuBar

curl -s http://127.0.0.1:8791/api/health
curl -s -X POST http://127.0.0.1:8791/api/scenes/dry-run-check/run
# {"code":0,"dry_run":true,"scene":"dry-run-check"}
```

也可以让应用连接一个本地 mock 服务，用固定数据检查界面，不接触真实账号。
给应用发 `SIGTERM` 会触发 `applicationWillTerminate`，子进程一并退出。

## 结构

```
menubar/
├── Package.swift
├── Info.plist
├── make-app.sh
└── Sources/MijiaMenuBar/
    ├── MijiaMenuBarApp.swift   入口，accessory 应用
    ├── AppDelegate.swift       状态栏、popover、信号处理
    ├── ServerModel.swift       子进程、健康检查、试运行、数据刷新
    ├── APIClient.swift         本地 JSON API 客户端
    ├── Models.swift            JSON 值、设备、属性、动作、场景
    ├── RootView.swift          主面板、设备 / 场景列表
    ├── DeviceDetailView.swift  属性控制与动作表单
    ├── LoginView.swift         扫码登录
    └── LogView.swift           服务日志
```
