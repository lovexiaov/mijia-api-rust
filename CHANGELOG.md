# Changelog

本项目遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [Unreleased]

## [0.2.6] - 2026-12-26

### Changed

- 发布库瘦身：`opt-level = "z"` + `strip = "symbols"`，移除 Apple bitcode / DWARF /
  本地符号，只保留 5 个 C ABI 导出符号（Apple 静态库单独用 `opt-level = 3` 以获得更小体积）。
- Android JNI shim（`libmijiajni.so`，约 6 KB）改为动态链接同目录的 `libmijia.so`
  （`RUNPATH=$ORIGIN`），不再每个 ABI 静态重复一份 Rust 核心；使用时两个 `.so` 需一起拷贝。
- 分发包去掉 iOS 的重复静态库副本与空目录，默认改用 `tar.xz` 压缩
  （`COMPRESS=gz` 可切回 gzip）；五个平台真实库总量约 111 MB → 89 MB，压缩包 25 MB → 17.6 MB。
- Web 控制台新增 AI 助手（OpenAI 兼容 tool-calling，写操作二次确认）、menubar 应用图标
  与相关示例资源更新。

### Documentation

- README 新增「每个平台该用哪个 lib」对照表，以及 Python / Node / C 加载分发包的方法。
- `bindings/android/README.md` 说明双 `.so` 加载机制与自写 JNI 的用法；
  `bindings/ios/README.md` 移除已不存在的 `lib/libmijia-ios-*.a` 路径。

## [0.2.5] - 2026-12-16

### Added

- Web 控制台新增 OpenAPI 3.1 文档：`/openapi.json` 提供机器可读的接口规范，
  `/docs` 提供可交互的 Swagger UI。规范由现有 handler 上的 utoipa 注解生成，
  路径统一带 `/api` 前缀，可直接在 UI 中试调；`/api` 索引也改为从规范生成，
  不再手写列表，避免与实际路由漂移。仅 Web 层依赖（utoipa 作用域在 mijia-web），
  发布的动态库 / lib 包不受影响。

## [0.2.4] - 2026-12-12

### Fixed

- `run_action` 用对象形式传参时（如 Swift 绑定的 `{"text-content": "asd"}`），
  云端按位置解析参数会报 `-704220025 Action 参数个数不匹配`：平铺进请求的键不构成
  位置参数，设备看到 0 个参数。现在对象参数会直接按 MIoT spec 声明的 `in` 顺序
  重建成位置数组发送，不再先发一次注定失败的请求。修复 macOS 菜单栏「播放文本」
  执行失败的问题。重建只在参数构成声明顺序的前缀时发生（尾部可选参数可省略，
  中间不能有空位），未声明的额外字段原样保留；数组参数行为不变。

### Changed

- CI / Release 的 macOS runner 由 `macos-latest` 固定为 `macos-15`，避免镜像轮换期间
  runner 排队超时导致流水线被取消。

## [0.2.3] - 2026-12-08

### Fixed

- 登录可用性探测不再把网络抖动误判为凭证失效：超时 / DNS / 连接失败 / 5xx 会沿用上次的
  可用状态，只有明确的鉴权失败（401 / 403 / 登录过期等）才判定为未登录；失效状态的缓存
  从 60 秒缩短到 10 秒，恢复更快。修复「点扫码登录却提示凭证仍然有效、重开又正常」的问题。
- macOS 菜单栏扫码登录不再在约 75 秒后停止轮询：现在持续等待二维码有效期（约 2 分钟），
  过期后隐藏二维码并提示刷新；登录成功后立即关闭登录面板并刷新设备列表。
- 扫码登录回调会携带 `lp` 长轮询阶段建立的服务端 Cookie，并检查回调 HTTP 状态，
  兼容需要会话 Cookie 才能完成登录的账号服务。

## [0.2.2] - 2026-12-06

### Added

- 核心新增 `get_props` 批量属性读取，自动按 150 个分块；Web 详情页改用
  `GET /api/devices/{device}/props?names=...`，把原来逐个属性的云端往返合并为一次请求，
  单个属性失败时仍按 `values` / `errors` 分别返回。
- 核心新增 `set_props` 批量写入；空调模板增加「制冷 26° / 除湿 24° / 睡眠 27°」
  快捷预设，一次下发电源、模式、温度与风速。
- 详情页显示本次刷新的请求数与耗时；家庭 / 设备列表默认缓存 30 秒
  （`MIJIA_DEVICE_TTL`，`0` 关闭），进一步减少重复的设备列表分页请求。
- 新增 `MIJIA_DRY_RUN=1` 试运行模式：属性写入、设备动作和场景执行只返回模拟成功
  （`dry_run: true`），不会向真实设备下发；读取不受影响。
- 新增 `start.sh`：自动解析凭证、按需编译、支持 `--dry-run` / `--restart` / `--open`。
- 新增 `example/menubar/` macOS 菜单栏应用：原生 SwiftUI 面板，直接链接 Rust
  核心的 C ABI（无本地服务、端口或子进程），提供设备控制、场景、扫码登录、试运行和日志。
- iOS Swift 绑定新增 `MijiaClient.callData`，让调用方可以直接把 JSON 响应解码成
  自己的 `Codable` 类型，省掉一次 `JSONSerialization`。
- 设备规格缓存落盘到 `auth.json` 同级 `cache/specs`（可用 `MIJIA_CACHE` 指定），
  7 天过期；`miot-spec.org` 不可用时自动切换 `spec.miot-spec.com`，两者都失败时回退到过期缓存。

### Fixed

- MIoT 错误码按 `-70xxxxYYY` 的后三位兜底翻译，未在精确表中列出的服务前缀也能得到
  「设备离线 / 不可读 / 不可写 / 参数错误 / 操作超时」等明确原因，而不是统一显示「未知错误」。
- `run_action` 数组参数仍以 `value` 为主；遇到 `025` / `035` 参数类错误时自动改用
  MIoT 规范的 `in` 重试一次，兼容不同云端实现。

## [0.2.1] - 2026-12-03

### Added

- `example/` 扫码登录：新增 `POST /api/login/begin` 与 `POST /api/login/poll`，
  凭证不可用时右上角出现「登录」按钮，弹窗展示二维码并自动轮询，登录成功后刷新设备列表。
- `example/` 电视模板：新增信号源（TV / DTMB / AV / HDMI）、播放 / 暂停、
  音量加减、设置键与「文字指令」面板，可通过 `message-router post` 发送
  「播放《…》/ 熄屏」等文本并显示电视返回的 `out`。
- `example/` 空调模板：新增目标湿度、摆风角度、辅热 / 干燥、AI 控温 / AI 睡眠、
  屏显与提示音开关，并补充室外温度与累计耗电读数。
- `example/` 油烟机模板：新增照明开关，延时关机改为可调滑杆与常用档位。
- `example/` 门铃模板：状态行常驻显示并提供「刷新状态」，避免云端暂未上报时整张卡片空白。

### Fixed

- HTTP 客户端启用 gzip 解压，修复请求带 `Accept-Encoding: gzip` 时二维码登录响应
  无法解析、错误信息退化为 `null` 的问题；FFI 错误字符串也会先去掉 NUL 字节。
- `build_info` 与 `/api/health` 的 `version` 改为读取 Cargo 包版本；此前硬编码为
  `0.1.0`，导致 `0.2.0` 产物仍显示旧版本。
- `run_action` 现在会带回小米响应的 `out`，电视 / 音箱等带出参的动作可以展示执行结果。
- 音箱文字播报与自然语言指令改用位置参数数组（`value`）发送，避免把参数名 `in`
  误当成小米接口字段。
- 电池类设备读取超时（`-704083036`）会给出明确提示；门铃「刷新状态」显示刷新进度，
  部分属性超时时说明更新成功率，提醒稍后再试。

## [0.2.0] - 2026-12-02

### Added

- `list_consumables`：耗材列表，对应上游 `get_consumable_items`。
- `statistics`：设备统计，对应上游 `get_statistics`，支持单条与批量查询。
- Python CLI 新增 `consumables` 与 `stats` 子命令；`stats` 的 `key` 可直接传属性名。
- `tools/package.sh`：一条命令打包 macOS（universal）、iOS（XCFramework）、
  Android（4 ABI）、Linux（x86_64/aarch64）、Windows（x86_64）。
- Android 绑定：Kotlin `MijiaClient` + C JNI shim，打包为 `libmijiajni.so`（4 ABI），
  字符串按标准 UTF-8 转换，支持 CJK 与 emoji。
- iOS 绑定：Swift `MijiaClient` + `module.modulemap`，XCFramework 附带可直接引用的
  本地 SwiftPM 包。
- Rust API：核心同时产出 `rlib`，新增 `mijia::Mijia` 安全封装（JSON 进 / JSON 出）。
- `example/`：axum Web 控制台，支持设备搜索、属性读写、动作与场景执行。
  前端升级为 app 式界面：按房间分组、按设备类型选择模板、依据实际属性生成控制项，
  支持 `#device=<did>` 深链、渐进式读取与服务端值缓存（`kind` / `state` / `values`），
  静态资源拆分为 `/assets/` 下的原生 ES Modules。
- `example/` 历史数据：新增 `device_data`（云端 `user/get_user_device_data`）与
  `GET /api/devices/{device}/history`，详情页提供可折叠历史曲线，支持 24 小时 /
  7 天 / 30 天 / 90 天。温度、湿度、亮度、功率等任意数值属性使用原始上报点并按
  1000 条/页自动翻页；耗电量等能源属性优先使用日统计，失败时回退原始记录。
  自动解析 `siid.piid`、归一化聚合值，并为无记录/离线设备给出明确提示。
- `example/` 音箱模板：区分 `speaker` / `microphone` 静音，提供唤醒、音量、
  播放 / 暂停 / 结束 / 上一首 / 下一首、电台 / 音乐、文字播报与自然语言指令。
  规格解析新增 `service` 元数据与动作 `in` / `out` 参数名（去重后解析为最终属性名）。
- `example/` HTTP 层：路由拆分为 `state` / `api` / `assets` / `kind` 模块，
  使用 `tower-http` 增加压缩、超时、panic 捕获、请求追踪与安全响应头，
  支持 SIGTERM / Ctrl+C 优雅退出、64 KiB 请求体上限、`/api` 索引与 JSON 404。
- `.github/workflows/release.yml`：打 tag 后在各原生 runner 构建并发布产物。

### Fixed

- 统计接口自动兼容 `siid.piid` / `prop.siid.piid` 两种 key 写法，
  修复 `chuangmi.plug.212a01` 等型号返回 `code: -8 invalid params` 的问题。
- 修复部分型号（如 `xiaomi.wifispeaker.l05c`）读不到 `playing-state` 时主播放按钮
  无效的问题：没有播放证据时改用 `play-music` 启动，本地暂停后再按播放用 `play`
  继续；`stop` 返回 `-704220008` 时自动回退到暂停。
- 音箱静音状态更明显：静音时显示提示条、主状态改为「已静音」，播放 / 播报 /
  电台 / 音乐前会自动取消扬声器静音，避免出现「点了播放却没声音」。

## [0.1.0] - 2026-11-29

首个可用版本。协议逻辑对应上游
[`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) `2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1`（5.0.0）。

### Added

- Rust 协议核心：RC4 / SHA1 / SHA256 签名、nonce、表单编码，含与 Python 逐字节一致的金标准向量测试。
- 登录：二维码登录（`login_begin` / `login_poll`）、Token 自动刷新、凭证落盘。
- 数据接口：家庭、房间、设备（含共享设备）、场景、miot-spec 规格解析。
- 设备操作：属性读写、动作调用，含类型强制、范围校验与错误码翻译。
- 稳定的 C ABI（`mijia_abi_version` / `mijia_new` / `mijia_call` / `mijia_free` / `mijia_free_string`），JSON 进出。
- 绑定：Python（ctypes + CLI）、Node（koffi）、C（原生 demo）。
- `build_info` 方法，运行时返回上游仓库、commit 与版本。
- macOS 27 工具链兼容：修复 `ld64` 生成的字符串池未对齐导致 `dlopen` 失败的问题。
- 跨平台：Unix 使用 `localtime_r` 读取 DST，Windows 回退为无 DST。

[Unreleased]: https://github.com/lovexiaov/mijia-api-rust/compare/v0.2.6...HEAD
[0.2.6]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.6
[0.2.5]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.5
[0.2.4]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.4
[0.2.3]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.3
[0.2.2]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.2
[0.2.1]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.1
[0.2.0]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.2.0
[0.1.0]: https://github.com/lovexiaov/mijia-api-rust/releases/tag/v0.1.0
