# U4 移动面板技术选型

依据[需求与技术约束](../../../inception/requirements-analysis/requirements.md)、[接口契约 C3](../../../inception/contract-design/contract-summary.md)及[确认问卷](nfr-requirements-questions.md)。

| 决策 | 选择与理由 | 代价与验证 |
|---|---|---|
| NFR3.1、NFR6.1、NFR6.2 | Flutter 与 Dart 共享单页面板、语义标签和连接状态。系统适配层负责扫码、常亮、权限与生命周期。 | 各平台文字档位、读屏和前后台通知不同，须分别真机验证。拒绝相机权限仍可手填。 |
| NFR1.1、NFR2.1、NFR4.1 | PanelLink 按 C3 使用 WSS 双向 JSON 和 /v1/panel，复用连接收取快照、增量和回执。 | 连接实现须在发送秘密前核验实际证书。Rust 与 Dart 用相同脱敏样例验证乱序、重复、版本不兼容、缺字段和超时。 |
| NFR4.2、NFR4.4 | HostDirectory 以本机目录管理多主机，凭据交给平台安全存储。无需云端账户或 AWS。 | 两处写入可能部分失败，验证回滚、隔离以及再次清理。 |
| NFR1.2、NFR5.1、NFR5.2、NFR5.3 | 会话内使用单调时钟记录耗时，跨设备测量另做时钟校准。以帧呈现反馈关联批次，保留脱敏计数。 | 需外部对照验证实际显示时刻。无法取得可信反馈时记录证据缺口，禁止以构建帧完成时间代替。 |

验收见[性能与可用性](performance-requirements.md)和[安全与隐私](security-requirements.md)。
