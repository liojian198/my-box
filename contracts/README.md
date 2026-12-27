# PhoneBox 接口样例 v1

- C1 直接引用 phonebox-metrics 的 Batch 和 MetricSample。无显卡时仅对缺项允许空 memoryKind，有效显存必须是 shared 或 dedicated。该解释待双端确认。固定 10 分钟以 1200 计划轮次为分母，缺轮不得以后续批次补齐。
- C2 为专用标准流 LF 分帧，单行不超过 1 MiB，UTF-8 JSON。请求携带 runId、requestId。ready.features 中的 inviteAddress、certificateFingerprint、inviteInvalidated 与地址列表是待联调扩展。邀请必须使用已监听地址，指纹为证书 DER 的 SHA-256 小写十六进制串。设备缓存键为 pairingId 与 grantRevision。未验证旧身份不得返回 existingPairingId，需用户在原列表手工解绑。
- C3 在 WSS /v1/panel 发送文本 JSON，每帧上限 1 MiB。双方先比对指纹再发码。主版本 1，次版本 0。每个新会话从完整快照开始。输出实际读回的 revision 与 result、delta 共用，状态仅按 snapshot 和 delta 推进。握手期 revoked 可无 sessionId。恢复按当前受信主机和尝试代次清理目标，无权处理其他主机。
- 下列文件仅供结构对照，所有标识和身份均为虚构数据，不可用于认证。
