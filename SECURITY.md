# 安全策略

## 支持范围

| 版本 | 安全更新 |
| --- | --- |
| 0.1.x | ✅ |

## 报告漏洞

请**不要**通过公开 issue 报告安全问题。优先使用 GitHub 的
[Private vulnerability reporting](https://github.com/lovexiaov/mijia-api-rust/security/advisories/new)，
或直接邮件联系维护者。请在报告中包含：

- 受影响的版本 / commit
- 复现步骤与最小示例
- 影响评估（凭证泄露、任意请求、内存安全等）

我们会在 7 天内确认收到，并在修复后致谢（如你愿意）。

## 凭证与敏感数据

本项目的登录凭证保存在 `auth.json`，其中包含：

| 字段 | 说明 |
| --- | --- |
| `serviceToken` / `passToken` | 可直接调用米家接口的会话令牌 |
| `ssecurity` | 请求签名密钥 |
| `userId` / `cUserId` | 账号标识 |
| `deviceId` / `pass_o` / `ua` | 设备指纹 |

请注意：

- `auth.json` 已在 `.gitignore` 中，**任何情况下都不要提交**。
- 日志、截图、issue 里不要出现上述字段；贴报错时请先脱敏。
- 令牌可被用于控制账号下的真实设备，泄露后请尽快在米家 APP 中退出登录使会话失效。
- 本项目不收集、不上传任何凭证；所有请求直接发往小米官方接口。

## 依赖

依赖通过 `cargo audit` 检查。发现问题请按上面的方式私下报告。
