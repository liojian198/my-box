# U2 权限、会话与输出规则

```yaml
rules:
  - id: BR2.1
    statement: 单实例
    category: policy
    applies_to: 服务
    trigger: 启动或失去监督
    logic: 若父进程与管理通道均有效且无旧实例，则允许监听；任一失效即拒绝新写并清理退出
    violation: 报告冲突或启动原因，不能另开实例
    source: FR1
  - id: BR2.2
    statement: 地址与邀请
    category: constraint
    applies_to: 邀请
    trigger: 签发或切换
    logic: 若地址可用则先废旧再签发，默认系统首选局域网地址，期限 120 秒
    violation: 无地址则不发码，旧请求不得复活
    source: FR2
  - id: BR2.3
    statement: 一次核对
    category: authorization
    applies_to: 邀请
    trigger: 提交、确认或断线
    logic: 若未过期且未占用则仅允许一条连接占用；确认时再次核对邀请、身份和连接，原子消费并创建只读绑定
    violation: 拒绝、占用方断线、到期或重启使邀请作废，竞争失败者不得取消占用者
    source: FR2
  - id: BR2.4
    statement: 身份保护
    category: authorization
    applies_to: 管理与面板
    trigger: 连接或恢复
    logic: 若主机身份、加密连接及设备凭据验证通过才允许恢复，管理请求仅来自专用本机通道
    violation: 拒绝异常连接，禁止记录原始帧、二维码、码值或凭据
    source: NFR4
  - id: BR2.5
    statement: 最新状态
    category: policy
    applies_to: 订阅
    trigger: 认证或刷新
    logic: 若认证成功则先发完整快照后发连续增量，保留来源、缺项原因、单位及原采样时间
    violation: 发现缺口请求刷新时重发当前快照，不补历史
    source: FR5
  - id: BR2.6
    statement: 慢端隔离
    category: constraint
    applies_to: 指标
    trigger: 每 500 ms 的常规批次到达
    logic: 若消费者落后则只保留最新批次，按序号统计跳过量，各面板独立分发
    violation: 不得等待慢源或阻塞音频，故障指标不填零
    source: NFR1
  - id: BR2.7
    statement: 授权串行化
    category: authorization
    applies_to: 配对
    trigger: 修改权限或开始写入
    logic: 若当前配对、权限版本与动作均有效则允许写入。修改按配对排序，持久化成功才递增版本并通知
    violation: 撤权取消排队写入但保留查看，损坏时禁写，记录拒绝
    source: FR4
  - id: BR2.8
    statement: 解绑隔离
    category: authorization
    applies_to: 配对
    trigger: 解除或恢复
    logic: 若解绑有效则使目标凭据失效、取消待写并关闭目标订阅；他机及其他配对不变
    violation: 旧凭据返回 revoked，普通撤权仍允许只读恢复
    source: FR4
  - id: BR2.9
    statement: 设备读回
    category: validation
    applies_to: 默认输出
    trigger: 执行音频命令
    logic: 若目标合法、输出匹配且可写，则只写当前默认设备并读回，同一设备成功读回才返回成功
    violation: 越界拒绝，输出缺失、切换或失败时刷新实际值且不报成功
    source: FR8
  - id: BR2.10
    statement: 跨面板排序
    category: constraint
    applies_to: 音频队列
    trigger: 请求出队
    logic: 若排队未满 2 秒则逐条重新校验并串行执行，向全部有效订阅广播有序读回
    violation: 到期拒绝，迟到回执不改变当前输出
    source: FR9
  - id: BR2.11
    statement: 请求去重
    category: policy
    applies_to: 请求
    trigger: 收到动作
    logic: 若会话与序号有效且未受理则先登记后入队，完成结果最多保留 60 秒或至会话关闭
    violation: 重复返回已有状态，异载荷冲突，低于或等于上界且无缓存返回过期
    source: FR9
  - id: BR2.12
    statement: 唯一订阅
    category: policy
    applies_to: 会话
    trigger: 重认证成功或断线
    logic: 若同一配对重认证成功则原子替换旧会话并取消其待写，确认新权限和快照后开放操作
    violation: 拒绝旧会话及离线重放，每 5 秒心跳，15 秒无有效消息关闭会话
    source: FR10
  - id: BR2.13
    statement: 诊断计数
    category: calculation
    applies_to: 主机与会话
    trigger: 发生事件
    logic: 若首次发生一次事件则累计对应类别，按会话与批次序号核对发送量
    violation: 缺少客户端呈现数据时标为待核对，不推断送达
    source: NFR5
```

| 编号 | 约束 | 来源 |
|---|---|---|
| BR2.1 | 单实例 | FR1 |
| BR2.2 | 地址与邀请 | FR2 |
| BR2.3 | 一次核对 | FR2 |
| BR2.4 | 身份保护 | NFR4 |
| BR2.5 | 最新状态 | FR5 |
| BR2.6 | 慢端隔离 | NFR1 |
| BR2.7 | 授权串行化 | FR4 |
| BR2.8 | 解绑隔离 | FR4 |
| BR2.9 | 设备读回 | FR8 |
| BR2.10 | 跨面板排序 | FR9 |
| BR2.11 | 请求去重 | FR9 |
| BR2.12 | 唯一订阅 | FR10 |
| BR2.13 | 诊断计数 | NFR5 |

BR2.2、BR2.3、BR2.12 分别落实[三项确认](functional-design-questions.md)。BR2.5、BR2.6 同时覆盖 FR6 的多显卡与缺项保真，BR2.9–BR2.11 支撑 NFR2 的读回验证。
