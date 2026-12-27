## Summary

- Builds: U2 本地 Rust 核心服务，支持受监督启停、可信配对、指标推送、授权和系统音量控制
- Touches: Cargo.toml、Cargo.lock、crates/core-service/、contracts/、.github/workflows/core-service.yml
- Tests: 7 组各 6 项单元测试、8 项集成测试，另做三平台真机和九组跨端联测

## 实施步骤

按[故事映射](../../../inception/units-generation/unit-of-work-story-map.md)、[功能规格](../functional-design/functional-spec.md)、[数据模型](../functional-design/entities.md)、[规则](../functional-design/rules.md)及[C1–C3](../../../inception/contract-design/contract-summary.md)实现。沿用 U1，U3、U4 客户端留在各自单元。各层完成后立即写测试并运行，不部署或对外发布。

- [x] Step 1 — US1.1、US2.1 在 Cargo 工作区加入 crates/core-service（phonebox-core），锁定 U1 路径依赖、Tokio、Serde、TLS、WebSocket 和各平台系统接口依赖。分离 src/lib.rs 与 src/main.rs，启动失败返回明确错误。
- [x] Step 2 — US1.1 配置 crate 的 Cargo.toml、Rust 内置测试、虚拟时钟、隔离临时目录与本机回环测试，先按测试说明编译并核对测试发现。
- [x] Step 3 — US1.2、US3.1、US3.2、US4.1 在 src/model.rs 实现 entities.md 的 PairingInvite(inviteId,address,expiry,consumed,pendingIdentity,state)、Pairing(pairingId,hostIdentity,panelIdentity,grant,grantRevision,credentialRef)、PanelSession(sessionId,pairingId,state,revision,counters,sentCount,lastHeartbeatAt,lastValidAt,highWater)、AudioCommand(requestId,action,requestedValue,commandSeq,originSessionId,receivedAt,outcome,pairingId,grantRevision,outputId)、OutputState(outputId,actualVolume,muted,revision,writable)。按 C2、C3 映射 expiry 到 expiresAt、grant 到 volume/mute，限制安全整数、值域和枚举。
- [x] Step 4 — US1.2、US3.1、US3.2、US4.1 写并运行 src/model/tests.rs，覆盖合法往返、缺字段、越界、未知动作、旧版本和可选扩展。
- [x] Step 5 — US1.1、US1.2、US3.1、US4.1 在 src/store.rs 与 src/platform/ 实现本机主机身份、原证书与私钥、监听端口、绑定及权限版本恢复。密钥与设备凭据使用系统保护存储，元数据原子提交，失败不发布新权限。存储损坏时禁写，端口占用或证书变化提示重新核验，禁止静默换证。
- [x] Step 6 — US1.1、US1.2、US3.1、US4.1 写并运行 src/store/tests.rs，覆盖首次初始化、重启、写入失败、损坏、保护存储拒绝、解绑后恢复。
- [x] Step 7 — US1.2、US3.1 在 src/trust.rs 实现 DeviceTrust。一次性码 120 秒，单一占用者，人工核对，提交前重验连接及身份，成功后默认只读。授权、撤权、解绑按 pairingId 与 expectedRevision 串行提交。仅凭自报身份不能定位或替换旧设备，无法证明归属时由用户核实旧绑定。
- [x] Step 8 — US1.2、US3.1 写并运行 src/trust/tests.rs，覆盖批准、并发抢码、超时、断线、旧版本、冒名。
- [x] Step 9 — US3.1、US3.2 在 src/audio.rs 和平台模块实现 Windows Core Audio、macOS Core Audio、Linux PulseAudio 兼容后端。默认输出全局串行，执行前重查授权和输出，排队 2 秒超时。命令按会话序号及载荷去重，结果保留 60 秒或至断线。仅实际读回成功返回 ok，同值写入也递增输出版本，回执与广播共用该版本。
- [x] Step 10 — US3.1、US3.2 写并运行 src/audio/tests.rs，覆盖正常读回、同值连写、撤权竞态、输出切换、队列超时、重复命令。
- [x] Step 11 — US2.1、US3.1、US4.1 在 src/session.rs 实现 SessionHub。共享 U1 订阅，每会话仅保留最新待发指标，权限及输出独立可靠交付。先 snapshot 后 delta，按 base/revision 刷新，5 秒心跳、15 秒无有效消息断开。按轮次、会话、批次和请求输出白名单诊断到 stderr，保留真实采样时间。C1 无显卡时接受缺项与空 memoryKind，有效显存仍要求类型。
- [x] Step 12 — US2.1、US3.1、US4.1 写并运行 src/session/tests.rs，覆盖首次快照、慢端跳批、权限保序、刷新、心跳超时、重连无重复订阅。
- [x] Step 13 — US1.1、US1.2、US3.1 在 src/admin.rs、src/supervisor.rs 接入 C2。先获得核心存活锁并监督父进程，再监听并发 ready。标准流 LF 分帧，按 runId/requestId 去重，支持 list、invite、decide、grant、unpair、stop。父进程退出或断管即停止接入、音频写入和采集。按 U3 已选设计协商 ready 能力、invite 所选地址、返回证书指纹和 inviteInvalidated 事件，缺能力时禁止新增配对。
- [x] Step 14 — US1.1、US1.2、US3.1 写并运行 src/admin/tests.rs，覆盖就绪、旧运行、冲突请求、切址失效、断管退出和重复启动。
- [x] Step 15 — US1.2、US2.1、US3.1、US3.2、US4.1 在 src/panel.rs 实现 C3 的 WSS /v1/panel。两入口解析前限制 1 MiB。按 hello 的 major、minor、features 协商，拒绝明文和非预期浏览器来源。验证 pair 或 resume 后发 welcome，握手期可直接拒绝已撤销绑定。按 sessionId 隔离 refresh、heartbeat、control 和 result。
- [x] Step 16 — US1.2、US2.1、US3.1、US3.2、US4.1 写并运行 src/panel/tests.rs，覆盖成功认证、版本冲突、错误凭据、超限、未授权控制、握手期撤销。
- [x] Step 17 — US1.1、US1.2、US2.1、US3.1、US3.2、US4.1 在 contracts/ 提供 C1、C2、C3 版本及脱敏样例，标注待双端验证的扩展。实现 examples/ 下本机审批工具与测试面板，走真实协议。写并运行 tests/core.rs 的 8 项边界测试，见测试说明。
- [x] Step 18 — US1.1、US2.1、US3.2 在 .github/workflows/core-service.yml 配置只读三平台格式、Clippy、测试、覆盖率与独立构建，记录源码提交、架构、构建编号及摘要，供 U3 校验。临时产物建议保留 14 天。候选包与实测包按摘要一致性核对。
- [x] Step 19 — US1.1、US1.2、US2.1、US3.1、US3.2、US4.1 补充模块文档、启动及回退说明、接口样例、联测步骤和追溯记录。区分自动化、真机、未验证结果，明确 C1 缺项与 C2 扩展在联调前仍需共同确认。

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
