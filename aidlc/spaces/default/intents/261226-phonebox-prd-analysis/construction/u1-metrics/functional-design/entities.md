# U1 采集数据模型

以下模型沿用 C1。所有标识在一次运行内有效，均为非空、不含机器名称或硬件序列号的字符串。时间为自 UTC 纪元起的毫秒数，时间与序号上限为 9007199254740991。未指定默认值的字段必须显式赋值。除主键外，单个属性无需唯一。

```yaml
entities:
  - name: Batch
    description: 一次发布的不可变指标集合
    attributes:
      - {name: seq, type: integer, required: true, unique: true, min: 1, default: 1, constraints: 每次发布增加一}
      - {name: completedAt, type: timestamp, required: true, min: 0, constraints: 本次常规采样完成时间}
      - {name: samples, type: collection, required: true, references: MetricSample.sampleId, minItems: 6, constraints: 按值携带完整样本}
    constraints:
      - 每个来源与指标组合至多出现一次
      - 六项常规指标始终存在，失败时也保留状态
    relationships:
      - {direction: Batch -> MetricSample, cardinality: "1..* to 6..*", description: 每批含六个以上样本，同一慢源样本可被多批引用}
  - name: MetricSample
    description: 一次测量或一次明确的缺项观察
    attributes:
      - {name: sampleId, type: identifier, required: true, unique: true, constraints: 新观察分配新标识，复用旧样本时不变}
      - {name: source, type: identifier, required: true, constraints: 区分整机、网卡集合、磁盘集合与每张显卡，设备重新接入时换代}
      - {name: metricName, type: enum, required: true, allowed: [cpu, ram, netUp, netDown, diskRead, diskWrite, gpu, vram, cpuTemp, gpuTemp]}
      - {name: availability, type: enum, required: true, allowed: [ok, warming, unsupported, denied, failed, timeout]}
      - {name: sampledAt, type: timestamp, required: true, min: 0, constraints: 本次读数或缺项被确定的时刻}
      - {name: value, type: number, required: true, nullable: true, constraints: 仅 ok 时为有限数，百分比在 0 至 100 之间，字节数与速率非负，温度允许负值}
      - {name: unit, type: enum, required: true, allowed: ["%", "B/s", "B", "°C"]}
      - {name: memoryKind, type: enum, required: true, nullable: true, allowed: [shared, dedicated, null], constraints: 只对显存标注共享或独立，类型不明时值与类型均为空}
    constraints:
      - cpu、ram、gpu 为百分比，网络和磁盘为字节每秒，vram 为字节，温度为摄氏度
      - 同一标识的所有属性固定不变
    relationships:
      - {direction: MetricSample -> Batch, cardinality: "1 to 1..*", description: 首次发布后可被后续批次复用}
```

批次说明何时发布，样本说明何时实际观察。两批引用同一个温度样本时，面板可以区分常规刷新和温度更新。差分基线属于采集器内部临时状态，不随批次发布。
