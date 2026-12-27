# U1 本机指标采集实现
依据 [功能规格](../functional-design/functional-spec.md)、[采集规则](../functional-design/rules.md)、[数据模型](../functional-design/entities.md)、[安全设计](../nfr-design/security-design.md)、[接口契约](../../../inception/contract-design/contract-summary.md)、[单元划分](../../../inception/units-generation/unit-of-work.md)和[需求](../../../inception/requirements-analysis/requirements.md)，实现 US2.1 的采集部分。全部新增文件如下。

- `.github/workflows/metrics.yml`
- `Cargo.lock`
- `Cargo.toml`
- `crates/metrics/Cargo.toml`
- `crates/metrics/examples/sample.rs`
- `crates/metrics/src/calculate.rs`
- `crates/metrics/src/calculate/tests.rs`
- `crates/metrics/src/collector.rs`
- `crates/metrics/src/collector/tests.rs`
- `crates/metrics/src/lib.rs`
- `crates/metrics/src/model.rs`
- `crates/metrics/src/model/tests.rs`
- `crates/metrics/src/platform/linux.rs`
- `crates/metrics/src/platform/macos.rs`
- `crates/metrics/src/platform/mod.rs`
- `crates/metrics/src/platform/tests.rs`
- `crates/metrics/src/platform/windows.rs`
- `crates/metrics/tests/c1.rs`

## 运行与设计
在仓库根目录用 Rust stable 执行 `cargo run --locked -p phonebox-metrics --release --example sample`，追加 `-- --verify` 进行 60 秒预热和 600 秒观测。常规采样周期 500 ms，期限 150 ms，慢源独立限时。按单调时间计算速率，时间戳保留实际观察时间，缺失不填零。订阅者共享最新批次。无卡且显存类型未知时使用空 memoryKind，C1 正文与类型定义存在分歧，合并前须与 U2 统一。
 
## 验证结果
- Windows x64 GNU 与 WSL Ubuntu x64 各通过 24 项单元和 3 项集成测试，Windows 文档测试 1 项通过。格式检查及三目标 Clippy 通过。WSL Ubuntu 的 cargo llvm-cov 最终生产行覆盖 580/669（86.70%）。Windows GNU 缺 profiler_builtins，未验证该平台覆盖率。macOS arm64 仅交叉检查，无本机运行环境。
- Windows 实机正式窗口计划、发布、接收各 1200 批，漏轮和基础缺项均为 0。两张显卡有读数，CPU 与 GPU 温度返回 unsupported。未对照同窗系统工具验证精度。Linux 物理机和 Mac 未实测，九组移动端呈现及音频联测依赖后续单元。GitHub Actions 未远程执行。项目本地 Rust 环境位于 aidlc/.aidlc-engine/，系统 PATH 未更改。
- 参考 [Linux AMDGPU UAPI](https://github.com/torvalds/linux/blob/master/include/uapi/drm/amdgpu_drm.h) 识别 AMD 集成显卡。不同平台传感器可用性需按真机分别复核。
