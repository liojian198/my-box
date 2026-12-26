# PhoneBox v0.1 开发单元划分计划

依据[组件目录](../domain-design/components.md)、[架构决策](../domain-design/decisions.md)、[需求规格](../requirements-analysis/requirements.md)和[用户故事](../user-stories/stories.md)。划分只决定哪些代码一起开发和验证。现有八个组件仍各自拥有原有数据和职责，确认关闭电脑窗口后服务必须停止。

请在每个 [Answer]: 后填写选项字母或直接写偏好。各题 A 为建议方案。开发先后与交付日期留到交付计划阶段决定。

## Q1. 八个逻辑组件按什么边界和粒度组织？

A. 四个单元。Flutter 桌面设置窗口、Flutter 移动面板（含主机目录与连接）、Rust 会话与授权及音频控制、Rust 指标采集。跨平台传感器可独立验证，控制动作和授权在同一单元内联测。
B. 三个单元。桌面设置窗口、完整 Rust 核心、移动面板。跨单元接口较少，Rust 核心需整体测试。
C. 按八个逻辑组件分别划分。可分别验收，接口和测试维护工作较多。
X. 其他，请说明

[Answer]: A

## Q2. 电脑端 Flutter 设置窗口与 Rust 核心如何运行和发布？

A. 同一安装包，窗口管理独立 Rust 子进程，确认关闭时停止子进程。需处理异常退出和进程清理。
B. 同一安装包，Rust 作为本地库由 Flutter 直接调用。无需子进程管理，故障隔离较弱。
C. 两者独立发布，仍由窗口控制服务启停。需额外验证版本兼容和安装状态。
X. 其他，请说明

[Answer]: A

## Q3. 移动端和电脑端的消息契约由谁维护？

A. 在同一仓库维护一份共享协议规范与测试样例，Rust 和 Dart 分别实现，双方都跑一致性测试。
B. 独立维护可生成两端类型的协议定义，新增一个规范单元，构建时校验生成结果。
C. Rust 端维护协议与样例，Flutter 依据发布版本适配并做兼容性测试。
X. 其他，请说明

[Answer]: A

## Q4. 在满足真实依赖的前提下，是否允许独立单元并行开发？

A. 接口约定后可用模拟数据并行开发，集成验收仍须连接真实组件。
B. 所有单元串行开发，依赖方使用已可运行的真实组件。
C. 仅允许互无依赖的单元并行，有依赖时等待真实组件可用。
X. 其他，请说明

[Answer]: A

## Consolidated Summary Confirmation

Does this all look correct before I generate the artifact?

- Looks correct
- Request changes

[Answer]: Looks correct

