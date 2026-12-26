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

仓库根目录的 `start.sh` 会处理编译、凭证和端口：

```bash
./start.sh --dry-run     # 试运行，不向真实设备写入
./start.sh --restart     # 停掉旧实例再启动
./start.sh --help
```

凭证解析顺序：命令行参数 → `MIJIA_AUTH` → 当前目录 `auth.json` → 核心默认路径
`~/.config/mijia-api/auth.json`。

### 菜单栏应用

macOS 上还有一层原生 `menubar/` 应用：状态栏图标 + SwiftUI 面板，直接链接同一个
Rust 核心的 C ABI，负责设备控制、场景、扫码登录和试运行开关，不启动本地服务。
构建方式：

```bash
cd menubar
./make-app.sh --open        # dist/MijiaMenuBar.app
```

详见 [`menubar/README.md`](menubar/README.md)。

### 扫码登录

首次使用不必离开控制台：凭证不可用时，右上角会出现「登录」按钮，点击后用米家 App
扫码并在手机上确认即可。凭证由核心写入 `auth.json`，登录成功后页面自动刷新。

| method | path | 说明 |
| --- | --- | --- |
| `POST` | `/api/login/begin` | 获取二维码；凭证仍有效时返回 `{refreshed: true}` |
| `POST` | `/api/login/poll` | 等待扫码确认，body 可传 `{timeout?}`（5–90 秒） |

前端按 25 秒轮询 `login_poll`，避免触发 120 秒的 HTTP 请求超时；二维码失效后可在
弹窗里点「刷新二维码」重新获取。

其他环境变量：`MIJIA_SLEEP`（设备操作间隔，默认 `0.5` 秒）、
`MIJIA_DEVICE_TTL`（家庭 / 设备列表缓存，默认 `30` 秒，`0` 关闭）、
`MIJIA_CACHE`（设备规格缓存目录，默认 `auth.json` 同级 `cache/specs`）、
`MIJIA_DRY_RUN`（设为 `1` 时只模拟写入/动作/场景，不向设备下发）。

AI 助手环境变量（OpenAI 兼容 `/chat/completions`，任意兼容服务均可）：
`LLM_API_KEY`（必填，否则 `/api/chat` 返回 400）、
`LLM_BASE_URL`（默认 `https://api.deepseek.com`，可换任意 OpenAI 兼容端点）、
`LLM_MODEL`（默认 `deepseek-flash`）、
`MIJIA_AI_ALLOW_WRITE_KINDS`（逗号分隔的设备类型白名单，如 `plug`，限制 AI 写操作范围）。
旧的 `DEEPSEEK_API_KEY` / `DEEPSEEK_BASE_URL` / `DEEPSEEK_MODEL` 仍作为回退兼容。

AI 助手抽屉右上角的 ⚙ 提供图形化配置：内置 DeepSeek / OpenAI / Kimi / 通义 / Ollama /
自定义预设，选好填 Key 保存后**立即生效、无需重启**。配置写到凭证同级的
`ai-config.json`（`MIJIA_AI_CONFIG` 可改路径；Unix 权限 600），优先级高于环境变量；
`GET/PUT /api/ai/config` 只返回脱敏后的 Key。点「恢复环境变量」删除配置文件。

## 界面

首页按房间分组展示设备卡片，顶部可搜索名称 / 型号 / 房间，也可一键执行米家场景。
点开设备进入详情页；浏览器前进 / 后退可用，地址栏会带上 `#device=<did>`，可以直接分享或收藏。

详情页不是把规格表原样铺开，而是按设备类型选择模板：

| `kind` | 模板内容 |
| --- | --- |
| `light` | 开关、亮度、色温与常用色温预设 |
| `switch` / `plug` | 开关、功率 / 电压 / 电流 / 温度 / 耗电量 |
| `climate-sensor` | 温度、湿度与电量 |
| `air-conditioner` | 开关、目标温度 / 湿度、模式、风速、摆风角度、扫风、节能 / 睡眠、辅热 / 干燥、AI 控温 / 睡眠、屏显 / 提示音、室内外温湿度与耗电 |
| `hood` | 开关、风速、照明、延时关机滑杆 |
| `air-fryer` | 状态、目标温度 / 时长、开始 / 暂停 / 继续 / 取消 |
| `scale` | 体重、状态、电量 |
| `speaker` | 唤醒 / 播放状态、音量、扬声器与麦克风静音、播放控制、电台 / 音乐、文字播报 / 指令 |
| `tv` | 播放状态、信号源、音量 / 静音、播放 / 暂停、方向键、设置键与文字指令（`message-router post`） |
| `doorbell` | 移动侦测、夜视、省电模式，支持手动刷新状态 |
| `generic` | 设备信息兜底，属性与动作仍然完整可用 |

模板之外，详情页还会根据设备实际拥有的属性生成「控制 / 状态」列表：`w` 属性渲染为开关、
枚举、数字或文本控件，`r` 属性可以单独读取；命令式或调试属性收进「高级 / 调试属性」。
需要参数的动作会在模板内提供输入框（例如音箱的 `play-text` / `execute-text-directive`、
电视的 `message-router post`），执行结果里的 `out` 会直接显示在输入框下方；
其余尚未适配的参数动作仍不展示，避免调用必然失败。

音箱模板会读取规格里的 `service` 元数据，把 `speaker` 服务的静音显示为「扬声器静音」、
`microphone` 服务显示为「麦克风静音」，两者互不混淆；`wake-up` 存在时用唤醒作为主操作，
否则才回退到电源开关。时钟服务的 `on` / `status` / `fault` 不会被当作音箱开关。
静音时按钮会变成「已静音」，顶部显示「播放不会有声音」的提示条；按播放、播报或
电台 / 音乐时会先唤醒音箱再取消扬声器静音，避免休眠中的设备忽略静音写入。
模板还提供 `play-text`（文字播报）与 `execute-text-directive`（自然语言指令）输入框，
以及电台 / 音乐快捷入口；`playing-state` 或音量不可读时仍能正常展示可用的控制项。
部分型号（如 L05C）读不到 `playing-state`，主播放按钮在没有播放证据时会直接启动
`play-music`，本地暂停后再按播放则用 `play` 继续；`stop` 被设备拒绝时会自动回退到暂停。

设备类型来自 MIoT 规格 `spec_type` 的 category，型号只作为兜底；未知类型统一落到 `generic`。
没有 `spec_type` 的设备（例如部分手表的运动数据）会显示「读取设备失败」，但不会影响其他设备。

详情页还会按设备实际拥有的数值属性展示可折叠的「历史数据」卡片，支持 24 小时 /
7 天 / 30 天 / 90 天，详见下一节。

## 历史数据

历史数据有两个来源，服务端会自动选择：

- **原始记录**：核心的 `device_data` 方法，对应云端 `user/get_user_device_data`，
  返回设备真实上报的 `{time, value}` 点，适合温度、湿度、亮度、功率等任意数值属性。
  单次最多 1000 个点，服务端会按时间向前翻页，直到覆盖整个时间窗口。
- **日统计**：核心的 `statistics` 方法，对应云端 `/v2/user/statistics`，返回按天
  聚合的桶。只有米家为型号配置过统计的属性才可用，例如插座的 `power-consumption`。

前端把属性名交给 `/api/devices/{device}/history`，服务端用设备规格把名称解析成
`siid.piid` 并缓存：

- 耗电量 / 用电量等能源属性优先用日统计；统计不可用或没有数据时自动回退到原始记录。
- 其他属性直接查原始记录，24 小时 / 7 天 / 30 天 / 90 天共用一套分页逻辑。
- 原始值里的 `"[27.2]"` 会归一化成数值，再画成 SVG 折线 / 面积图。
- 布尔属性（开关状态）和枚举属性（模式、风速）不进入历史候选，避免画出无意义的阶梯线。
- 没有记录时显示「该时间段没有数据」，并提示可以切换其他属性；不会留下空白图表。

需要注意：云端只保存设备实际上报过的数据。离线设备、未同步的蓝牙温湿度计、
没有上报的属性都会出现空档；例如本机实测空调离线后最近 30 天没有记录，
切到 90 天才能看到上一次在线时的数据。

## 数据加载

小米云每次属性读取约 0.5 秒，因此页面采用渐进式加载：

- `/api/devices` 与 `/api/devices/{device}` 会带上服务端内存缓存的最后已知值
  （`state` / `values`），页面先立即绘制，再在后台读取。
- 首页只同步每台设备的一个主属性，按稳定房间顺序串行执行；详情页先读模板需要的属性，
  再补充剩余可见属性。详情页的多次读取会合并为一次 `get_props` 批量请求
  （`/api/devices/{device}/props?names=...`），减少云端的签名往返。
- 「同步完成」表示本轮已尝试所有设备，即使部分设备没有返回状态；悬停可看到未返回的数量。
- 详情页右上角的「刷新」只刷新当前设备。
- 应用重启后缓存清空，第一次打开会是冷启动。

## HTTP 接口

所有接口返回 JSON；失败时返回对应状态码（`400` / `404` / `500` / `502`）+ `{"error": "..."}`。

接口带机器可读的 **OpenAPI 3.1** 描述：

- `GET /openapi.json` — 完整规范（所有路径、参数、请求体、响应、标签）。
- `GET /docs` — Swagger UI，可在线浏览与试调。

两者都由 `utoipa` 从代码里的标注生成，与路由同源，不会随改动漂移。

| 方法 | 路径 | 对应核心方法 |
| --- | --- | --- |
| `GET` | `/` | 应用页面 |
| `GET` | `/assets/{file}` | `app.css` / `core.js` / `heroes.js` / `views.js` / `app.js` / `assistant.js` |
| `GET` | `/api` | 接口索引与版本信息 |
| `GET` | `/openapi.json` | OpenAPI 3.1 规范 |
| `GET` | `/docs` | Swagger UI 交互文档 |
| `GET` | `/api/health` | `build_info` + `available` |
| `GET` | `/api/devices` | `list_devices`（已裁剪并附带 `kind` / `state`） |
| `GET` | `/api/devices/{device}` | `device_info`（附带 `kind` / `values`） |
| `GET` | `/api/devices/{device}/history` | `device_data` + `statistics`（自动选择，见下） |
| `GET` | `/api/devices/{device}/stats` | `statistics`（仅聚合统计） |
| `GET` | `/api/devices/{device}/props` | `get_props` 批量读取，`?names=a,b,c` |
| `PUT` | `/api/devices/{device}/props` | `set_props` 批量写入，body `{"values": {"mode": 2, "target-temperature": 26}}` |
| `GET` | `/api/devices/{device}/props/{prop}` | `get_prop` |
| `PUT` | `/api/devices/{device}/props/{prop}` | `set_prop`，body `{"value": ...}` |
| `POST` | `/api/devices/{device}/actions/{action}` | `run_action`，body 可选 `{"params": ...}` |
| `GET` | `/api/scenes` | `list_scenes` |
| `POST` | `/api/scenes/{scene}/run` | `run_scene` |
| `POST` | `/api/chat` | DeepSeek Tool Calling 循环（自然语言查询/控制设备，见下） |
| `GET` | `/api/ai/config` | 当前 AI 配置（API Key 脱敏） |
| `PUT` | `/api/ai/config` | 更新 AI 配置；`{"reset":true}` 恢复环境变量 |
| `GET` | `/api/ai/providers` | 内置 provider 预设列表 |

`device` 可以是 `did`，也可以是唯一的设备名。

`/api/devices/{device}/history` 的查询参数：

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `prop` | — | 属性名，例如 `temperature` |
| `key` | 自动解析 | 直接指定 `5.1` / `prop.5.1`，可跳过名称解析 |
| `days` | `7` | 时间窗口，1–365 天 |
| `limit` | `1000` | 原始记录单页条数，1–1000；服务端会自动翻页 |
| `mode` | `auto` | `auto` / `raw` / `stats`；`auto` 对能源属性优先用日统计 |

```bash
curl 'http://127.0.0.1:8787/api/devices/blt.3.17283u0q0ek00/history?prop=temperature&days=30'
```

响应包含 `mode`（`raw` / `stats`）、解析后的 `key`、`count`、`truncated`，以及归一化后的
`points`（`time` + 数值 `value` + 原始 `raw`）。

`/api/devices/{device}/stats` 只查聚合统计，查询参数：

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

### AI 助手接口

`POST /api/chat` 把 DeepSeek 的 Tool Calling 多轮调用封装成无状态端点：
浏览器回传完整对话历史（`messages`），服务端执行工具调用循环并返回最终答复、
更新后的历史、工具调用轨迹与待确认操作。前端的「AI 助手」抽屉就是它的客户端。

```bash
curl -X POST http://127.0.0.1:8787/api/chat \
  -H 'content-type: application/json' \
  -d '{"messages":[{"role":"user","content":"列出我家的设备"}]}'
```

响应字段：`reply`（自然语言答复）、`messages`（回传给下一轮的对话历史）、
`tool_calls`（工具调用轨迹）、`pending`（待确认的写操作）、`dry_run`。

可用工具：`list_devices`、`device_info`、`get_prop`、`list_scenes`（只读）；
`set_prop`、`run_action`、`run_scene`（写入）。

安全约定：

- 试运行（`MIJIA_DRY_RUN=1`）下写操作返回模拟结果，不下发设备。
- 真实模式下写操作先返回 `pending`，浏览器必须再次带 `confirm_actions` 请求才真正执行；
  带 `cancel: true` 则通知模型用户已取消。
- `MIJIA_AI_ALLOW_WRITE_KINDS` 限制允许写入的设备类型（如 `plug`），查询不受限。
- 模型最多执行 6 轮工具调用；对话历史仅保存在浏览器 localStorage。

## 实现说明

- `Mijia::call` 是同步的（核心内部用 `ureq`），HTTP handler 里通过
  `tokio::task::spawn_blocking` 调用，避免阻塞异步 runtime。
- 核心用 `Mutex<Client>` 串行化请求，因此 `Arc<Mijia>` 可以安全共享。
- 路由按职责拆成 `state` / `api` / `assets` / `kind` 四个模块：
  `state` 负责共享状态与统一错误，`api` 只做 JSON 映射，`chat` 实现 AI 助手的工具调用循环，
  `assets` 在编译期嵌入前端，`kind` 从 `spec_type` 推导设备模板。
- HTTP 层使用 `tower-http`：gzip / brotli 压缩、120 秒超时、panic 捕获、请求追踪、
  安全响应头（`nosniff` / `X-Frame-Options` / `Referrer-Policy`）与 64 KiB 请求体上限。
  `/api` 返回接口索引，未知 `/api/*` 返回 JSON 404，其余路径返回普通 404。
- 使用 `tracing` + `tracing-subscriber` 输出带 latency / status 的请求日志；
  监听 Ctrl+C 与 SIGTERM 后优雅退出。
- `/api/devices` 只返回 `did` / 名称 / 型号 / 在线状态 / 房间 / 类型 / 缓存值，
  不把原始记录里的 `token`、`mac` 等字段透给浏览器。
- 静态资源在编译期 `include_str!` 进二进制；`/assets/*` 与首页都发送
  `Cache-Control: no-store`，开发时改前端不需要清浏览器缓存。
- 前端按职责拆成 `core.js`（状态、API、格式化）、`heroes.js`（模板）、
  `views.js`（列表与详情）、`assistant.js`（AI 助手）和 `app.js`（启动、路由）。没有打包器。
- 默认只监听 `127.0.0.1`。这个示例没有任何鉴权，**不要直接暴露到公网**。
