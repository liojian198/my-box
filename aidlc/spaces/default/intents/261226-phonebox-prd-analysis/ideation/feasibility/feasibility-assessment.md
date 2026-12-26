# PhoneBox v0.1 技术可行性评估

## 结论

**有条件可行，建议进入范围定义。** [产品定位](../intent-capture/intent-statement.md)要求复用闲置移动设备，减少查看负载时的窗口切换。按[本阶段答复](feasibility-questions.md) Q1–Q5、Q11，三类桌面主机都要能向三类移动面板提供基础指标与授权控制。硬件差异允许影响扩展读数，不得削减平台覆盖。本报告基于文档与接口资料，尚无原型或真机测试结果。

## 技术可行性

建议 Rust 进程在桌面登录用户会话中运行，采集指标、维护设备权限并操作默认音频输出。Flutter 面板只负责配对、显示和提交音量或静音请求。局域网使用加密 WebSocket 传递带序号和采样时间的状态。重新连接先取完整状态，再接收增量。移动端无需加载桌面采集库。此为候选设计，协议尚未冻结。

| 能力 | 实现路径与证据 | 必须验证的边界 |
| --- | --- | --- |
| 基础采集 | 以 [Rust sysinfo](https://docs.rs/crate/sysinfo/latest) 为候选，检查每个平台是否暴露所需计数器，缺项时补系统接口 | CPU 和内存显示使用率。网络、磁盘以相邻累计字节差除以实际间隔，首次采样及计数器重置时重新建立基线。排除重复统计的磁盘和虚拟网卡 |
| GPU、显存、温度 | 按平台和驱动探测能力。[Apple Metal](https://developer.apple.com/documentation/metal/mtldevice/hasunifiedmemory) 可区分统一内存，[Linux hwmon](https://docs.kernel.org/hwmon/sysfs-interface.html) 的传感器通道需核对来源 | 有数据的设备对照系统工具。统一内存标注共享类型，不把整机内存当作独立显存。CPU 与 GPU 温度分列，不用热压力等级替代摄氏度 |
| Windows 音频 | [IAudioEndpointVolume](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudioendpointvolume) 操作默认输出 | 音量和静音写后读回，切换默认输出时重新绑定 |
| macOS 音频 | 用 [Core Audio](https://developer.apple.com/documentation/coreaudio/audioobjectispropertysettable%28_%3A_%3A_%3A%29) 分别检查属性是否可写 | 内置、蓝牙和外接设备分别验证。不支持写入时明确报错，不能显示成功 |
| Linux 音频 | 优先验证 [WirePlumber 默认输出](https://pipewire.pages.freedesktop.org/wireplumber/man/wpctl.html) 的音量和静音 | 核对登录会话及实际音频服务。仅在 PipeWire 上成功不能证明其他后端可用 |
| 移动端连接 | 依据 [Apple 局域网隐私说明](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy) 和 [Android 目标版本行为](https://developer.android.com/about/versions/17/behavior-changes-17) 检查权限 | 首次允许、拒绝、重新授权都要测试。手填地址仅解决发现失败，不能绕过系统权限 |

## 验收设计

下表为待执行矩阵。每格均按单主机、单前台面板、同一局域网分别测试，不合并九组结果。[Q1、Q5](feasibility-questions.md)

| 主机 | Android | iOS | iPadOS |
| --- | --- | --- | --- |
| Windows | 待测 | 待测 | 待测 |
| macOS | 待测 | 待测 | 待测 |
| Linux | 待测 | 待测 | 待测 |

1. 每组验证配对、基础指标实测、扩展指标探测、授权与撤权、音量和静音读回，以及断线后恢复。基础指标缺失判失败。扩展指标只有在确认设备或接口限制后才可带原因降级。读取错误须单独记录，不能当作设备不支持。
2. 建议以主机采样完成至面板首次呈现该样本为延迟区间。以序号匹配，测试前后估计时钟偏差并记录同步误差。建议每组预热 1 分钟后采集 10 分钟，每秒推送 2 次，目标 1200 个样本。记录网络条件、设备型号、系统版本及推送频率。该频率不代表每个传感器都能以同样频率更新。
3. 每组将有效延迟升序排列，取向上取整的第 0.95 × N 项，与 200 ms 比较。若误差足以改变结论则重测。该指标不衡量音量控制响应，也不包含等待下一次采样的时间。首阶段已接受 R-01，未显示及被覆盖样本的归类仍未定，建议另报发送数、呈现数和缺失数，避免误读。
4. 电脑确认配对后默认只读，单独授权才允许控制。建议主机每次执行前校验设备身份和当前授权，只接受音量和静音两类动作。测试撤权后原连接及重连均不能写入，另一台已授权设备不受影响。授权机制应与首次开放控制一同验证。

5. 建议断开互联网、保留局域网，复测配对、推送、控制和撤权。未配对设备不得读取指标。仅撤销控制权时已配对设备恢复只读，解除配对时中止订阅并拒绝旧凭证重连。

## 风险分析与验证顺序

最高不确定性集中在驱动读数、系统音频可写性和真机覆盖。建议先盘点现有设备，分别验证三种桌面的采集与音频，再用一对设备打通面板，最后跑完九组。首对设备通过不能替代其他组合。团队熟悉 Flutter，优先安排 Rust 计数器、系统权限和设备切换验证。详见[约束清单](constraint-register.md)及[风险记录](raid-log.md)。
