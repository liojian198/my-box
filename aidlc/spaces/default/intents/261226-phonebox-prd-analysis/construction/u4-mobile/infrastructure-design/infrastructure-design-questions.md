# PhoneBox · U4 移动端基础设施设计

每题在 [Answer]: 后填写字母。选择 X 时请写明方案。本次仅确定设计，不上传应用或测试数据。

## Q1 首轮联测如何向测试人员分发移动端安装包？

A. 仅用受控测试设备。Android 通过受限渠道提供签名 APK，iPhone 和 iPad 由开发人员在已配置的测试设备上直接安装。无需上传到测试商店，新增设备需要人工配置。
B. Android 通过受限渠道提供签名 APK，iPhone 和 iPad 使用 TestFlight 内部测试。便于远程更新，需具备相应的 Apple 开发者账号和内部测试权限。
C. Android 通过 Google Play 内部测试，iPhone 和 iPad 通过 TestFlight 内部测试。两端均需配置发布账号、签名和测试人员权限。
X. Other (please specify)

[Answer]: X

## Q2 如何收集移动端联测记录，与主机记录核对？

九组平台均从预热前开始采集，按测试轮次、脱敏会话、批次或请求关联两端记录。保留校时误差与首次呈现证据，另用外部高速录像核对。排除配对码、二维码载荷、凭据和原始通信帧。缺少记录或校时误差影响结论时复测。

A. 测试结束后，由测试人员手动导出临时脱敏文件，在测试电脑上离线合并。无需持续连接电脑，需逐轮核对文件并清理临时副本。
B. 测试电脑通过 USB 和平台调试工具持续采集脱敏事件，自动合并。便于重复测试，但需配置工具并验证采集开销。采集通道中断时标记证据缺口。
X. Other (please specify)

[Answer]: B

## Q3 请补充 Q1 的自定义分发方案

首轮联测中，Android、iPhone 和 iPad 分别如何获取并安装测试包？若某个平台暂不参与，请注明。

[Answer]: 直接在本地跑起来，不上平台

## Consolidated Summary Confirmation

生成基础设施设计文档前，请确认以上选择是否正确。

- Looks correct
- Request changes

[Answer]: Looks correct
