# mijia-api-rust

[![CI](https://github.com/lovexiaov/mijia-api-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/lovexiaov/mijia-api-rust/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)

把米家（米家 API / miot-spec）协议**实现一次**，编译成动态库，通过稳定的 **C ABI（JSON in / JSON out）**
被 Python / Node / C / 任何支持 FFI 的语言调用。

> **状态**：`0.2.6`，早期版本，接口仍可能调整。
>
> **上游对应版本**：[`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) @
> `2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1`（`5.0.0`）。
> 方法级映射与差异说明见 [`UPSTREAM.md`](UPSTREAM.md)，运行时可用 `build_info` 查询。

## 为什么

- **一份实现，多语言复用**：协议、签名、加解密只在 Rust 里写一次，Python / Node / C / Java / Go 都通过 C ABI 调用。
- **稳定的二进制接口**：只有 5 个导出符号，JSON 进出，升级语言绑定不需要重新编译核心。
- **无系统依赖**：TLS 用 `rustls`，不链接 OpenSSL，交叉编译和分发更简单。
- **可追溯**：上游 commit、方法映射、未移植清单都记录在 [`UPSTREAM.md`](UPSTREAM.md)。

```
┌─────────────┐   ┌─────────────┐   ┌─────────────┐
│   Python    │   │    Node     │   │      C      │
│  (ctypes)   │   │   (koffi)   │   │  (dlopen)   │
└──────┬──────┘   └──────┬──────┘   └──────┬──────┘
       └─────────────────┼─────────────────┘
                    C ABI (JSON)
                ┌────────┴────────┐
                │  libmijia.dylib │  ← Rust core
                │  / .so / .dll   │
                └────────┬────────┘
                         │ HTTPS (rustls)
                  ┌──────┴──────┐
                  │ 小米云 API   │
                  └─────────────┘
```

## 快速开始

```bash
git clone https://github.com/lovexiaov/mijia-api-rust.git
cd mijia-api-rust

./tools/build.sh          # 构建 + macOS 对齐修补 + dlopen 自检
cargo test --release      # 金标准向量（与 Python 逐字节一致）

export MIJIA_AUTH=/path/to/auth.json   # 指向已有的米家凭证

cd bindings/python
python3 cli.py login      # 首次：打印二维码链接，手机米家 APP 扫码
python3 cli.py list
python3 cli.py get 温湿度计 temperature
python3 cli.py set 客厅灯 on false
```

凭证解析顺序（三种绑定一致）：`MIJIA_AUTH` 环境变量 → 当前目录 `auth.json` →
`~/.config/mijia-api/auth.json`。也可以显式传 `--auth <path>` / `mijia_new(path)`。

## 目录结构

```
mijia-api-rust/
├── src/
│   ├── crypto.rs      RC4、SHA1/SHA256 签名、nonce、表单编码（含金标准向量测试）
│   ├── auth.rs        auth.json 读写、UA / deviceId / pass_o 生成
│   ├── client.rs      HTTP、登录、Token 刷新、家庭 / 设备 / 场景、属性与动作
│   ├── spec.rs        miot-spec.org 规格解析与重名去重
│   ├── device.rs      设备定位、属性读写、动作调用、类型强制与范围校验
│   └── lib.rs         C ABI 与 JSON 方法分发
├── include/
│   ├── mijia.h        C 头文件
│   └── module.modulemap  Swift / Clang 模块映射（打进 XCFramework）
├── bindings/
│   ├── python/        ctypes 绑定 + CLI
│   ├── node/          koffi FFI demo
│   ├── c/             原生 C 消费者
│   ├── android/       Kotlin 封装 + JNI shim（C）
│   └── ios/           Swift 封装 + SwiftPM 模板
├── tools/
│   ├── build.sh       构建 + 修补 + 自检一条龙
│   ├── fix_macho_align.py  macOS 27 字符串池对齐修补
│   └── package.sh     五平台打包 + Android JNI / iOS Swift 包组装
├── example/           axum Web 控制台（Rust 直接调用核心）
│   └── menubar/       macOS 菜单栏应用（原生 SwiftUI，直接链接 Rust 核心）
├── start.sh           Web 控制台启动脚本（自动编译 / 凭证 / 试运行 / 重启）
├── UPSTREAM.md        上游 commit、方法映射、未移植清单
├── CHANGELOG.md
├── CONTRIBUTING.md
├── SECURITY.md
└── LICENSE            GPL-3.0
```

## C ABI

```c
uint32_t mijia_abi_version(void);

MijiaCtx *mijia_new(const char *auth_path, char **err_out);
void      mijia_free(MijiaCtx *ctx);

char *mijia_call(MijiaCtx *ctx, const char *method,
                 const char *params_json, char **err_out);
void  mijia_free_string(char *text);
```

- 所有数据用 JSON 传递，错误通过 `err_out` 返回（`NULL` 表示成功）。
- 返回的字符串必须用 `mijia_free_string` 释放；`err_out` 同理。
- 上下文内部用 `Mutex` 保护，跨线程调用是安全的（串行执行）。
- `auth_path` 可以是文件，也可以是目录（自动拼 `auth.json`）。

### 方法

| method | params | 返回 |
| --- | --- | --- |
| `ping` | `{}` | `{ok, abi, version, upstream_commit}` |
| `build_info` | `{}` | `{version, abi, upstream_repo, upstream_commit, upstream_version}` |
| `login_begin` | `{}` | `{refreshed}` 或 `{qr_url, login_url}` |
| `login_poll` | `{timeout?}` | `{ok}` |
| `login` | `{}` | 阻塞式登录（`login_begin` + `login_poll`） |
| `available` | `{}` | `{available}` |
| `list_homes` | `{}` | 家庭 / 房间数组 |
| `list_devices` | `{}` | 设备数组（含 `home` / `room`） |
| `list_scenes` | `{}` | 场景数组 |
| `run_scene` | `{scene}` | 执行结果（scene_id 或唯一名称） |
| `list_consumables` | `{home_id?}` | 耗材数组（含 `home_id`） |
| `statistics` | `{did, key, data_type, limit, time_start, time_end}`，或 `{params: [...]}` 批量 | 聚合统计结果 |
| `device_data` | `{did, key, type, limit, time_start, time_end}` | 原始属性历史 |
| `device_info` | `{device}` | 型号 + 属性 / 动作规格 |
| `get_prop` | `{device, prop}` | `{value}` |
| `get_props` | `{device, props: [...]}` | `{values: {name: value}, errors: {name: message}}`，自动按 150 个分块 |
| `set_prop` | `{device, prop, value}` | `{code, accepted}` |
| `set_props` | `{device, values: {name: value, ...}}` | `{values, errors}`，批量写入 |
| `run_action` | `{device, action, params?}` | `{code, accepted, out?}` |
| `spec` | `{spec_type}` | 解析后的规格 |

`device_info` 与 `spec` 返回的每个属性都带 `service` 和 `{siid, piid}`；每个动作带
`service`、`{siid, aiid}` 以及解析后的 `in` / `out` 参数名。这样同名属性可以按服务区分，
例如音箱的 `speaker` 静音与 `microphone` 静音；需要参数的动作也能知道该传哪些字段。
`run_action` 的 `params` 既可以传数组（作为 `value`，例如
`["要播报的文字"]`），也可以传对象（合并进请求）。数组参数默认沿用上游的 `value`
字段；若云端返回 `025` / `035` 参数类错误，会自动改用 MIoT 规范的 `in` 重试一次。

云端按**位置**解析动作参数，所以对象形式会被按 `in` 的声明顺序重建成位置数组再发送——
macOS 菜单栏的「播放文本」正是靠这条修好的：Swift 绑定传的是
`{"text-content": "asd"}`，平铺进请求后云端看到 0 个参数，报
`-704220025 Action 参数个数不匹配`。重建只在参数构成声明顺序的前缀时发生
（尾部可选参数可以省略，中间不能有空位），未声明的额外字段会原样保留。
数组形式仍先发 `value`，被云端拒绝时再改用 `in` 重试一次。
带出参的动作会把小米返回的 `out` 一并带回（如电视 `message-router post` 的文字指令响应）。

`statistics` 的 `key` 是小米侧的「统计上报字段名」：多数型号是 `siid.piid`，
部分型号（如 `chuangmi.plug.212a01`）要求 `prop.siid.piid`。核心在收到
`code: -8` 时会自动互换这两种写法重试一次。统计接口只对米家配置过统计的
型号开放，未开放时返回 `code: -8`。

`device_data` 对应云端 `user/get_user_device_data`，返回原始上报点，适合温度、
湿度、亮度、功率等任意数值属性；`key` 使用 `siid.piid`，`type` 通常为 `prop`。
单次最多返回 1000 个点，时间范围较大时需要分页。

`device` 可以是 `did`，也可以是唯一的设备名；重名时会报错并列出候选 `did`。

## 绑定

### Rust

核心同时以 `rlib` 形式提供，Rust 项目可以直接调用，不必经过 C 字符串：

```toml
[dependencies]
mijia = { package = "mijia-core", path = "path/to/mijia-api-rust" }
```

```rust
use mijia::Mijia;

let mijia = Mijia::new(Some("auth.json")).unwrap();
let devices = mijia.call("list_devices", &serde_json::json!({})).unwrap();
```

`Mijia` 内部用 `Mutex` 串行化请求，可以直接放进 `Arc` 共享。

### Python

```bash
cd bindings/python
python3 cli.py login                  # 首次：打印二维码链接，手机米家 APP 扫码
python3 cli.py list
python3 cli.py get 温湿度计 temperature
python3 cli.py set 客厅灯 on false
python3 cli.py info 客厅灯
python3 cli.py scenes
python3 cli.py consumables              # 耗材（滤芯 / 电池等）
python3 cli.py stats 米家插座 power-consumption --days 90   # 统计，可传属性名或 siid.piid
python3 cli.py history 温湿度计 temperature --days 7         # 原始历史，任意数值属性
python3 cli.py raw build_info           # 查看 ABI / 上游 commit
```

作为库使用：

```python
from mijia import Mijia

with Mijia() as m:                    # 走 MIJIA_AUTH / 默认路径
    devices = m.call("list_devices")
    print(m.call("get_prop", device="温湿度计", prop="temperature"))
```

默认加载 `target/release/` 下的动态库（macOS `libmijia.dylib` / Linux `libmijia.so` /
Windows `mijia.dll`）。使用分发包时指定 `MIJIA_LIB`：

```bash
MIJIA_LIB=/path/to/libmijia.dylib python3 bindings/python/cli.py raw ping '{}'
```

也可以 `Mijia(auth_path, lib_path="/path/to/libmijia.so")`。

### Node

```bash
cd bindings/node
npm i
node demo.js
```

与 Python 相同，默认加载 `target/release/` 下的动态库；用 `MIJIA_LIB` 指向分发包中的
`libmijia.dylib` / `libmijia.so` / `mijia.dll`。

### C

```bash
clang -O2 -I include bindings/c/demo.c -L target/release -lmijia -o /tmp/mijia_demo
DYLD_LIBRARY_PATH=target/release /tmp/mijia_demo "$MIJIA_AUTH" ping '{}'
```

分发包里按平台选用：

| 平台 | 动态库（运行时加载） | 静态库 / 导入库（编译链接） |
| --- | --- | --- |
| macOS | `lib/libmijia.dylib` | `lib/libmijia.a` |
| Linux | `lib/<arch>/libmijia.so` | `lib/<arch>/libmijia.a` |
| Windows | `lib/mijia.dll` | `lib/libmijia.dll.a`（GNU）、`lib/mijia.dll.lib` / `lib/mijia.lib`（MSVC） |

macOS 用 `DYLD_LIBRARY_PATH`、Linux 用 `LD_LIBRARY_PATH`、Windows 把 `mijia.dll`
放到可执行文件同目录或 `PATH` 中即可；静态链接则加 `include/mijia.h` 与对应 `.a`。

### Android

`tools/package.sh --targets android` 产出 `jniLibs/<abi>/libmijiajni.so`（JNI shim）
与 `jniLibs/<abi>/libmijia.so`（Rust 核心，共享同一份实现），以及 Kotlin 源码
`kotlin/io/github/lovexiaov/mijia/MijiaClient.kt`。两个 `.so` 需一起拷贝。详见
[`bindings/android/README.md`](bindings/android/README.md)。

```kotlin
val mijia = MijiaClient.open(context.filesDir.resolve("auth.json"))

val devices = mijia.listDevices()
val temperature = mijia.getProp("温湿度计", "temperature")
mijia.setProp("客厅灯", "on", true)
mijia.close()
```

JNI shim 用标准 UTF-8 转换（而非 Modified UTF-8），中文设备名和 emoji 都能正确往返。

### iOS

`tools/package.sh --targets ios` 产出 `MijiaCore.xcframework`（含 `module.modulemap`）
和一个可直接加入 Xcode / SwiftPM 的 `swift/` 本地包。详见
[`bindings/ios/README.md`](bindings/ios/README.md)。

```swift
import Mijia

let mijia = try MijiaClient(authPath: authFile.path)
let devices = try mijia.listDevices()
let temperature = try mijia.getProp(device: "温湿度计", prop: "temperature")
try mijia.setProp(device: "客厅灯", prop: "on", value: true)
```

详细使用说明与各库文件职责见 [`bindings/android/README.md`](bindings/android/README.md)
与 [`bindings/ios/README.md`](bindings/ios/README.md)。

### Web 示例

`example/` 是一个 axum 控制台，演示 Rust 直接调用核心库：

```bash
cargo run -p mijia-web -- /path/to/auth.json
# 打开 http://127.0.0.1:8787
```

也可以用仓库根目录的启动脚本，自动处理编译、凭证和端口：

```bash
./start.sh                 # 自动选择凭证，release 启动
./start.sh --dry-run       # 试运行：不向真实设备写入
./start.sh --restart       # 停掉当前端口的旧实例再启动
./start.sh --help
```

脚本会按 `--auth` / `MIJIA_AUTH` → `./auth.json` → `../mijia/poc/auth.json` →
`~/.config/mijia-api/auth.json` 的顺序查找凭证；源码或前端资源比二进制新时自动重新编译。
`--no-build` 直接运行已有二进制，`--build` 强制重建，`--open` 启动后打开浏览器。

支持按房间分组的设备卡片、搜索、场景执行、属性读写与动作调用。详情页会按设备类型
（灯、开关、插座、温湿度计、空调、油烟机、空气炸锅、体重秤、音箱、电视、门铃等）
选择不同模板，并依据设备实际属性动态生成控制项；未知类型回退到通用模板。
音箱模板会区分扬声器与麦克风静音，提供唤醒、播放控制、电台 / 音乐、
文字播报与自然语言指令输入。
对设备实际上报过的数值属性（温度、湿度、亮度、功率等），详情页还提供
24 小时 / 7 天 / 30 天 / 90 天的历史曲线；耗电量优先使用米家日统计，
其余属性读取原始上报记录。
后端使用 `tower-http` 提供压缩、超时、panic 捕获、请求日志与安全响应头，
并支持优雅退出；`/api` 返回接口索引，未知接口统一返回 JSON 404。
支持 `#device=<did>` 深链与浏览器前进 / 后退。默认只监听 `127.0.0.1`，示例本身没有鉴权，
不要直接暴露到公网。详见 [`example/README.md`](example/README.md)。

#### AI 助手（自然语言控制）

控制台顶栏的「AI 助手」按钮会打开右侧对话抽屉（深链 `#assistant`），可以用自然语言
查询设备、读写属性和运行场景。后端是 `POST /api/chat`，把模型与设备工具之间的多轮
调用封装成一个无状态端点：浏览器回传完整对话历史，服务端执行工具调用循环
（工具调用轨迹会原样展示在对话里）。

后端使用 OpenAI 兼容的 `/chat/completions` 协议，任意兼容服务都能接（OpenAI、通义千问、
Kimi、DeepSeek、Ollama、vLLM 等）。可以在 AI 助手抽屉右上角的设置面板里选择 provider
预设、填写 Key 并立即生效（配置保存在凭证同级的 `ai-config.json`，权限 600，接口只返回脱敏 Key）；
也可以用环境变量作初始/回退配置：

```bash
export LLM_API_KEY=sk-...             # 必填，否则 /api/chat 返回 400
export LLM_BASE_URL=https://api.openai.com/v1  # 可选，OpenAI 兼容端点，默认 DeepSeek
export LLM_MODEL=gpt-4o-mini          # 可选，默认 deepseek-flash
export MIJIA_AI_ALLOW_WRITE_KINDS=plug  # 可选，限制写操作设备类型（逗号分隔）
./start.sh --dry-run                  # 首次体验强烈建议：写操作只模拟、不下发
```

例如接本地 Ollama：`LLM_API_KEY=ollama LLM_BASE_URL=http://localhost:11434/v1 LLM_MODEL=qwen2.5`。
`MIJIA_AI_CONFIG` 可指定配置文件路径。旧的 `DEEPSEEK_*` 变量仍作为回退兼容，但建议改用通用名。
配置文件优先级高于环境变量；点「恢复环境变量」会删除配置文件回到环境变量配置。

安全设计：

- 试运行模式下所有写操作返回模拟结果，不会真动设备；真实模式下写操作必须经用户在
  抽屉里点「确认执行」才会下发，点「取消」会通知模型并终止执行。
- `MIJIA_AI_ALLOW_WRITE_KINDS` 可把写操作限制在指定设备类型（如仅 `plug` 插座）；
  不设置则不做类型限制，其他类型仍可查询。
- 模型最多执行 6 轮工具调用，避免异常情况下反复调用；工具参数里的设备名由后端
  对照设备清单解析，写操作按设备类型做白名单校验。
- 对话历史保存在浏览器 localStorage，示例服务没有鉴权，请勿暴露到公网。

### macOS 菜单栏应用

`example/menubar/` 是一个原生 SwiftUI 菜单栏应用：点状态栏图标弹出面板，
设备列表、属性控制、场景、扫码登录和日志全部用 SwiftUI 实现。它不重复实现协议，
直接链接 Rust 核心的 C ABI（静态库），没有本地服务、端口或子进程。

```bash
cd example/menubar
./make-app.sh --open        # 编译 Rust 静态库 + Swift，产出并打开 dist/MijiaMenuBar.app
```

凭证查找顺序与 `start.sh` 一致，也可以用
`defaults write dev.mijia.menubar authPath /path/to/auth.json` 固定。Web 控制台
仍然可以用 `./start.sh` 单独启动。详见
[`example/menubar/README.md`](example/menubar/README.md)。

## 构建

```bash
./tools/build.sh            # release 构建 + macOS 修补 + dlopen 自检
cargo test --release        # 金标准向量
```

`tools/build.sh` 做的事：

1. `cargo build --release`
2. macOS：`codesign --remove-signature`
3. `tools/fix_macho_align.py`：把字符串池前插 4 字节对齐
4. `codesign -f -s -`：重新 ad-hoc 签名
5. 用 `ctypes` 实际 `dlopen` 一次，确认 ABI 可加载

### macOS 27 的坑

新版 `ld64`（`ld-27106`）生成 `LC_SYMTAB.stroff` 时只保证 **4 字节对齐**，而 macOS 27 的 dyld
会直接拒绝加载：

```
mis-aligned LINKEDIT string pool, fileOffset=0x00265F2C
```

试过无效的方案：`-no_fixup_chains`、`strip=symbols`、`-ld_classic`、`-no_function_starts`、
`-dead_strip`（`stroff % 8` 仍然是 4）。

有效方案：在字符串池前插入 4 字节零填充，并把所有 `>= stroff` 的偏移整体 +4：

- `LC_SYMTAB.stroff`
- `__LINKEDIT` 的 `filesize` / `vmsize`
- `LC_CODE_SIGNATURE` / `LC_FUNCTION_STARTS` / `LC_DYLD_*` 等 `dataoff`
- `LC_DYSYMTAB` 的各表偏移

然后重新签名。符号的 `n_strx` 是相对字符串池的偏移，整体平移不会破坏引用。

## 跨平台

核心只依赖 `ureq`(rustls) / `serde_json` / `ring` 等纯 Rust 库，交叉编译不需要系统 OpenSSL。
CI 在 Linux / macOS / Windows 上跑 `fmt`、`clippy`、`test` 与 release 构建。

| 目标 | target triple | 备注 |
| --- | --- | --- |
| macOS arm64 | `aarch64-apple-darwin` | 原生 |
| macOS x86_64 | `x86_64-apple-darwin` | `rustup target add` |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | 建议 `cross` 或 zig |
| Linux arm64 | `aarch64-unknown-linux-gnu` | 同上 |
| Windows x64 | `x86_64-pc-windows-msvc` | 产出 `mijia.dll` |
| Android arm64 | `aarch64-linux-android` | 需 NDK，JNI 绑定见 `bindings/android` |
| iOS arm64 | `aarch64-apple-ios` | 静态库 + XCFramework + Swift 绑定见 `bindings/ios` |

```bash
rustup target add x86_64-apple-darwin
cargo build --release --target x86_64-apple-darwin
```

## 打包

一条命令构建各平台产物：

```bash
./tools/package.sh                      # 当前环境可构建的所有平台
./tools/package.sh --targets macos,ios  # 只打包指定平台
TARGETS=android ./tools/package.sh      # 也可以用环境变量
```

产物在 `dist/`，每个平台一个 `tar.xz`（`COMPRESS=gz` 时为 `tar.gz`），内含 `include/mijia.h`、`VERSION` 与对应平台的库文件。默认剔除 bitcode、DWARF 与本地符号，只保留 C ABI 导出符号；`xz` 压缩比 `gzip` 再省约一半，解压稍慢：

### 每个平台该用哪个 lib

| 平台 | 文件 | 用途与用法 |
| --- | --- | --- |
| macOS | `lib/libmijia.dylib` | **动态库（推荐）**：arm64 + x86_64 通用，`ctypes` / `koffi` / C `-lmijia` 直接加载；放到可执行文件旁或设 `DYLD_LIBRARY_PATH` |
| macOS | `lib/libmijia.a` | 静态库：C / Swift 链接进可执行文件时用，加 `-I include`；已去 bitcode/DWARF |
| iOS | `swift/Artifacts/MijiaCore.xcframework` | **唯一需要的库**：静态 XCFramework（device arm64 + simulator arm64/x86_64），含 `module.modulemap`；SwiftPM 引 `swift/` 或 Xcode 拖入并选 *Do Not Embed*，不要用 `libmijia.a` 手工链接 |
| Android | `jniLibs/<abi>/libmijia.so` | **Rust 核心（C ABI）**：必须放进 `jniLibs/<abi>/`，供 `libmijiajni.so` 加载；也可被自写 JNI 直接 `dlopen` |
| Android | `jniLibs/<abi>/libmijiajni.so` | **JNI shim（约 6 KB）**：`System.loadLibrary("mijiajni")` 加载它，带 `RUNPATH=$ORIGIN` 从同目录找 `libmijia.so`；两个 `.so` 必须成对拷贝 |
| Linux | `lib/<arch>/libmijia.so` | **动态库（推荐）**：glibc 2.17，`ctypes` / `koffi` / C `-lmijia` 加载；运行时设 `LD_LIBRARY_PATH` 或放系统库路径 |
| Linux | `lib/<arch>/libmijia.a` | 静态库：C / Rust 静态链接，加 `-I include` |
| Windows | `lib/mijia.dll` | **动态库（推荐）**：`ctypes` / `koffi` / C 运行时加载；放到 exe 同目录或 `PATH` |
| Windows | `lib/libmijia.dll.a` / `lib/mijia.dll.lib` / `lib/mijia.lib` | 导入库 / 静态库：GNU 用 `.dll.a`，MSVC 用 `.dll.lib`（导入）或 `.lib`（静态），配 `include/mijia.h` |

所有动态库只导出 5 个 C ABI 符号（`mijia_abi_version` / `mijia_new` / `mijia_call` /
`mijia_free` / `mijia_free_string`）；Android 的 `libmijiajni.so` 另导出 4 个 JNI 入口。

| 包 | 内容 | 所需工具链 |
| --- | --- | --- |
| `mijia-core-<v>-macos-universal.tar.xz` | `libmijia.dylib`（arm64 + x86_64）、`libmijia.a` | macOS + Xcode |
| `mijia-core-<v>-ios.tar.xz` | `swift/`（SwiftPM 包，内含 `MijiaCore.xcframework`，device + simulator） | macOS + Xcode |
| `mijia-core-<v>-android.tar.xz` | `jniLibs/{arm64-v8a,armeabi-v7a,x86,x86_64}/{libmijiajni,libmijia}.so`、Kotlin 源码 | Android NDK |
| `mijia-core-<v>-linux.tar.xz` | `lib/{x86_64,aarch64}/libmijia.{so,a}`（glibc 2.17） | Linux 主机，或 `cargo-zigbuild` + `zig` |
| `mijia-core-<v>-windows-x86_64-<abi>.tar.xz` | `mijia.dll` + 导入库 + `mijia.lib`，`<abi>` 为 `msvc` 或 `gnu` | Windows 主机 / `cargo-xwin`（MSVC）、`mingw-w64`（GNU） |

- 同时生成 `dist/SHA256SUMS`。
- 缺工具链的平台会**明确 skip 并打印原因**，不会产出半成品。
- Windows 分两种 ABI：CI 的 Windows runner 产出 `msvc`；本地用 mingw-w64 产出 `gnu`。
  DLL 都可被 Python `ctypes` / Node `koffi` 直接加载；MSVC 的 C/C++ 工程建议用 `msvc` 包。
- macOS 的 dylib 会先做逐架构对齐修补再 `lipo`，合并后重新签名。
- Android 的 `libmijiajni.so` 动态链接同目录的 `libmijia.so`（`$ORIGIN`），避免每个 ABI
  重复打包 Rust 核心；arm64 / x86_64 使用 16 KB 页对齐，满足 Android 15+ 要求。
- iOS 的 XCFramework 内嵌 `module.modulemap`，`swift/` 里是可直接引用的本地 SwiftPM 包；不再额外复制 `ios/lib/*.a`。
- 所有静态库与动态库都会 strip 掉 bitcode / DWARF / 本地符号（保留 5 个 `mijia_*` 导出符号）；Android 的 JNI 库额外带 `--gc-sections -s`。

发布时打 tag 即可：

```bash
git tag v0.2.6 && git push origin v0.2.6
```

`.github/workflows/release.yml` 会在 macOS / Linux / Windows 原生 runner 上分别构建，
并把全部产物附加到对应的 GitHub Release。

## 已验证（真实账号）

| 项目 | 结果 |
| --- | --- |
| 金标准向量 | Rust 与 Python 逐字节一致 |
| 设备列表 | 13 台，含家庭 / 房间归属 |
| 读属性 | 温湿度计 `temperature=26.2`、`relative_humidity=32.1` |
| 写属性 | 客厅灯 `on` false → true，回读一致（`code=1` 网关已接收） |
| 耗材列表 | 温湿度计剩余电量 50 |
| 统计接口 | 米家插座 `prop.5.1` 日/周/月统计返回真实数据（该型号不支持 `stat_hour_v3`） |
| C ABI | Python / Node / C 三种消费者均调用成功 |
| 移动端绑定 | Kotlin 编译通过，JNI 符号与 5 个 C ABI 符号齐全；Swift 对 XCFramework 通过 `swiftc -typecheck` |
| 打包 | macOS universal `dlopen` 通过；iOS XCFramework 含 5 个符号；Android 4 个 ABI；Linux x86_64/aarch64 依赖 glibc 2.17 |

## 运行参数

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MIJIA_AUTH` | `~/.config/mijia-api/auth.json` | 凭证文件或目录 |
| `MIJIA_SLEEP` | `0.5` | 每次设备操作后的等待秒数 |
| `MIJIA_DEVICE_TTL` | `30` | 家庭 / 设备列表缓存秒数；`0` 表示关闭缓存 |
| `MIJIA_CACHE` | `auth.json` 同级 `cache/specs` | 设备规格缓存目录（7 天过期） |
| `MIJIA_DRY_RUN` | `0` | 设为 `1` 时只模拟属性写入、设备动作和场景执行，不向设备下发 |

详情页的批量属性读取会复用设备列表缓存，避免每次请求都重新拉取家庭与设备分页；
写入动作仍即时下发，不受列表缓存影响。

`MIJIA_DRY_RUN=1` 用于调试界面或自动化测试：读取（设备列表、属性、历史）仍正常进行，
写入/动作/场景会直接返回模拟成功，并在响应里带 `"dry_run": true`，不会触达真实设备。

## 已知限制

- 首次登录必须人工扫码（米家没有开放密码登录）。
- 米家插座 `chuangmi.plug.212a01` 的统计接口返回 `code: -8`，属于设备侧限制，与实现无关。
- 属性写入返回 `code=1` 表示「网关已接收指令」，最终状态以回读为准。
- 每次设备操作默认 sleep 0.5s（对齐上游 `mijiaDevice`），可用 `MIJIA_SLEEP` 调整。
- 统计接口需要小米侧为型号开白名单，`data_type` 支持程度因型号而异（米家插座支持日/周/月，不支持小时）；`key` 的 `prop.` 前缀由核心自动兼容。
- MCP server 与日志抽象尚未实现，详见 [`UPSTREAM.md`](UPSTREAM.md#未移植的部分)。

## 贡献

欢迎 issue 与 PR，请先阅读 [`CONTRIBUTING.md`](CONTRIBUTING.md) 与
[`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)。

## 安全

凭证（`auth.json`）可直接控制账号下的真实设备。请勿提交或公开任何令牌，
漏洞请通过 [私密渠道](SECURITY.md) 报告。

## 许可证

[GPL-3.0-or-later](LICENSE)。本项目是 [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api)
（GPL-3.0-or-later）的协议移植实现，属于衍生作品，沿用同一许可证。

## 项目信息

| 项目 | 信息 |
| --- | --- |
| 仓库 | [lovexiaov/mijia-api-rust](https://github.com/lovexiaov/mijia-api-rust) |
| 问题反馈 | [GitHub Issues](https://github.com/lovexiaov/mijia-api-rust/issues) |
| 当前版本 | `0.2.6`（早期版本，接口仍可能调整） |
| 上游参考 | [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) `5.0.0` @ `2cc61f2` |
| C ABI | v1，5 个导出符号 |
| 发布产物 | [GitHub Releases](https://github.com/lovexiaov/mijia-api-rust/releases) |
| 许可证 | [GPL-3.0-or-later](LICENSE) |

## 致谢

本项目的协议实现、设备适配和错误码整理参考了以下项目与资料：

- [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api)：协议实现与文档的主要参考，
  本项目是其 Rust 移植实现。
- [`XiaoMi/ha_xiaomi_home`](https://github.com/XiaoMi/ha_xiaomi_home)：小米官方
  Home Assistant 集成；批量属性读取、动作 `in` 参数、MIoT 错误码表、spec 覆盖机制，
  以及本地 LAN / MQTT 推送设计均参考了该项目。
- [`al-one/hass-xiaomi-miot`](https://github.com/al-one/hass-xiaomi-miot)：社区集成；
  错误码后缀映射、spec 缓存与双源回退、按型号差异处理，以及电视 / 音箱的适配思路
  参考了该项目。
- [miot-spec.org](https://miot-spec.org)：设备规格数据；本项目同时使用
  [spec.miot-spec.com](https://spec.miot-spec.com) 作为备用源。
- [Home Assistant](https://www.home-assistant.io/)：设备实体抽象与交互方式参考。
- 依赖与工具：`ureq`、`rustls`、`serde` / `serde_json`、`chrono`、`axum`、`tokio`、
  `koffi`，以及 GitHub Actions 与各平台原生工具链。
