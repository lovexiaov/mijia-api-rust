# 上游对应关系（Provenance）

本仓库是 [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) 协议逻辑的 **Rust 独立实现**，
不是分支、不包含上游代码，也不链接上游 Python 包。

## 对应的上游版本

| 项目 | 值 |
| --- | --- |
| 仓库 | `https://github.com/Do1e/mijia-api` |
| **commit** | **`2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1`** |
| 短 hash | `2cc61f2` |
| commit 时间 | `2026-10-10 17:42:42 +0800` |
| commit 标题 | `feat(device): expose spec_type on mijiaDevice` |
| 包版本 | `5.0.0`（`mijiaAPI/version.py`） |
| 许可证 | GPL-3.0（上游） |

核对方式：

```bash
git clone https://github.com/Do1e/mijia-api.git
cd mijia-api
git rev-parse HEAD        # 应为 2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1
cat mijiaAPI/version.py   # version = "5.0.0"
```

同一份信息也编译进了动态库，运行时可直接查询：

```bash
python3 bindings/python/cli.py raw build_info
```

```json
{
  "version": "0.2.2",
  "abi": 1,
  "upstream_repo": "https://github.com/Do1e/mijia-api",
  "upstream_commit": "2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1",
  "upstream_version": "5.0.0"
}
```

## 与 PyPI 5.0.0 的差异

PyPI 上的 `mijiaAPI==5.0.0` 发布于上述 commit 之前，两者只有 `mijiaAPI/devices.py`
一处差异：上游 HEAD 让 `mijiaDevice` 直接暴露 `spec_type` 属性（即该 commit 的内容）。

本实现按 **HEAD** 的行为处理：设备定位后直接使用设备列表里的 `spec_type`
（见 `src/device.rs::device_info`），不依赖 `get_device_info()` 的返回值。

## 方法映射

| C ABI method | Rust | 上游文件:函数 |
| --- | --- | --- |
| — | `crypto::gen_nonce` | `miutils.py:20 gen_nonce` |
| — | `crypto::signed_nonce` | `miutils.py:28 get_signed_nonce` |
| — | `crypto::sign` | `miutils.py:36 gen_enc_signature` |
| — | `crypto::enc_params` | `miutils.py:50 generate_enc_params` |
| — | `crypto::decrypt` | `miutils.py:64-75 encrypt_rc4 / decrypt_rc4 / decrypt` |
| — | `auth::pass_o` | `apis.py:96 pass_o` |
| — | `auth::user_agent` | `apis.py:103 user_agent` |
| — | `auth::device_id` | `apis.py:116 deviceId` |
| `available` | `client::available` | `apis.py:73 available` |
| — | `client::check_new_msg` | `apis.py:399 check_new_msg` |
| — | `client::get_location` | `apis.py:156 _get_location` |
| — | `client::refresh_token` | `apis.py:182 _refresh_token` |
| — | `client::get_qr_login_data` | `apis.py:236 _get_qr_login_data` |
| — | `client::complete_qr_login` | `apis.py:271 _complete_qr_login` |
| `login` / `login_begin` / `login_poll` | `client::login*` | `apis.py:195 login / 213 QRlogin` |
| — | `client::request` | `apis.py:312 _request` |
| `list_homes` | `client::homes` | `apis.py:404 get_homes_list` |
| — | `client::home_owner` | `apis.py:344 _get_home_owner` |
| — | `client::devices_in_home` | `apis.py:351 _get_devices_list` |
| `list_devices` | `client::all_devices` | `apis.py:428 get_devices_list` + `460 get_shared_devices_list` |
| `list_scenes` | `client::scenes` | `apis.py:376 _get_scenes_list` + `487 get_scenes_list` |
| `run_scene` | `client::run_scene` | `apis.py:517 run_scene` |
| `list_consumables` | `client::consumables` | `apis.py:539 get_consumable_items` + `385 _get_consumable_items` |
| `statistics` | `client::statistics` | `apis.py:782 get_statistics` |
| — | `client::get_props` | `apis.py:576 get_devices_prop` |
| — | `client::set_props` | `apis.py:638 set_devices_prop` |
| — | `client::action` | `apis.py:706 run_action` |
| `spec` | `spec::parse` | `devices.py:256 get_device_info` + `26 _deduplicate_names` |
| `device_info` | `device::device_info` | `devices.py:73 mijiaDevice.__init__` |
| `get_prop` | `device::get_prop` | `devices.py:138 mijiaDevice.get` |
| `get_props` | `device::get_props` | 新增：`client::get_props` 的批量封装（按 150 个分块，按 `siid/piid` 回填） |
| `set_prop` | `device::set_prop` | `devices.py:153 mijiaDevice.set` |
| `set_props` | `device::set_props` | 新增：`client::set_props` 的批量封装（按 150 个分块，按 `siid/piid` 回填） |
| `run_action` | `device::run_action` | `devices.py:227 mijiaDevice.run_action` |

## 与上游的实现差异

| 项目 | 上游 | 本实现 |
| --- | --- | --- |
| 统计 `key` 写法 | 原样透传，型号不匹配时直接报 `code: -8` | 原样发送；遇 `-8` 且 key 形如 `siid.piid` / `prop.siid.piid` 时自动互换重试一次（`chuangmi.plug.212a01` 需要 `prop.5.1`） |
| 登录 | 阻塞式 `login()` | 额外提供 `login_begin` / `login_poll` 两段式，便于在 GUI / Web 里展示二维码 |
| 设备 `spec_type` | 使用 `mijiaDevice` 暴露的 `spec_type` | 直接取设备列表里的 `spec_type`，与上游 HEAD 行为一致 |
| 属性读取 | 单属性逐个请求 | 核心保留单属性接口，另提供 `get_props` 批量读取；Web 详情页合并为一次请求 |
| 属性写入 | 单属性逐个请求 | 核心保留单属性接口，另提供 `set_props` 批量写入；空调快捷预设一次提交多项 |
| 家庭 / 设备列表 | 每次操作重新获取 | 默认缓存 30 秒（`MIJIA_DEVICE_TTL`，`0` 关闭），批量读写不再重复拉分页 |
| 试运行 | 无 | `MIJIA_DRY_RUN=1` 时写入/动作/场景只返回模拟成功，不向设备下发 |
| 设备规格 | 每次向远端获取 | 进程内缓存 + `cache/specs` 落盘（7 天）；`miot-spec.org` 失败切 `spec.miot-spec.com`，全失败时回退过期缓存 |
| 动作参数 | 数组统一发 `value` | 仍以 `value` 为主；返回 `025` / `035` 参数类错误时改用 `in` 重试一次 |

## 未移植的部分

| 上游 | 原因 |
| --- | --- |
| `__main__.py` CLI | 本仓库用 C ABI + 各语言绑定替代 |
| `mcp_server.py` | 可在 ABI 之上另行实现 |
| `logger.py` | Rust 侧未做日志抽象 |
| 官方 `miot_lan` / `miot_mips` | 局域网直连与云 MQTT 推送尚未移植，当前以云端轮询为主 |
| 官方 OAuth / 区域直连 | 仍使用 `api.mijia.tech` 代理，未切换 `{region}.api.io.mi.com` |

## 升级上游时

1. `git fetch && git checkout <new-commit>`，记录新的 commit id。
2. 对比 `miutils.py` / `apis.py` / `devices.py` 的签名与参数变化。
3. 更新 `src/lib.rs` 里的 `UPSTREAM_COMMIT` / `UPSTREAM_VERSION` 常量。
4. 更新本文件的映射表与上面的版本表格。

## 许可证

本仓库是对上述 GPL-3.0 代码的协议移植实现，属于衍生作品，发布时应沿用
**GPL-3.0**。本仓库自身尚未附带 `LICENSE` 文件，正式分发前请补齐并保留上游版权声明。

