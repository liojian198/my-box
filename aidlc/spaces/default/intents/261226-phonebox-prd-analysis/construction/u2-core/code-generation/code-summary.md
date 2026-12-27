# U2 本机核心服务实现
按[功能规格](../functional-design/functional-spec.md)、[业务规则](../functional-design/rules.md)、[模型](../functional-design/entities.md)、[契约](../../../inception/contract-design/contract-summary.md)、[性能](../nfr-design/performance-design.md)、[安全](../nfr-design/security-design.md)、[部署](../infrastructure-design/infrastructure-specification.md)、[单元划分](../../../inception/units-generation/unit-of-work.md)及[需求](../../../inception/requirements-analysis/requirements.md)实现六条故事的核心部分。

## 文件和职责
修改工作区 Cargo 配置及锁文件，其余为新增。程序通过父进程专用标准流管理，局域网面板经 WSS 认证。持久保管身份、端口、绑定和授权，串行控制音频，按会话合并指标。契约样例与客户端仍需联调，尤其无卡空类型与邀请能力。运行方式、平台依赖及回退见 crates/core-service/README.md。

- `.github/workflows/core-service.yml`
- `Cargo.lock`
- `Cargo.toml`
- `contracts/README.md`
- `contracts/c1.json`
- `contracts/c2.json`
- `contracts/c3.json`
- `crates/core-service/Cargo.toml`
- `crates/core-service/README.md`
- `crates/core-service/examples/approve.rs`
- `crates/core-service/examples/common/mod.rs`
- `crates/core-service/examples/panel.rs`
- `crates/core-service/src/admin.rs`
- `crates/core-service/src/admin/tests.rs`
- `crates/core-service/src/audio.rs`
- `crates/core-service/src/audio/tests.rs`
- `crates/core-service/src/lib.rs`
- `crates/core-service/src/main.rs`
- `crates/core-service/src/model.rs`
- `crates/core-service/src/model/tests.rs`
- `crates/core-service/src/panel.rs`
- `crates/core-service/src/panel/tests.rs`
- `crates/core-service/src/platform/linux_audio.rs`
- `crates/core-service/src/platform/mac_audio.rs`
- `crates/core-service/src/platform/mod.rs`
- `crates/core-service/src/platform/windows_audio.rs`
- `crates/core-service/src/runtime.rs`
- `crates/core-service/src/session.rs`
- `crates/core-service/src/session/tests.rs`
- `crates/core-service/src/store.rs`
- `crates/core-service/src/store/tests.rs`
- `crates/core-service/src/supervisor.rs`
- `crates/core-service/src/trust.rs`
- `crates/core-service/src/trust/tests.rs`
- `crates/core-service/tests/core.rs`

## 验证与限制
- Windows GNU 默认目标测试出现访问冲突，改用 Rust 1.101.0 x86_64-pc-windows-gnullvm 和 LLVM-MinGW 后通过 44 项单元及 8 项集成测试。格式与 Clippy 通过。覆盖率 1130/1258（89.83%）。原生音频只读成功，DPAPI 临时回环需要真实用户配置。未写用户音量。
- Ubuntu WSL 通过 43 项单元和 8 项集成测试，覆盖率 1099/1261（87.15%）。与原计划相比增加平台专项测试。测试覆盖回环、子进程管道与模拟设备，不能代表真实系统交付。
- Windows 主机交叉检查 macOS 时 ring 缺少 Apple SDK 的 TargetConditionals.h，未完成 Mac 构建和测试。真实音频写入、父进程强杀、四台真机慢端和九组跨端时延待有设备和客户端后验证。未远程运行 CI 或发布。追溯 OK 标示实现位置，不能替代验收。
