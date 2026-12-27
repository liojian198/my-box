## Summary

- Builds: U1 三平台 Rust 指标采集库、最新值订阅和本机验证示例
- Touches: Cargo.toml、Cargo.lock、crates/metrics/、.github/workflows/metrics.yml
- Tests: 每平台 4 组各 6 个单元测试和 3 个集成测试，另做三平台真机对照

## 实施步骤

仅实现 [US2.1](../../../inception/units-generation/unit-of-work-story-map.md) 的主机采集部分，依据 [C1](../../../inception/contract-design/contract-summary.md)、[规则](../functional-design/rules.md)、[数据模型](../functional-design/entities.md)和[交付设计](../infrastructure-design/cicd-pipeline.md)。不修改已有项目文件，不创建网络端点、数据库或界面。

- [x] Step 1 — US2.1 建立 Cargo 工作区与 crates/metrics，包名 phonebox-metrics，生成 Cargo.lock。按目标系统隔离依赖，库和独立示例共用采集入口。
- [x] Step 2 — US2.1 在 crate 的 Cargo.toml 与 src/lib.rs 配置 Rust 内置测试、异步运行时和可控时间，先用下述单元命令核对编译及测试发现。
- [x] Step 3 — US2.1 FR5、FR6、BR1.5 在 src/model.rs 实现 Batch(seq, completedAt, samples) 和 C1 Sample 对应的 MetricSample(sampleId, metricName, source, sampledAt, unit, memoryKind, availability, value)。校验安全整数、来源唯一性、六项基础指标、有限值、状态和单位。无卡且类型未知时拟按 C1 可空类型报 unsupported、B、空值及空 memoryKind，有效显存必须注明 shared 或 dedicated。C1 正文仍有冲突，合并前须与 U2 统一样例，未统一不得宣称兼容。
- [x] Step 4 — US2.1 写并运行 src/model/tests.rs 的 6 项模型测试。
- [x] Step 5 — US2.1 FR5、FR6、BR1.2、BR1.4 在 src/platform/ 下实现 windows、linux、macos 原生读取，枚举物理设备，逐卡探测负载、显存及温度，读取 CPU 温度。普通用户权限运行，区分受限、失败和不支持，禁止输出硬件序列号。
- [x] Step 6 — US2.1 写并运行 src/platform/tests.rs 的 6 项适配测试，平台特有路径在对应系统执行。
- [x] Step 7 — US2.1 FR5、BR1.1–BR1.3 在 src/calculate.rs 计算整机 CPU 忙时占比、物理内存使用率及上下行、读写四项字节速率。按单调时间差分，成员变更或回绕重建基线，区分真实零值和缺项。
- [x] Step 8 — US2.1 写并运行 src/calculate/tests.rs 的 6 项计算测试。
- [x] Step 9 — US2.1 BR1.6、NFR1、NFR5 在 src/collector.rs 实现 MetricCollector.subscribe 和 stop。每 500 ms 一轮，常规项齐备即封批，最迟在计划起点后 150 ms 封批。慢源期限 5 秒，保留实际观察时间。独立传感器分槽，每槽最多一次在途读取，阻塞跨轮不排队，分别统计超时读取和受影响轮次。迟到结果丢弃，旧任务结束后下一轮重试。共享有界最新值，序号从 1 开始，停采关闭订阅且不等待卡死驱动。
- [x] Step 10 — US2.1 写并运行 src/collector/tests.rs 的 6 项时间与生命周期测试，随后执行 tests/c1.rs 的 3 项跨层测试。
- [x] Step 11 — US2.1 NFR3、NFR4 在 examples/sample.rs 提供本机采样与脱敏汇总。在 .github/workflows/metrics.yml 配置三平台只读合并检查，锁定工具与依赖，执行格式、Clippy、测试、覆盖率及示例构建。真机验证独立记录，不上传原始硬件信息。
- [x] Step 12 — US2.1 补齐 Rust API 文档、独立示例用法、平台限制、验证结果和需求追溯。按固定 10 分钟窗口分别核对计划 1200 轮、发布数和漏轮，不能延长窗口补齐。1188 批实际呈现由 U2/U4 联测验证，U1 不代判。

## Testing Contract

```json
{
  "version": 1,
  "methodology": "test-after",
  "source": "org",
  "ordering": "implement each applicable testable layer, then write and run that layer's tests.",
  "scope": "mvp",
  "test_strategy": "standard",
  "project_type": "greenfield",
  "applicable_notes": [
    {
      "layer": "org",
      "text": "We treat tests as a first-class deliverable in every Bolt. The specific\nmethodology (TDD, BDD, ATDD, or classic test-after) is affirmed at\npractices-discovery and recorded in `team.md` under this heading with explicit\n`Methodology` and `Ordering` fields; Code Generation resolves those fields\nindependently from coverage, tooling, and scope notes.\n\nWhen no posture has been affirmed, our default per scope is:\n- **Methodology**: test-after\n- **Ordering**: implement each applicable testable layer, then write and run\n  that layer's tests.\n- `mvp`, `enterprise`, `feature`, `infra` add an 80% line-coverage\n  floor and CI execution before merge.\n- `bugfix`, `security-patch` add a targeted regression for the specific\n  bug/vulnerability and require the existing suite to remain green.\n- `express` uses the Minimal strategy: requirement-driven unit tests (one per\n  requirement, with a happy-path floor per component); existing tests remain\n  green.\n- `poc`, `refactor`, `workshop`, `classic` add no extra new-test floor and require the\n  existing suite to remain green.\n\nThe active `Test Strategy` still applies in every scope and determines test\nvolume/types. Scope floors are additive; they never reduce or replace the\nselected strategy.\n\nBuild and Test verifies defined coverage floors and affirmed quality targets;\nthey may not be weakened to make a step pass.\n\nAffirm a stricter posture in `team.md` if the team commits to one."
    }
  ],
  "obligations": {
    "strategy": "standard",
    "strategy_volume": [
      "Five to eight tests per component.",
      "Unit tests plus integration tests for key boundaries.",
      "Add E2E, performance, or security tests when requirements demand them."
    ],
    "scope_floor": [
      "Meet an 80% line-coverage floor.",
      "Run the selected tests in CI before merge."
    ],
    "combination_rule": "Apply every selected-strategy obligation and every scope-floor obligation; neither replaces the other, and a targeted scope regression may add the narrowest necessary test type beyond the strategy default."
  },
  "plan_profile": {
    "methodology": "test-after",
    "runner_step": "Bootstrap the minimal test runner/configuration and record the exact unit-scoped command.",
    "runner_ready_before_first_test": true,
    "testable_layers": [
      "Data model / database behavior",
      "Repository / data access",
      "Business logic",
      "API / endpoint",
      "Frontend behavior"
    ],
    "steps": [
      "Project structure and production configuration skeleton.",
      "Bootstrap the minimal test runner/configuration and record the exact unit-scoped command.",
      "Data model / database behavior - implement.",
      "Data model / database behavior - write and run its tests after implementation.",
      "Repository / data access - implement.",
      "Repository / data access - write and run its tests after implementation.",
      "Business logic - implement.",
      "Business logic - write and run its tests after implementation.",
      "API / endpoint - implement.",
      "API / endpoint - write and run its tests after implementation.",
      "Frontend behavior - implement.",
      "Frontend behavior - write and run its tests after implementation.",
      "Environment/build configuration.",
      "Documentation and traceability."
    ]
  },
  "input_sha256": "sha256:e9fcb92dfa1ec301e3a4dc8f0b82d7a5332642653bfa3566e8dd3dbdf3715359",
  "contract_sha256": "sha256:53394010929c8f075178d322c5f7fe90e71300aa98c8d3417a176fcca73b16da"
}
```
