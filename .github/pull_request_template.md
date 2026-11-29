## 改动内容

<!-- 简述这个 PR 做了什么，以及为什么 -->

## 关联 issue

<!-- Closes #123 -->

## 验证方式

<!-- 贴关键命令与输出；涉及真实设备时请脱敏 -->

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test --all-targets`
- [ ] macOS 上 `./tools/build.sh` 通过（如改动 FFI / 构建）

## 检查清单

- [ ] 已更新 `CHANGELOG.md` 的 `Unreleased`
- [ ] 如改动 ABI，已同步 `include/mijia.h`、三种绑定与 `README.md`
- [ ] 如改动协议逻辑，已更新 `UPSTREAM.md` 映射表
- [ ] 未提交任何凭证或真实设备标识
