# PhoneBox · U3 桌面设置非功能需求

沿用[桌面功能规格](../functional-design/functional-spec.md)和[核心启动目标](../../u2-core/nfr-requirements/performance-requirements.md)。Windows、macOS、Linux 分别验收。以下时间和比例为候选目标，尚未实测。每题在 [Answer]: 后填字母，A 为建议方案，选 X 请说明。

## Q1. [产品] 启动核心服务后，桌面端最多等待多久才提示启动超时？

从发起子进程起计。若已明确失败则立即提示。超时后关闭管理管道，提示核对退出状态，确认旧实例退出后才允许重试。已有主机身份时每平台 20 次至少 19 次在 3 秒内就绪的目标不变。

A. 10 秒，给首次创建主机身份和慢设备留出时间。
B. 5 秒，更早提示失败，首次启动较慢时可能需要重试。
X. Other (please specify)

[Answer]: A

## Q2. [测试] 用户确认关窗后，正常停服和退出要在多久内完成？

从确认关窗到核实核心已退出，每平台测试 20 次，至少 19 次符合所选时限。超时仍须提示并核实退出，不自动强杀。每次都必须停止监听、拒绝新控制且无残留实例。

A. 3 秒。
B. 5 秒。
X. Other (please specify)

[Answer]: B

## Q3. [测试] 桌面端要覆盖多大的文字放大比例？

在每个平台可调整窗口的情况下，以默认字号为基准。各档均须能用键盘完成配对审批、权限管理、解除配对和关窗确认。允许滚动，焦点和关键提示不得被遮挡。

A. 验证 100%、150%、200% 三档。
B. 首版验证 100%、150% 两档，200% 另记探索性测试结果。
X. Other (please specify)

[Answer]: B

## Consolidated Summary Confirmation

Does this all look correct before I generate the artifact?

- Looks correct
- Request changes

[Answer]: Looks correct
