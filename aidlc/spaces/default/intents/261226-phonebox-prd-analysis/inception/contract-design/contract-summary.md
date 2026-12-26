# PhoneBox v0.1 接口契约

依据[单元清单](../units-generation/unit-of-work.md)、[依赖图](../units-generation/unit-of-work-dependency.md)、[组件](../domain-design/components.md)、[需求](../requirements-analysis/requirements.md)、[ADR-003](../domain-design/decisions.md)及[确认答案](contract-design-questions.md)。首版无第三方公开 API。系统计数器、音频和安全存储均为内部适配器的依赖。

## Contracts

| # | Provider Unit | Consumer | Mechanism | Owner |
|---|---|---|---|---|
| C1 | U1 u1-metrics | U2 u2-core | Rust 最新值订阅 | U1 MetricCollector |
| C2 | U2 u2-core | U3 u3-desktop | 子进程标准流 JSON Lines | U2 DeviceTrust 与 SessionHub |
| C3 | U2 u2-core | U4 u4-mobile | WSS 双向 JSON | U2 SessionHub 与 AudioControl |

以下 TypeScript 类型仅描述跨语言数据。对象字段默认必填，数组按序，Id 为非空不透明字符串，Seq 为 0 至 9007199254740991 的整数，时间为 UTC 毫秒。C2、C3 每帧一个 UTF-8 JSON 对象，最多 1 MiB。格式错误或超限拒绝且不执行，无法关联时关闭通道。枚举严格匹配，未知可选字段忽略。以下字段、大小上限和握手细节为本次设计提案。

## C1 指标批次 · FR5、FR6、NFR1、NFR5

```ts
type Id = string
type Seq = number
type Metric = "cpu"|"ram"|"netUp"|"netDown"|"diskRead"|"diskWrite"|"gpu"|"vram"|"cpuTemp"|"gpuTemp"
type Sample = {sampleId:Id, metricName:Metric, source:Id, sampledAt:Seq,
  unit:"%"|"B/s"|"B"|"°C", memoryKind:"shared"|"dedicated"|null} &
  ({availability:"ok",value:number} |
   {availability:"warming"|"unsupported"|"denied"|"failed"|"timeout",value:null})
type Batch = {seq:Seq, completedAt:Seq, samples:Sample[]}
interface MetricCollector {
  subscribe(): AsyncIterable<Batch>
  stop(): Promise<void>
}
```

Rust 以有界最新值通道实现。每次运行从 1 编号，每 500 ms 发布，消费者按相邻差值减一累计跳过量。慢源独立采集，跨周期沿用原样本及时间，超出源的采集期限报告 timeout，下轮重试。停服结束订阅。CPU、RAM、GPU 为 0–100%，四项速率为非负 B/s，首个差分或计数器重置报 warming。显存为 B 且必须注明共享或独立，其余 memoryKind 为空。温度为 °C。仅接受有限值，缺失绝不填零。每个来源和指标组合在批内唯一，硬件不支持也须明确上报。

## C2 本机管理 · FR1、FR2、FR4、NFR4

```ts
type Grant = {volume:boolean,mute:boolean}
type Device = {pairingId:Id,panelIdentity:Id,grant:Grant,grantRevision:Seq}
type Invite = {inviteId:Id,address:string,hostIdentity:Id,code:string,expiresAt:Seq}
type Admin = {runId:Id,requestId:Id} & (
  {op:"list"|"invite"|"stop"} |
  {op:"decide",inviteId:Id,panelIdentity:Id,allow:boolean} |
  {op:"grant",pairingId:Id,expectedRevision:Seq,grant:Grant} |
  {op:"unpair",pairingId:Id,expectedRevision:Seq})
type Service = {runId:Id} & (
  {event:"ready",address:string} | {event:"failed",reason:string} |
  {event:"pending",inviteId:Id,panelIdentity:Id,comparison:string} |
  {event:"reply",requestId:Id,result:
    {kind:"devices",items:Device[]} | {kind:"invite",invite:Invite} |
    {kind:"ok"} | {kind:"error",code:"expired"|"conflict"|"invalid"|"storage"|"missing"}} |
  {event:"stopped"})
```

DesktopConsole 启动同包 U2 并传入新 runId。先建立系统父进程监督和专用管道，再监听并发 ready。stdin 收 Admin，stdout 发 Service，LF 分帧，stderr 仅脱敏诊断。启动失败提示原因，人工重试前核实旧实例退出。最小化或取消关窗不发 stop。确认关窗发 stop，停止接入和控制、断开会话、停止采集后发 stopped 并退出。父进程死亡或管道失效立即执行同样清理，无需等待回执。

list 返回 devices，invite 返回 invite，其余成功返回 ok 后刷新列表。拒绝旧 runId。同次运行重复请求只返回已有结果，换载荷报 conflict。DeviceTrust 串行校验 expectedRevision，持久化成功才递增版本并通知相关会话、回复桌面。撤权使排队写入失效，解除配对仅关闭目标设备会话。存储损坏禁写。

**Q5 B** 从发送 grant（含撤权）开始计时。3 秒无匹配回执，U3 标记结果未知、关闭管理管道，U2 退出，全部面板离线。提示用户重启，旧实例退出后新运行先 list 核对持久化权限。既可能已提交也可能未提交，禁止推断回滚或自动重发。测试分别在持久化前阻断请求和持久化后丢回执，检查重启后分别读到旧值和新值。普通成功撤权不影响其他面板。

## C3 局域网面板 · FR2–FR10、NFR1–NFR6

```ts
type Hello = {type:"hello",major:1,minor:Seq,features:string[],panelIdentity:Id} &
  ({mode:"pair",code:string}|{mode:"resume",pairingId:Id,credential:string})
type Output = {outputId:Id,actualVolume:number,muted:boolean,writable:boolean,revision:Seq}
type State = {device:Device,batch:Batch,output:Output|null}
type Command = {type:"control",requestId:Id,commandSeq:Seq,grantRevision:Seq,outputId:Id} &
  ({action:"volume",value:number}|{action:"mute",value:boolean})
type Frame<T> = {sessionId:Id} & T
type Client = Hello | Frame<Command|{type:"refresh"|"heartbeat"}>
type Server = {type:"pending",comparison:string} |
  {type:"welcome",sessionId:Id,hostId:Id,minor:Seq,features:string[],pairingId:Id,credential?:string} |
  {type:"reject",code:"version"|"expired"|"invalid"|"denied"|"revoked"|"identity"} |
  Frame<{type:"heartbeat"} |
    {type:"snapshot",revision:Seq,state:State} |
    {type:"delta",base:Seq,revision:Seq,changes:Partial<State>} |
    {type:"result",requestId:Id,status:"ok",output:Output} |
    {type:"result",requestId:Id,status:"pending"|"expired"|"conflict"|"denied"|"timeout"|"invalid"|"changed"|"unavailable"|"failed"}>
```

- PanelLink 连接 wss://主机:端口/v1/panel。二维码含地址、主机证书指纹和一次性码，先验指纹。手填首次连接先在两端核对实际 TLS 证书 SHA-256 指纹与电脑显示值，一致后才发送码。绑定后 HostDirectory 保存 hostId、地址、指纹及系统安全存储引用。指纹异常立即阻止。禁止记录码、完整二维码、凭据和原始帧。
- 首帧 hello，主版本不符返回 version 并关闭，提示升级并停止重试。次版本取较低者，特性取交集。配对码与当前邀请唯一关联，120 秒内仅一个待核对身份，pending 与桌面显示相同比对串。电脑核对并确认后原子消费并发 welcome，仅新配对下发随机设备凭据，默认两项权限均关闭。拒绝、到期、重发邀请或重启使旧邀请失效。确认前禁止订阅和控制。恢复需匹配凭据与配对身份，撤销后拒绝并提示重新配对。
- SessionHub 认证后每会话一次订阅，先发完整 snapshot。delta 至少替换一个完整字段，base 等于当前版本且 revision 为下一版本才应用。缺口禁写并 refresh 取完整快照。无默认输出为 null。切主机清空 PanelView 旧值和待发操作，过滤旧代次、会话及旧版本。前台恢复先刷新，旋转不重订阅。文字及读屏提示过期、只读和不可用。
- 音量取闭区间 0–100，松手只提交一次。静音传目标值。requestId 为 sessionId 加斜杠和递增十进制 commandSeq（从 1 开始）。按配对及请求去重，先登记 pending，同号异载荷拒绝。结果保留 60 秒或至会话关闭，过期且序号不大于已受理上界则返回 expired。全局串行写入，执行前重验会话、权限版本、动作授权及默认输出，排队满 2 秒拒绝。输出变化返回 changed，不可写返回 unavailable，失败后刷新。只对实际读回返回 ok，并向所有面板推送更新。按输出版本过滤旧回执，回执不推进会话增量版本。
- 手机提交后 2 秒无读回，标未知并 refresh，不重复写。双方每 5 秒心跳，认证后 15 秒无有效消息或明确断线立即离线禁写。连接尝试限 10 秒，等待人工确认受邀请期限约束。断线后依次等 1、2、4、8、16、30 秒，此后每次 30 秒，认证并收到快照后重置。切换主机取消重试。无离线补发或历史回放。

## Contract ownership

U1 变更由 U2 验证，U2 在 contracts/ 维护共享规格与脱敏样例，U3、U4 分别验证相应接口。新增字段只能可选，新增动作需协商，破坏性变更须提供方与受影响方共同批准、升级主版本并同步样例。C1 编译期检查，C2 同包发布，C3 独立升级。

## 验收

Rust 与 Dart 对照成功、拒绝、超时、重复、旧版本和缺失字段样例。三桌面系统分别模拟父进程被杀及管道关闭，核查无残留监听。每种桌面与 Android、iOS、iPadOS 共九组实测。按主机、会话和样本记录发送、收到、首次呈现、被覆盖及未完成计数，校时后采样完成至首次呈现 P95 ≤ 200 ms。音量、静音分别统计提交至显示读回 P95 ≤ 500 ms，失败与超时单列。另测双面板撤权隔离、并发、连续两次重连无重复订阅和执行。以上为验收条件，尚未实测。

## Open questions

| Contract | Question | Blocks |
|---|---|---|
| — | 暂无未决契约问题 | 无 |
