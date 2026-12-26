# 工作交接文档 · mijia-api-rust

> 交接日期：2026-12-20
> 版本：0.2.6（早期版本，接口仍可能调整）
> 许可证：GPL-3.0-or-later

---

## 1. 项目定位

把米家（米家 API / miot-spec）协议**实现一次**，编译成动态库，通过稳定的 **C ABI（JSON in / JSON out）** 被 Python / Node / C / 任何支持 FFI 的语言调用。

这是本系列的**参考模板**，也是三项目中唯一**真实可用、经真实账号验证**的项目。同系列的另两个项目（`../huawei-api-rust`、`../qihu-api-rust`）沿用本项目的骨架约定。

- 上游对应：[`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) `5.0.0` @ `2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1`
- 方法级映射与差异见 [`UPSTREAM.md`](UPSTREAM.md)，运行时可用 `build_info` 查询。

## 2. 为什么这样设计

- **一份实现，多语言复用**：协议、签名、加解密只在 Rust 里写一次，各语言通过 C ABI 调用。
- **稳定的二进制接口**：只有 5 个导出符号，JSON 进出，升级语言绑定不需要重新编译核心。
- **无系统依赖**：TLS 用 `rustls`，不链接 OpenSSL，交叉编译和分发更简单。
- **可追溯**：上游 commit、方法映射、未移植清单都记录在 `UPSTREAM.md`。

```
各语言绑定 (Python/Node/C/Android/iOS)
        │  C ABI (JSON)
   libmijia.dylib / .so / .dll  ← Rust core
        │  HTTPS (rustls)
        └── 小米云 API
```

## 3. 目录结构

```
src/
  crypto.rs   RC4、SHA1/SHA256 签名、nonce、表单编码（含金标准向量测试）
  auth.rs     auth.json 读写、UA / deviceId / pass_o 生成
  client.rs   HTTP、登录、Token 刷新、家庭 / 设备 / 场景、属性与动作
  spec.rs     miot-spec.org 规格解析与重名去重
  device.rs   设备定位、属性读写、动作调用、类型强制与范围校验
  lib.rs      C ABI 与 JSON 方法分发
include/      mijia.h、module.modulemap（Swift / Clang）
bindings/     python、node、c、android、ios
tools/        build.sh、fix_macho_align.py、package.sh
example/      axum Web 控制台 + menubar（macOS 原生 SwiftUI）
```

## 4. C ABI

```c
uint32_t mijia_abi_version(void);
MijiaCtx *mijia_new(const char *auth_path, char **err_out);
void      mijia_free(MijiaCtx *ctx);
char *mijia_call(MijiaCtx *ctx, const char *method, const char *params_json, char **err_out);
void  mijia_free_string(char *text);
```

- 所有数据用 JSON 传递，错误通过 `err_out` 返回（`NULL` 表示成功）。
- 返回的字符串必须用 `mijia_free_string` 释放；`err_out` 同理。
- 上下文内部用 `Mutex` 保护，跨线程调用安全（串行执行）。
- `auth_path` 可以是文件，也可以是目录（自动拼 `auth.json`）。

## 5. 方法表（dispatch）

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
| `get_props` | `{device, props: [...]}` | `{values, errors}`，自动按 150 个分块 |
| `set_prop` | `{device, prop, value}` | `{code, accepted}` |
| `set_props` | `{device, values: {...}}` | `{values, errors}`，批量写入 |
| `run_action` | `{device, action, params?}` | `{code, accepted, out?}` |
| `spec` | `{spec_type}` | 解析后的规格 |

`device` 可以是 `did`，也可以是唯一的设备名；重名时会报错并列出候选 `did`。

细节要点（完整说明见 README）：

- `device_info` / `spec` 的每个属性带 `service` 与 `{siid, piid}`，动作带 `{siid, aiid}` 与解析后的 `in` / `out`，用于区分同名属性和按名传参。
- `run_action` 的 `params` 支持数组或对象；对象按 MIoT `in` 声明顺序重建成位置数组，云端按位置解析参数。
- `statistics` 的 `key` 多数型号是 `siid.piid`，部分要求 `prop.siid.piid`；核心收到 `code: -8` 会自动互换重试。
- `device_data` 对应云端 `user/get_user_device_data`，`type` 通常为 `prop`，单次最多 1000 个点，大范围需分页。

## 6. 构建与验证（接手后第一步）

```bash
./tools/build.sh          # release 构建 + macOS 修补 + dlopen 自检
cargo test --release      # 金标准向量（与 Python 逐字节一致）
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
```

`tools/build.sh` 在 macOS 上做的事：`cargo build --release` → `codesign --remove-signature` → `tools/fix_macho_align.py`（字符串池前插 4 字节对齐）→ `codesign -f -s -` → 用 `ctypes` 实际 `dlopen` 一次确认 ABI 可加载。

**macOS 27 的坑**：新版 `ld64`（`ld-27106`）生成 `LC_SYMTAB.stroff` 只保证 4 字节对齐，而 macOS 27 的 dyld 会拒绝加载（`mis-aligned LINKEDIT string pool`）。有效方案是字符串池前插 4 字节零填充并平移所有相关偏移，详见 README「macOS 27 的坑」。

## 7. 运行参数

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MIJIA_AUTH` | `~/.config/mijia-api/auth.json` | 凭证文件或目录 |
| `MIJIA_SLEEP` | `0.5` | 每次设备操作后的等待秒数 |
| `MIJIA_DEVICE_TTL` | `30` | 家庭 / 设备列表缓存秒数；`0` 关闭缓存 |
| `MIJIA_CACHE` | `auth.json` 同级 `cache/specs` | 设备规格缓存目录（7 天过期） |
| `MIJIA_DRY_RUN` | `0` | 设为 `1` 只模拟写入 / 动作 / 场景，不下发设备 |

凭证解析顺序：`MIJIA_AUTH` → 当前目录 `auth.json` → `~/.config/mijia-api/auth.json`。也可显式传 `--auth` / `mijia_new(path)`。

Web 控制台 AI 助手相关环境变量（`LLM_API_KEY` / `LLM_BASE_URL` / `LLM_MODEL` / `MIJIA_AI_ALLOW_WRITE_KINDS` / `MIJIA_AI_CONFIG`）见 README「AI 助手」段。

## 8. 已验证（真实账号，来源 README）

| 项目 | 结果 |
| --- | --- |
| 金标准向量 | Rust 与 Python 逐字节一致 |
| 设备列表 | 13 台，含家庭 / 房间归属 |
| 读属性 | 温湿度计 `temperature=26.2`、`relative_humidity=32.1` |
| 写属性 | 客厅灯 `on` false → true，回读一致（`code=1` 网关已接收） |
| 耗材列表 | 温湿度计剩余电量 50 |
| 统计接口 | 米家插座 `prop.5.1` 日/周/月统计返回真实数据 |
| C ABI | Python / Node / C 三种消费者均调用成功 |
| 移动端绑定 | Kotlin 编译通过，JNI 符号齐全；Swift 对 XCFramework 通过 `swiftc -typecheck` |
| 打包 | macOS universal `dlopen` 通过；iOS XCFramework 含 5 个符号；Android 4 个 ABI；Linux 依赖 glibc 2.17 |

## 9. 已知限制

- 首次登录必须人工扫码（米家没有开放密码登录）。
- 米家插座 `chuangmi.plug.212a01` 的统计接口返回 `code: -8`，属设备侧限制。
- 属性写入返回 `code=1` 表示「网关已接收指令」，最终状态以回读为准。
- 每次设备操作默认 sleep 0.5s（对齐上游），可用 `MIJIA_SLEEP` 调整。
- 统计接口需小米侧为型号开白名单，`data_type` 支持程度因型号而异。
- MCP server 与日志抽象尚未实现，见 `UPSTREAM.md`。

## 10. 已知环境问题

1. 本机 `~/.cargo/config` 与 `~/.cargo/config.toml` 同时存在，cargo 打印无害 warning（"both exist, using config"），使用旧的 git 索引配置，覆盖项目 `.cargo/config.toml` 的 TUNA sparse 配置。不影响构建结果。
2. serde 1.0.229 被 yanked：fresh 解析可能失败；现有 `Cargo.lock` 可用。联网首轮解析正常，离线构建用锁文件即可。
3. Node 绑定（koffi）需自行 `npm i koffi`，未复制 `node_modules`。
4. macOS 上未直接运行含 `codesign` 改签的 `tools/build.sh`（破坏性操作），已用等效的 ctypes / C dlopen 验证动态库可加载。

## 11. 安全与合规

- 凭证（`auth.json`）可直接控制账号下的真实设备。请勿提交或公开任何令牌；漏洞通过 [`SECURITY.md`](SECURITY.md) 的私密渠道报告。
- 本项目是 [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api)（GPL-3.0-or-later）的协议移植实现，属衍生作品，沿用同一许可证。
- Web 示例默认只监听 `127.0.0.1`，没有鉴权，不要暴露到公网。

## 12. 系列项目关系

| 项目 | 目录 | 定位 | 状态 |
| --- | --- | --- | --- |
| 米家 | 本目录 | 米家协议核心，C ABI 多语言复用 | 真实可用 |
| 华为 | `../huawei-api-rust` | 华为智慧生活可插拔适配器核心 | experimental，真实登录/MQTT 未实现 |
| 360 | `../qihu-api-rust` | 360 摄像头视频桥接控制面骨架 + 外部脚本 | experimental，未验证真实设备 |

另两个项目沿用本项目的 C ABI / 绑定 / 构建 / 文档骨架，但协议层完全独立（米家靠 MIoT Spec 统一建模；华为靠逐产品适配器；360 是视频面桥接）。改动本项目的骨架约定时，需评估对另两个项目的一致性影响。
