# mijia-web

一个不依赖前端框架的米家 Web 控制台，用来演示如何在 Rust 里消费 `mijia-core`。

- 后端：`axum` + `tokio`，直接调用 `mijia_core::Mijia` 的 Rust API。
- 前端：一个内嵌的 HTML 页面，原生 JS，无 CDN、无构建步骤。
- 协议、登录、签名、设备语义全部由核心库负责，示例只做 HTTP 映射。

## 运行

```bash
# 在仓库根目录
cargo run -p mijia-web -- /path/to/auth.json

# 或者用环境变量
MIJIA_AUTH=/path/to/auth.json cargo run -p mijia-web

# 监听所有网卡（注意安全）
MIJIA_WEB_ADDR=0.0.0.0:8787 cargo run -p mijia-web
```

打开 <http://127.0.0.1:8787>。

凭证解析顺序：命令行参数 → `MIJIA_AUTH` → 当前目录 `auth.json` → 核心默认路径
`~/.config/mijia-api/auth.json`。首次使用先运行 `bindings/python/cli.py login` 扫码。

其他环境变量：`MIJIA_SLEEP`（设备操作间隔，默认 `0.5` 秒）。

## 功能

- 左侧设备列表：按名称 / 型号 / 房间搜索，显示在线状态。
- 设备面板：读取设备规格，列出全部属性。
  - `r` 属性可单独读取，也可一次读取所有可读写属性。
  - `w` 属性按类型渲染输入控件：开关、数字（带范围）、枚举、文本。
  - 灯具提供「开灯 / 关灯」和亮度滑杆。
- 动作：执行设备支持的 action。
- 场景：一键执行米家手动场景。

## HTTP 接口

所有接口返回 JSON；失败时返回 `400` + `{"error": "..."}`。

| 方法 | 路径 | 对应核心方法 |
| --- | --- | --- |
| `GET` | `/api/health` | `build_info` + `available` |
| `GET` | `/api/devices` | `list_devices`（已裁剪为 UI 需要的字段） |
| `GET` | `/api/devices/{device}` | `device_info` |
| `GET` | `/api/devices/{device}/props/{prop}` | `get_prop` |
| `PUT` | `/api/devices/{device}/props/{prop}` | `set_prop`，body `{"value": ...}` |
| `POST` | `/api/devices/{device}/actions/{action}` | `run_action`，body 可选 `{"params": ...}` |
| `GET` | `/api/scenes` | `list_scenes` |
| `POST` | `/api/scenes/{scene}/run` | `run_scene` |

`device` 可以是 `did`，也可以是唯一的设备名。

示例：

```bash
curl http://127.0.0.1:8787/api/devices | jq '.[].name'
curl -X PUT http://127.0.0.1:8787/api/devices/主卧灯/props/brightness \
  -H 'content-type: application/json' -d '{"value": 50}'
```

## 实现说明

- `Mijia::call` 是同步的（核心内部用 `ureq`），HTTP handler 里通过
  `tokio::task::spawn_blocking` 调用，避免阻塞异步 runtime。
- 核心用 `Mutex<Client>` 串行化请求，因此 `Arc<Mijia>` 可以安全共享。
- `/api/devices` 只返回 `did` / 名称 / 型号 / 在线状态 / 房间，不把原始记录里的
  `token`、`mac` 等字段透给浏览器。
- 默认只监听 `127.0.0.1`。这个示例没有任何鉴权，**不要直接暴露到公网**。
