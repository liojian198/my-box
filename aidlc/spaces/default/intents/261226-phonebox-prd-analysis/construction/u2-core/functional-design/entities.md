# U2 核心数据模型

标识均为非空不透明值，序号为 0 至 9007199254740991 的整数。时刻使用 UTC 毫秒，期限用单调计时。各条约束未指定默认值时必须显式提供。关系从当前实体指向目标，按每条当前实体计数，表达业务关联，不要求历史记录长期保存。

```yaml
entities:
  - name: PairingInvite
    description: 一次性邀请
    attributes:
      - {name: inviteId, type: 标识, required: true, unique: true}
      - {name: address, type: 地址端口, required: true, unique: false}
      - {name: expiry, type: 时刻, required: true, unique: false}
      - {name: consumed, type: 布尔, required: true, unique: false}
      - {name: pendingIdentity, type: 标识, required: false, unique: false}
      - {name: state, type: 枚举, required: true, unique: false}
    constraints: ["仅一个有效邀请，状态为 issued、pending、consumed、invalid，consumed 初始为假，仅成功时为真。待核对身份只在 pending 必填"]
    relationships:
      - {direction: "PairingInvite -> Pairing", cardinality: "0..1"}
  - name: Pairing
    description: 主机与面板之间的持久授权
    attributes:
      - {name: pairingId, type: 标识, required: true, unique: true}
      - {name: hostIdentity, type: 标识, required: true, unique: false}
      - {name: panelIdentity, type: 标识, required: true, unique: false}
      - {name: grant, type: 动作集, required: true, unique: false}
      - {name: grantRevision, type: 序号, required: true, unique: false}
      - {name: credentialRef, type: 保护存储引用, required: true, unique: false}
    constraints: ["同一主机与面板身份对至多一条有效绑定。授权仅含 volume、mute 的子集，初始空集，版本从零递增"]
    relationships:
      - {direction: "Pairing -> PanelSession", cardinality: "0..*"}
  - name: PanelSession
    description: 认证后的独立会话
    attributes:
      - {name: sessionId, type: 标识, required: true, unique: true}
      - {name: pairingId, type: 标识, required: true, unique: false, references: Pairing.pairingId}
      - {name: state, type: 枚举, required: true, unique: false}
      - {name: revision, type: 序号, required: true, unique: false}
      - {name: counters, type: 计数集, required: true, unique: false}
      - {name: sentCount, type: 序号, required: true, unique: false}
      - {name: lastHeartbeatAt, type: 时刻, required: true, unique: false}
      - {name: lastValidAt, type: 时刻, required: true, unique: false}
      - {name: highWater, type: 序号, required: true, unique: false}
    constraints: ["状态为 syncing、live、closed。每个配对至多一条未关闭会话。版本、计数和已受理序号上界初始为零，未收到心跳前以认证时刻为基准"]
    relationships:
      - {direction: "PanelSession -> AudioCommand", cardinality: "0..*"}
  - name: AudioCommand
    description: 单个会话发起的目标值写入
    attributes:
      - {name: requestId, type: 标识, required: true, unique: true}
      - {name: action, type: 枚举, required: true, unique: false}
      - {name: requestedValue, type: 目标值, required: true, unique: false}
      - {name: commandSeq, type: 序号, required: true, unique: false}
      - {name: originSessionId, type: 标识, required: true, unique: false, references: PanelSession.sessionId}
      - {name: receivedAt, type: 时刻, required: true, unique: false}
      - {name: outcome, type: 枚举, required: true, unique: false}
      - {name: pairingId, type: 标识, required: true, unique: false, references: Pairing.pairingId}
      - {name: grantRevision, type: 序号, required: true, unique: false}
      - {name: outputId, type: 标识, required: true, unique: false, references: OutputState.outputId}
    constraints: ["序号从一递增，配对与会话一致。volume 取 0 至 100 的有限数，mute 取布尔值。结果为 pending、executing、ok、denied、timeout、changed、unavailable、failed"]
    relationships:
      - {direction: "AudioCommand -> OutputState", cardinality: "1"}
  - name: OutputState
    description: 默认输出的最近成功读回
    attributes:
      - {name: outputId, type: 标识, required: true, unique: true}
      - {name: actualVolume, type: 百分比, required: true, unique: false}
      - {name: muted, type: 布尔, required: true, unique: false}
      - {name: revision, type: 序号, required: true, unique: false}
      - {name: writable, type: 布尔, required: true, unique: false}
    constraints: ["当前至多一项，实际音量为 0 至 100。无设备时整项为空。设备引用指向提交时的身份，切换后不得据引用写旧设备"]
    relationships:
      - {direction: "OutputState -> AudioCommand", cardinality: "0..*"}
```

DeviceTrust 管理邀请与配对，SessionHub 管理会话，AudioControl 管理请求与输出。只有有效绑定及受保护身份跨运行保留。请求缓存和会话内部计数随连接释放，诊断只保留脱敏汇总。计数集分别统计断线、恢复、拒绝、失败、超时及批次跳过。指标批次由 U1 持有，U2 仅分发最新值。
