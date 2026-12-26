# PhoneBox · U4 移动面板非功能需求

依据[移动面板功能规格](../functional-design/functional-spec.md)和[需求 NFR3、NFR6](../../../inception/requirements-analysis/requirements.md)。以下为候选验收目标，尚未实测。在每个 [Answer]: 后填字母，选 X 请补充说明。

## Q1. [测试] 首版正式验收哪些系统文字放大档位？

Android、iOS、iPadOS 分别在横竖屏测试，取系统最接近的可用档位并记录实际设置。允许滚动，须能完成配对、切换主机和音量操作，状态提示不得被遮挡。探索性测试也记录问题。

A. 正式验收默认、约 150%，约 200% 做探索性测试，与桌面端一致。
B. 默认、约 150%、约 200% 全部正式验收。
X. 其他，请说明。

[Answer]: A

## Q2. [产品] 回到前台后，多久应能看到最新状态？

沿用九组平台组合。单主机、单面板、稳定局域网，已配对且主机在线。每组从后台停留 30 秒后返回前台，计时从收到前台事件到重新认证、刷新权限并首次呈现完整快照。每组 20 次至少 19 次达标，失败计入总次数。等待期间禁止控制，超出目标不改变既定连接超时或重试策略。

A. 3 秒内，优先缩短恢复等待。
B. 5 秒内，给慢设备和网络恢复留出时间。
X. 其他，请说明。

[Answer]: B

## Consolidated Summary Confirmation

Does this all look correct before I generate the artifact?

- Looks correct
- Request changes

[Answer]: Looks correct
