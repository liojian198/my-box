# PhoneBox v0.1 开发单元清单

依据[组件目录](../domain-design/components.md)、[架构决策](../domain-design/decisions.md)、[需求规格](../requirements-analysis/requirements.md)、[用户故事](../user-stories/stories.md)和[划分答复](units-generation-questions.md)。沿用八个组件的实体归属。源码位置为同一仓库内的建议路径，复杂度为相对估计。

| Unit ID | Directory | 类型 | 交付形式 | 复杂度 | 建议源码位置 |
| --- | --- | --- | --- | --- | --- |
| U1 | u1-metrics | library | 嵌入 U2 的 Rust 库 | L | crates/metrics |
| U2 | u2-core | service | 与 U3 同包的 Rust 子进程 | XL | crates/core-service |
| U3 | u3-desktop | ui | Flutter 桌面应用及安装包 | M | apps/desktop |
| U4 | u4-mobile | ui | 独立安装的 Flutter 移动应用 | L | apps/mobile |

## U1 系统指标采集

MetricCollector 独占 MetricSample。实现三类桌面系统的计数器适配、差分、单位转换、硬件能力探测、采样时间与缺项原因。网络分发交给 U2。

自带可运行示例，通过真实系统接口连续输出带批次标识和时间的 CPU、内存、网络及磁盘读数。首次差分显示等待，后续与同时间窗系统计数器对照。模拟传感器超时验证其他项持续更新。主要复杂度来自驱动差异和硬件读数可用性。

## U2 桌面核心服务

SessionHub、DeviceTrust、AudioControl 分别拥有会话、配对和授权、音频指令与实际输出。提供本机管理接口与加密局域网面板接口。远程连接不得调用管理员操作。管理一次性邀请、采集订阅、权限隔离、指令去重与写后读回。维护共享规范、测试样例和独立测试工具。

验证邀请竞争、撤权与排队写入竞争、旧会话重放、默认输出切换，以及解除甲配对后乙仍可读写。跨平台音频接口与并发授权共同构成主要复杂度。

## U3 桌面设置与打包

DesktopConsole 拥有 ServiceRun。实现单窗口设备列表、配对信息展示、确认、逐设备授权、撤权与解除配对。定位同包 U2，启动、检查就绪、处理异常退出并允许重试。最小化不影响服务。取消关窗保持运行，确认后停止子进程并检查退出。验证实际安装包不重复启动、不残留子进程。权限裁决归 U2。

## U4 移动面板

MobilePanel、HostDirectory、PanelLink 负责展示、主机列表和连接恢复。支持扫码与手填、恢复上次选择、同名主机区分、手动切换、横竖屏、常亮和读屏。只读时显示实际音量并禁用控件。拖动仅预览，松手提交一次。断线、换主机和撤权时丢弃待发动作。

使用真实 U2 验证重连、过期提示和权限同步。按主机、会话和样本标识关联接收、首次呈现和覆盖计数。三类移动系统的生命周期差异与迟到回执处理是主要复杂度来源。

见[依赖图](unit-of-work-dependency.md)与[故事映射](unit-of-work-story-map.md)。
