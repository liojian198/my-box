# PhoneBox · U2 核心服务功能设计

依据[用户故事](../../../inception/user-stories/stories.md)和[接口契约 C2、C3](../../../inception/contract-design/contract-summary.md)。邀请有效期仍为 120 秒，电脑确认前不得读取或控制。重连须重新认证，不重放旧操作。每题在 [Answer]: 后填字母，A 为建议，选 X 请说明。

## Q1. [产品] 电脑同时连接有线网络和 Wi-Fi 时，新邀请展示哪个地址？

A. 默认展示系统首选的可用局域网地址，允许用户切换。切换时重新签发邀请，旧码失效。
B. 有多个可用局域网地址时先让用户选一个，再生成邀请。只有一个时直接使用。
X. Other (please specify)

[Answer]: A

## Q2. [产品] 手机提交有效配对码后，在电脑确认前断线，如何处理这次邀请？

A. 取消待确认请求并作废邀请。电脑提示重新生成，手机需使用新码，旧确认操作失效。
B. 保留原邀请至原到期时间，仅允许原待配对设备在能证明同一身份时恢复请求，电脑须重新核对。无法证明时需换新码。
X. Other (please specify)

[Answer]: A

## Q3. [产品] 同一已配对面板重新认证成功，但旧连接尚未被判定离线，如何处理？

A. 立即由新会话接替，关闭旧会话并取消其尚未执行的写入。新会话取得权限和完整快照后才可操作。
B. 保留旧会话，暂时拒绝新连接。等旧连接关闭或达到已有的 15 秒无消息超时后再按重连策略尝试，恢复可能较慢。
X. Other (please specify)

[Answer]: A

两种方式均只保留一个有效订阅，不影响其他已配对面板。已开始执行的写入以主机实际读回为准。

## Consolidated Summary Confirmation

生成 U2 功能设计文档前，请确认以下三项选择是否正确？

- Looks correct
- Request changes

[Answer]: Looks correct
