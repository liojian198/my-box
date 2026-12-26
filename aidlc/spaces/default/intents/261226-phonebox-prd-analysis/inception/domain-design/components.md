# PhoneBox v0.1 组件目录

依据[需求](../requirements-analysis/requirements.md)、[用户故事](../user-stories/stories.md)与[设计答复](domain-design-questions.md)。下列为逻辑职责，部署方式与接口字段类型另定。

```yaml
components:
  - name: DesktopConsole
    summary: "电脑设置与服务启停"
    behaviour: "单窗口并列配对入口和设备行。启动失败可重试，重复打开不重复启动，最小化继续运行。关窗先提示，取消保持在线，确认后停止活动会话、采集和写入。"
    responsibilities: ["电脑设置与服务启停"]
    depends_on: [{"component":"SessionHub","interaction":"启停服务","style":"sync"},{"component":"DeviceTrust","interaction":"管理配对和权限","style":"sync"}]
    dependents: []
    external_dependencies: [{"name":"Flutter桌面窗口","kind":"other","purpose":"确认与提示"}]
    entities: [{"name":"ServiceRun","identifier":"runId","attributes":["runId","phase","failureReason"],"references":[]}]
  - name: MobilePanel
    summary: "移动面板与交互"
    behaviour: "预设单页适配安全区和横竖屏，前台默认常亮且可关闭，后台释放。只读时展示实测音量和静音，禁用控件并说明须在电脑授权。拖动仅本地预览，松手复核目标和权限后提交一次，失败撤回预览。负责首帧呈现、呈现前覆盖及会话结束未呈现计数，按会话汇总。"
    responsibilities: ["移动面板与交互负责首帧呈现、呈现前覆盖及会话结束未呈现计数，按会话汇总。"]
    depends_on: [{"component":"HostDirectory","interaction":"选择目标","style":"sync"},{"component":"PanelLink","interaction":"订阅状态与提交操作","style":"async"}]
    dependents: []
    external_dependencies: [{"name":"Flutter移动端","kind":"other","purpose":"屏幕与辅助功能"}]
    entities: [{"name":"PanelView","identifier":"viewId","attributes":["viewId","keepAwake","previewVolume","confirmedVolume","mute","freshness","firstPresentedCount","supersededCount","unfinishedCount","hostId"],"references":[{"entity":"KnownHost","relationship":"通过 hostId 关联","owned_by":"HostDirectory"}]}]
  - name: HostDirectory
    summary: "保存主机列表与上次选择"
    behaviour: "以稳定身份区分同名主机，保留上次选择。空列表进入配对，目标失败时保留离线提示，禁止自动改连。解除配对后清除相应凭据引用。"
    responsibilities: ["保存主机列表与上次选择"]
    depends_on: []
    dependents: [{"component":"MobilePanel","interaction":"选择目标"},{"component":"PanelLink","interaction":"读取身份并保存配对"}]
    external_dependencies: [{"name":"系统安全存储","kind":"other","purpose":"保存本机凭据"}]
    entities: [{"name":"KnownHost","identifier":"hostId","attributes":["hostId","displayName","address","identityHint","credentialRef","lastSelected"],"references":[]}]
  - name: PanelLink
    summary: "移动连接与恢复"
    behaviour: "扫码或手填后核对身份。切换主机增加连接代次，清空旧请求，丢弃迟到消息。断线标过期并禁写，自动重连取得完整状态及权限后恢复，不重放命令。解除配对停止重试。记录唯一接收样本，负责离线判定、重试和控制确认超时。"
    responsibilities: ["移动连接与恢复记录唯一接收样本，负责离线判定、重试和控制确认超时。"]
    depends_on: [{"component":"SessionHub","interaction":"配对与双向会话","style":"async"},{"component":"HostDirectory","interaction":"读取身份并保存配对","style":"sync"}]
    dependents: [{"component":"MobilePanel","interaction":"订阅状态与提交操作"}]
    external_dependencies: [{"name":"移动系统权限","kind":"other","purpose":"相机和局域网访问"}]
    entities: [{"name":"LinkAttempt","identifier":"attemptId","attributes":["attemptId","generation","state","lastRevision","receivedCount","lastHeartbeatAt","hostId","sessionId"],"references":[{"entity":"KnownHost","relationship":"通过 hostId 关联","owned_by":"HostDirectory"},{"entity":"PanelSession","relationship":"通过 sessionId 关联","owned_by":"SessionHub"}]}]
  - name: SessionHub
    summary: "电脑端会话与状态分发"
    behaviour: "按主机和面板身份认证，订阅当前快照后按序号增量分发，隔离慢连接。权限变更立即更新会话，解除配对仅关闭目标订阅。控制请求附身份和请求标识，诊断按会话脱敏计数。停服时停止新请求、采集和控制执行。分配不可复用的会话标识，记录按面板发送的样本，关闭旧会话时作废待执行请求。"
    responsibilities: ["电脑端会话与状态分发分配不可复用的会话标识，记录按面板发送的样本，关闭旧会话时作废待执行请求。"]
    depends_on: [{"component":"DeviceTrust","interaction":"验证身份与订阅权限变更","style":"event"},{"component":"MetricCollector","interaction":"订阅指标","style":"event"},{"component":"AudioControl","interaction":"提交指令与订阅读回","style":"async"}]
    dependents: [{"component":"DesktopConsole","interaction":"启停服务"},{"component":"PanelLink","interaction":"配对与双向会话"}]
    external_dependencies: [{"name":"局域网加密通道","kind":"other","purpose":"认证与传输"}]
    entities: [{"name":"PanelSession","identifier":"sessionId","attributes":["sessionId","state","revision","counters","sentCount","lastHeartbeatAt","pairingId"],"references":[{"entity":"Pairing","relationship":"通过 pairingId 关联","owned_by":"DeviceTrust"}]}]
  - name: DeviceTrust
    summary: "主机端配对与授权裁决"
    behaviour: "一次性邀请原子消费，电脑确认后建立只读关系。授权持久化至撤权或解除配对。重启复核，异常拒绝写入。撤权与实际写入按配对关系串行裁决，解除配对使旧凭据失效。验证邀请时限，重新签发或重启立即废止未消费的旧邀请。"
    responsibilities: ["主机端配对与授权裁决验证邀请时限，重新签发或重启立即废止未消费的旧邀请。"]
    depends_on: []
    dependents: [{"component":"DesktopConsole","interaction":"管理配对和权限"},{"component":"SessionHub","interaction":"验证身份与订阅权限变更"},{"component":"AudioControl","interaction":"执行时复核权限"}]
    external_dependencies: [{"name":"系统保护存储","kind":"other","purpose":"保存授权与身份凭据"}]
    entities: [{"name":"Pairing","identifier":"pairingId","attributes":["pairingId","hostIdentity","panelIdentity","grant","grantRevision","credentialRef"],"references":[]},{"name":"PairingInvite","identifier":"inviteId","attributes":["inviteId","expiry","consumed","pendingIdentity"],"references":[]}]
  - name: MetricCollector
    summary: "系统采集及硬件能力探测"
    behaviour: "每秒两轮常规采集，按实际时间差计算网络和磁盘速率。首次及计数器回绕重建基线。独立探测 GPU、显存和两种温度，区分统一内存、无权限、不支持和失败。慢源保留实际采样时间，缺项不填零。对每个采样批次生成唯一标识并记录采样完成时刻。"
    responsibilities: ["系统采集及硬件能力探测对每个采样批次生成唯一标识并记录采样完成时刻。"]
    depends_on: []
    dependents: [{"component":"SessionHub","interaction":"订阅指标"}]
    external_dependencies: [{"name":"桌面系统计数器与驱动","kind":"other","purpose":"读取负载和传感器"}]
    entities: [{"name":"MetricSample","identifier":"sampleId","attributes":["sampleId","metricName","source","value","unit","sampledAt","availability","memoryKind"],"references":[]}]
  - name: AudioControl
    summary: "默认输出与指令执行"
    behaviour: "主机按处理顺序去重并逐条复核权限。只允许音量和静音，拒绝越界值。锁定本次输出身份，写后读回，设备变化或失败不得误报成功。发布带版本的实际状态。按会话顺序号和请求标识去重，保留已受理序号上界至会话结束。"
    responsibilities: ["默认输出与指令执行按会话顺序号和请求标识去重，保留已受理序号上界至会话结束。"]
    depends_on: [{"component":"DeviceTrust","interaction":"执行时复核权限","style":"sync"}]
    dependents: [{"component":"SessionHub","interaction":"提交指令与订阅读回"}]
    external_dependencies: [{"name":"桌面音频接口","kind":"other","purpose":"读取和控制默认输出"}]
    entities: [{"name":"AudioCommand","identifier":"requestId","attributes":["requestId","action","requestedValue","commandSeq","originSessionId","receivedAt","outcome","pairingId"],"references":[{"entity":"Pairing","relationship":"通过 pairingId 关联","owned_by":"DeviceTrust"},{"entity":"PanelSession","owned_by":"SessionHub","relationship":"通过 originSessionId 关联"}]},{"name":"OutputState","identifier":"outputId","attributes":["outputId","actualVolume","muted","revision","writable"],"references":[]}]
```

## 组件图

```mermaid
flowchart TD
  DesktopConsole -->|启停服务| SessionHub
  DesktopConsole -->|管理配对和权限| DeviceTrust
  MobilePanel -->|选择目标| HostDirectory
  MobilePanel -->|订阅状态与提交操作| PanelLink
  PanelLink -->|配对与双向会话| SessionHub
  PanelLink -->|读取身份并保存配对| HostDirectory
  SessionHub -->|验证身份与订阅权限变更| DeviceTrust
  SessionHub -->|订阅指标| MetricCollector
  SessionHub -->|提交指令与订阅读回| AudioControl
  AudioControl -->|执行时复核权限| DeviceTrust
```

文字说明：电脑设置窗口管理服务和信任关系。移动面板通过主机目录选择目标，由移动连接向电脑会话发起订阅和操作。电脑会话依赖授权、采集与音频组件，音频执行前再次核对授权。箭头表示调用或发起订阅，返回数据沿已建通道回传。

## 组件摘要

| Component | Purpose | Depends On | Dependents | Entities Owned |
| --- | --- | --- | --- | --- |
| DesktopConsole | 电脑设置与服务启停 | SessionHub、DeviceTrust | 无 | ServiceRun |
| MobilePanel | 移动面板与交互 | HostDirectory、PanelLink | 无 | PanelView |
| HostDirectory | 保存主机列表与上次选择 | 无 | MobilePanel、PanelLink | KnownHost |
| PanelLink | 移动连接与恢复 | SessionHub、HostDirectory | MobilePanel | LinkAttempt |
| SessionHub | 电脑端会话与状态分发 | DeviceTrust、MetricCollector、AudioControl | DesktopConsole、PanelLink | PanelSession |
| DeviceTrust | 主机端配对与授权裁决 | 无 | DesktopConsole、SessionHub、AudioControl | Pairing、PairingInvite |
| MetricCollector | 系统采集及硬件能力探测 | 无 | SessionHub | MetricSample |
| AudioControl | 默认输出与指令执行 | DeviceTrust | SessionHub | AudioCommand、OutputState |

## 实体归属

| Entity | Owning Component | Identifier | Attributes | References |
| --- | --- | --- | --- | --- |
| ServiceRun | DesktopConsole | runId | runId, phase, failureReason | 无 |
| PanelView | MobilePanel | viewId | viewId, keepAwake, previewVolume, confirmedVolume, mute, freshness, firstPresentedCount, supersededCount, unfinishedCount, hostId | 通过 hostId 关联 HostDirectory.KnownHost |
| KnownHost | HostDirectory | hostId | hostId, displayName, address, identityHint, credentialRef, lastSelected | 无 |
| LinkAttempt | PanelLink | attemptId | attemptId, generation, state, lastRevision, receivedCount, lastHeartbeatAt, hostId, sessionId | 通过 hostId 关联 HostDirectory.KnownHost、通过 sessionId 关联 SessionHub.PanelSession |
| PanelSession | SessionHub | sessionId | sessionId, state, revision, counters, sentCount, lastHeartbeatAt, pairingId | 通过 pairingId 关联 DeviceTrust.Pairing |
| Pairing | DeviceTrust | pairingId | pairingId, hostIdentity, panelIdentity, grant, grantRevision, credentialRef | 无 |
| PairingInvite | DeviceTrust | inviteId | inviteId, expiry, consumed, pendingIdentity | 无 |
| MetricSample | MetricCollector | sampleId | sampleId, metricName, source, value, unit, sampledAt, availability, memoryKind | 无 |
| AudioCommand | AudioControl | requestId | requestId, action, requestedValue, commandSeq, originSessionId, receivedAt, outcome, pairingId | 通过 pairingId 关联 DeviceTrust.Pairing、通过 originSessionId 关联 SessionHub.PanelSession |
| OutputState | AudioControl | outputId | outputId, actualVolume, muted, revision, writable | 无 |

## 外部依赖

| Component | Dependency | Kind | Purpose |
| --- | --- | --- | --- |
| DesktopConsole | Flutter桌面窗口 | other | 确认与提示 |
| MobilePanel | Flutter移动端 | other | 屏幕与辅助功能 |
| HostDirectory | 系统安全存储 | other | 保存本机凭据 |
| PanelLink | 移动系统权限 | other | 相机和局域网访问 |
| SessionHub | 局域网加密通道 | other | 认证与传输 |
| DeviceTrust | 系统保护存储 | other | 保存授权与身份凭据 |
| MetricCollector | 桌面系统计数器与驱动 | other | 读取负载和传感器 |
| AudioControl | 桌面音频接口 | other | 读取和控制默认输出 |

## 划分依据

| 组件 | 独立原因 |
| --- | --- |
| DesktopConsole | 窗口生命周期短于授权记录 |
| MobilePanel | 界面草稿不得改变主机事实 |
| HostDirectory | 主机选择跨应用启动保留 |
| PanelLink | 网络会话与页面旋转独立 |
| SessionHub | 面板连接可并存且独立断开 |
| DeviceTrust | 独立持有写权限的最终决定权 |
| MetricCollector | 平台驱动变化不影响配对状态 |
| AudioControl | 系统写入有副作用，须独立排序和核对 |

### 边界方案与权衡

- A（采用）将 DeviceTrust 与 SessionHub 分开。断线不影响持久授权，撤权和执行可共用明确的裁决点。代价是传播权限变更，后续可保留接口并合并实现。
- B 将授权放进会话组件。初始调用少，但重启恢复和多连接失效容易互相影响，拆出时要迁移授权状态。
- Alternatives Rejected（已批准）：采用 A，未采用 B。两者的状态生命周期不同，详见 [ADR-001](decisions.md)。

## 关键场景与验收追踪

| 故事 | 核心路径与验证重点 |
| --- | --- |
| US1.1 | DesktopConsole → SessionHub。取消关窗不影响会话。确认后停止服务，重开不重复启动。 |
| US1.2 | MobilePanel → PanelLink → SessionHub → DeviceTrust。相机不可用时手填，错误或过期凭据不建档，确认前不开放订阅。 |
| US1.3 | HostDirectory 恢复上次选择，PanelLink 切换代次。切换后清空预览和待发动作，旧会话回执不得跨主机更新。 |
| US2.1 | MetricCollector → 已订阅的 SessionHub → 面板。CPU、内存、网络和磁盘必须实测。缺失不得冒充零值。 |
| US2.2 | MobilePanel 保持单页自适应，退出前台释放常亮，返回先刷新权限。用文字描述不可操作原因，提供控件读屏信息。 |
| US3.1 | DesktopConsole → DeviceTrust。撤权仅禁写，解除配对停止目标订阅。AC3.1.3 要求乙在甲解除配对后仍可查看和调音，乙重连后权限不变。 |
| US3.2 | 松手只发一次，按配对、请求标识去重。AudioControl 顺序执行，所有面板仅接受更新版本的读回值。超时显示未知并查询现状，不重复执行。 |
| US4.1 | PanelLink 断线禁写，重连先验身份、权限和快照。两次恢复均不得重复订阅。撤销凭据后停止重试。 |

## 验证边界

三种桌面与三种移动平台分别测试。单主机、单前台面板、同一局域网内，指标采样到首次呈现 P95 ≤ 200 ms，音量和静音分别从松手或点击到读回呈现 P95 ≤ 500 ms。记录发送、缺失、覆盖、超时和时钟误差，多面板另测隔离与顺序。日志排除凭据和二维码。九组均待测。电脑本地按键调音后的主动同步仍为已接受风险。

### 移动端呈现与验收对账（NFR1、NFR5）

统计单位为一次常规指标采样批次。使用主机标识、会话标识、样本标识关联两端记录，另记帧号及单调时钟时间。每个会话单独核算，同一批次发往两个面板时分别计算。补发使用原标识，重复接收和重复绘制不重复计数。

| 负责组件 | 记录事件 | 核对方式 |
| --- | --- | --- |
| MetricCollector | 产生批次并记录采样完成时间 | 对照订阅期间应发给该会话的批次，区分未采到与采到未发 |
| SessionHub | 按会话记录已发送批次 | 只证明已发送，不能代替面板呈现 |
| PanelLink | 首次收到完整、有效的当前会话样本 | 去重后记录接收时刻，旧会话消息另计并丢弃 |
| MobilePanel | 样本首次出现在完成呈现的帧、呈现前被新值覆盖或结束时仍未呈现 | 在帧提交时绑定样本，在呈现反馈后计一次，不能用收到消息或更新组件的时间替代。旋转重建界面不重置会话计数 |

验收结束先停止取新样本，等待已提交帧的反馈后封存窗口。对比两端按标识去重的集合，发送数应等于接收数加未收到数，接收数应等于首次呈现数加呈现前覆盖数加结束未呈现数。已提交但无可靠呈现证据的样本单列为待核实，计入结束未呈现项，不假定已显示。记录缺失或等式不成立时先查证，不出达标结论。

仅对能关联的首次呈现样本计算校时后的采样至呈现延迟，报告同时列出全部计数及覆盖比例。平台若只能提供绘制完成时间，则标为代理测量，需通过外部观测校验后才能宣称达到端到端目标。测试记录按会话临时保存，使用脱敏标识，排除凭据及二维码内容。

对账示例：发送 100 批，收到 98 批，呈现 95 批，覆盖 2 批，结束未呈现 1 批。需报告未收到 2 批和呈现比例 95%，延迟分布只含 95 个有效样本。这是验收示例，实际结果仍待测。连接和控制时限见 [ADR-003](decisions.md#adr-003-状态订阅与操作读回)。

