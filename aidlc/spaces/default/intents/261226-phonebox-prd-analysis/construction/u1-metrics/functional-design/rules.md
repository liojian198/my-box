# U1 采集和校验规则

```yaml
rules:
  - id: BR1.1
    statement: 整机占用率
    category: calculation
    applies_to: cpu、ram
    trigger: 完成常规读取
    logic: 如总处理时间增量有效，则按所有逻辑处理器忙时增量之和除以总时增量之和计算百分比。内存按系统物理总量减可用量后除以总量换算百分比，记录平台可用量定义
    violation: 首次差分或重置等待，非法分母、越界或非有限读数标记 failed
    source: FR5
  - id: BR1.2
    statement: 物理设备聚合
    category: policy
    applies_to: 网络和磁盘
    trigger: 设备枚举或拓扑变化
    logic: 如网卡已连接且为物理接口则纳入，不计回环和虚拟隧道。磁盘只计本机物理设备含外接盘，排除网络盘、分区和逻辑卷的重复项
    violation: 成员变化仅重建对应集合基线。无法确认完整范围时报告失败，不发布部分和
    source: FR5
  - id: BR1.3
    statement: 速率换算
    category: calculation
    applies_to: 四项字节速率
    trigger: 同一集合两次读数
    logic: 如所有成员均有效，则各方向分别将累计字节增量之和除以同一单调时间窗秒数。增量为零则发布零
    violation: 首轮、重置、成员更换或非正间隔报 warming 并重建基线。成员读取失败则该方向报错并清除基线
    source: FR5
  - id: BR1.4
    statement: 显卡归属
    category: constraint
    applies_to: gpu、vram、gpuTemp
    trigger: 发现设备或取得读数
    logic: 如有多张显卡，则每张独立报告负载、已用显存和温度。共享内存仅报告可归属于该卡的用量并标 shared
    violation: 无法归属则显存不可用，禁止以整机内存或其他显卡填补
    source: FR6
  - id: BR1.5
    statement: 缺项分型
    category: validation
    applies_to: 全部样本
    trigger: 探测或读取结束
    logic: 如成功且量纲和取值合法则为 ok。能力缺失为 unsupported，权限不足为 denied，其他读取错误为 failed，超出期限为 timeout
    violation: 非 ok 一律空值，基础项缺失时不得判为验收通过
    source: FR6
  - id: BR1.6
    statement: 隔离与发布
    category: policy
    applies_to: 采集批次和慢源
    trigger: 每隔 500 ms
    logic: 如慢源尚未更新且未超时，则保留原样本和原时间。常规发布不等待慢源、订阅者或音频动作
    violation: 超时只更新该源的缺项状态，丢弃迟到结果，下一轮重试。消费者落后时仅取最新批次并据序号记录缺口
    source: NFR1
```

| 规则 | 业务含义 | 来源 |
|---|---|---|
| BR1.1 | 整机占用率 | FR5 |
| BR1.2 | 物理设备聚合 | FR5 |
| BR1.3 | 速率换算 | FR5 |
| BR1.4 | 显卡归属 | FR6 |
| BR1.5 | 缺项分型 | FR6 |
| BR1.6 | 隔离与发布 | NFR1 |

BR1.2 和 BR1.4 分别落实[已确认的 Q1、Q2 与 Q3](functional-design-questions.md)。BR1.5 同时适用于 FR5，BR1.6 的故障隔离也对应 NFR5。
