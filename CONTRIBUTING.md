# 贡献指南

感谢你愿意参与。这个项目把米家协议实现为 Rust 核心 + C ABI，任何语言都可以通过 FFI 复用。

## 开发环境

- Rust stable（`rustup` 安装即可）
- Python 3.10+（跑 Python 绑定）
- Node.js 18+（跑 Node 绑定）
- C 编译器（跑 C demo；macOS 用 Xcode Command Line Tools）

```bash
git clone https://github.com/lovexiaov/mijia-api-rust.git
cd mijia-api-rust
./tools/build.sh          # 构建 + macOS 对齐修补 + dlopen 自检
cargo test --release      # 金标准向量
```

> 如果 crates.io 访问缓慢，可以在本地新建 `.cargo/config.toml` 配置镜像。
> 该文件已被 `.gitignore` 排除，请勿提交。

## 代码风格

提交前请确保以下命令全部通过（CI 也会跑）：

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

- Rust 代码由 `rustfmt` 统一格式，不要手工调整缩进。
- 新增 FFI 函数时：`extern "C"` + `#[no_mangle]`，并在文档注释里写 `# Safety` 说明指针约束。
- 新增协议逻辑时，优先在 `crypto.rs` / `client.rs` / `device.rs` 中对应上游函数的位置实现，
  并在 `UPSTREAM.md` 的映射表里补一行。

## 提交信息

使用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/)：

```
feat(device): support action parameters
fix(crypto): handle empty rc4 key
docs: clarify auth path resolution
chore(ci): cache cargo registry
```

## Pull Request

1. 从 `main` 切出分支，保持改动聚焦。
2. 补测试：协议/编码类改动应有单元测试；行为改动请说明验证方式。
3. 更新 `CHANGELOG.md` 的 `Unreleased` 段落。
4. 如果涉及 ABI，请同步更新 `include/mijia.h`、三种绑定与 `README.md`。
5. 在 PR 描述里贴出关键命令的输出（尤其是真实设备验证）。

## 同步上游

本项目是 [`Do1e/mijia-api`](https://github.com/Do1e/mijia-api) 的协议移植实现。
上游更新时：

1. 记录新的 commit id。
2. 对比 `miutils.py` / `apis.py` / `devices.py` 的签名变化。
3. 更新 `src/lib.rs` 的 `UPSTREAM_COMMIT` / `UPSTREAM_VERSION` 与 `UPSTREAM.md`。

## 安全

不要在 issue、PR、日志或测试固件里粘贴真实的 `auth.json`、`serviceToken`、`passToken`、
`ssecurity` 或设备 `did`。详见 [SECURITY.md](SECURITY.md)。
