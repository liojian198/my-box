# PhoneBox · U1 系统指标采集

依据[实时负载验收条件 AC2.1.1–AC2.1.3](../../../inception/user-stories/stories.md)和[指标契约 C1](../../../inception/contract-design/contract-summary.md)。常规指标每 500 ms 发布，首次差分或计数器重置时显示等待，缺失不填零。下列选择决定实测时对照哪些系统读数。

每题在 [Answer]: 后填一个字母。A 是建议方案，选 X 请补充说明。

## Q1. [产品] 同时使用有线和无线网络时，面板上的上下行速率代表什么？

A. 所有已连接物理网卡的合计，排除回环与虚拟隧道，避免同一流量重复统计。
B. 只统计默认路由对应的接口，标明接口名称。切换接口后重新建立差分基线，其他网卡上的传输不计入。
X. Other (please specify)

[Answer]: A

## Q2. [产品] 多块磁盘同时读写时，面板显示哪个范围？

A. 汇总本机所有物理磁盘，包括外接盘。同一设备不叠加分区或逻辑卷计数，排除网络盘。
B. 只统计系统卷的读写，标明统计范围。其他卷的负载不计入。
X. Other (please specify)

[Answer]: A

## Q3. [产品] 电脑同时有集成显卡和独立显卡时，如何报告 GPU 指标？

A. 按显卡分别提供使用率、显存和温度，每组保留设备标识和可用状态，便于区分两张卡的负载。
B. 只报告当前驱动主显示器的显卡，标明设备名称。其他显卡的计算负载不会显示。
X. Other (please specify)

[Answer]: A

## Consolidated Summary Confirmation

生成 U1 功能设计文档前，请确认以上统计口径是否正确？

- Looks correct
- Request changes

[Answer]: Looks correct
