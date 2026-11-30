# mijia-web

一个不依赖前端框架的米家 Web 控制台，用来演示如何在 Rust 里消费 `mijia-core`。

- 后端：`axum` + `tokio`，直接调用 `mijia_core::Mijia` 的 Rust API。
- 前端：原生 ES Modules，无 CDN、无构建步骤；桌面与手机共用一套页面。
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

## 界面

首页按房间分组展示设备卡片，顶部可搜索名称 / 型号 / 房间，也可一键执行米家场景。
点开设备进入详情页；浏览器前进 / 后退可用，地址栏会带上 `#device=<did>`，可以直接分享或收藏。

详情页不是把规格表原样铺开，而是按设备类型选择模板：

| `kind` | 模板内容 |
| --- | --- |
| `light` | 开关、亮度、色温与常用色温预设 |
| `switch` / `plug` | 开关、功率 / 电压 / 电流 / 温度 / 耗电量 |
| `climate-sensor` | 温度、湿度与电量 |
| `air-conditioner` | 开关、目标温度、模式、风速、扫风、节能 / 睡眠 |
| `hood` | 开关、风速、延时关机 |
| `air-fryer` | 状态、目标温度 / 时长、开始 / 暂停 / 继续 / 取消 |
| `scale` | 体重、状态、电量 |
| `speaker` | 开关 / 播放状态、音量、静音、上一首 / 播放 / 暂停 / 下一首 |
| `tv` | 播放状态、音量、静音、方向键与播放键 |
| `doorbell` | 移动侦测、夜视、省电模式 |
| `generic` | 设备信息兜底，属性与动作仍然完整可用 |

模板之外，详情页还会根据设备实际拥有的属性生成「控制 / 状态」列表：`w` 属性渲染为开关、
枚举、数字或文本控件，`r` 属性可以单独读取；命令式或调试属性收进「高级 / 调试属性」。
需要参数才能调用的动作（例如 `seek`、`play-text`、`update-user`）暂不展示，避免调用必然失败。

设备类型来自 MIoT 规格 `spec_type` 的 category，型号只作为兜底；未知类型统一落到 `generic`。
没有 `spec_type` 的设备（例如部分手表的运动数据）会显示「读取设备失败」，但不会影响其他设备。

详情页还会按设备实际拥有的属性展示可折叠的「历史数据」卡片，支持 24 小时 / 7 天 / 30 天，
详见下一节。

## 历史数据

历史数据来自核心的 `statistics` 方法（云端 `/v2/user/statistics`），返回的是按小时或
按天聚合的桶，不是原始采样点：

- 24 小时使用 `stat_hour_v3`，7 天 / 30 天使用 `stat_day_v3`。
- 前端把属性名（如 `power-consumption`）交给 `/api/devices/{device}/stats`，服务端
  用设备信息把名称解析成 `prop.{siid}.{piid}`，并缓存解析结果。
- 如果云端返回 `code: -8`，会去掉 `_v3` 后缀重试一次，兼容旧设备。
- 返回值里的 `"[0]"` 这类字符串会被归一化成数值，再画成 SVG 折线 / 面积图。
- 米家统计接口只对部分设备和属性开放；查不到时卡片显示「该属性暂不支持历史统计」，
  不会留下空白图表。

需要注意：统计接口的可用性由米家云端和设备本身决定，例如本机实测只有部分插座
开放 `power-consumption`，温湿度计的 `temperature` 会直接返回 `invalid params`。

## 数据加载

小米云每次属性读取约 0.5 秒，因此页面采用渐进式加载：

- `/api/devices` 与 `/api/devices/{device}` 会带上服务端内存缓存的最后已知值
  （`state` / `values`），页面先立即绘制，再在后台逐项读取。
- 首页只同步每台设备的一个主属性，按稳定房间顺序串行执行；详情页先读模板需要的属性，
  再补充剩余可见属性。
- 「同步完成」表示本轮已尝试所有设备，即使部分设备没有返回状态；悬停可看到未返回的数量。
- 详情页右上角的「刷新」只刷新当前设备。
- 应用重启后缓存清空，第一次打开会是冷启动。

## HTTP 接口

所有接口返回 JSON；失败时返回 `400` + `{"error": "..."}`。

| 方法 | 路径 | 对应核心方法 |
| --- | --- | --- |
| `GET` | `/` | 应用页面 |
| `GET` | `/assets/{file}` | `app.css` / `core.js` / `heroes.js` / `views.js` / `app.js` |
| `GET` | `/api/health` | `build_info` + `available` |
| `GET` | `/api/devices` | `list_devices`（已裁剪并附带 `kind` / `state`） |
| `GET` | `/api/devices/{device}` | `device_info`（附带 `kind` / `values`） |
| `GET` | `/api/devices/{device}/stats` | `statistics`（查询参数见下） |
| `GET` | `/api/devices/{device}/props/{prop}` | `get_prop` |
| `PUT` | `/api/devices/{device}/props/{prop}` | `set_prop`，body `{"value": ...}` |
| `POST` | `/api/devices/{device}/actions/{action}` | `run_action`，body 可选 `{"params": ...}` |
| `GET` | `/api/scenes` | `list_scenes` |
| `POST` | `/api/scenes/{scene}/run` | `run_scene` |

`device` 可以是 `did`，也可以是唯一的设备名。

`/api/devices/{device}/stats` 的查询参数：

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `prop` | — | 属性名，例如 `power-consumption` |
| `key` | 自动解析 | 直接指定 `prop.5.1` / `5.1`，可跳过名称解析 |
| `type` | `stat_day_v3` | `stat_hour_v3` / `stat_day_v3` / `stat_week_v3` / `stat_month_v3` |
| `days` | `7` | 时间窗口，1–365 天 |
| `limit` | 按类型推算 | 返回桶数量上限，1–1000 |

```bash
curl 'http://127.0.0.1:8787/api/devices/582949583/stats?prop=power-consumption&type=stat_day_v3&days=30&limit=30'
```

响应包含解析后的 `key` / `type`，以及归一化后的 `points`（`time` + 数值 `value` + 原始 `raw`）。

示例：

```bash
curl http://127.0.0.1:8787/api/devices | jq '.[] | {name, kind, state}'
curl -X PUT http://127.0.0.1:8787/api/devices/主卧灯/props/brightness \
  -H 'content-type: application/json' -d '{"value": 50}'
```

## 实现说明

- `Mijia::call` 是同步的（核心内部用 `ureq`），HTTP handler 里通过
  `tokio::task::spawn_blocking` 调用，避免阻塞异步 runtime。
- 核心用 `Mutex<Client>` 串行化请求，因此 `Arc<Mijia>` 可以安全共享。
- `/api/devices` 只返回 `did` / 名称 / 型号 / 在线状态 / 房间 / 类型 / 缓存值，
  不把原始记录里的 `token`、`mac` 等字段透给浏览器。
- 静态资源在编译期 `include_str!` 进二进制；`/assets/*` 与首页都发送
  `Cache-Control: no-store`，开发时改前端不需要清浏览器缓存。
- 前端按职责拆成 `core.js`（状态、API、格式化）、`heroes.js`（模板）、
  `views.js`（列表与详情）和 `app.js`（启动、路由）。没有打包器。
- 默认只监听 `127.0.0.1`。这个示例没有任何鉴权，**不要直接暴露到公网**。
