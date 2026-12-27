# PhoneBox 本地主机核心

桌面进程启动同包的 `phonebox-core <runId>`，独占子进程标准输入和输出。每次生成新 runId，仅在收到匹配的 ready 后展示服务地址。stdin 按 LF 输入 C2 JSON，stdout 专供事件，stderr 仅供脱敏诊断。停止时发送 stop、关闭管道并等待退出。断管或父进程退出会停止服务。核心监听可用的私有或链路本地 IPv4 和回环地址，请在可信局域网测试。

## 在工作区根目录验证

```sh
cargo fmt -p phonebox-core -- --check
cargo clippy --locked -p phonebox-core --all-targets -- -D warnings
cargo test --locked -p phonebox-core --all-targets
cargo build --locked -p phonebox-core --bin phonebox-core --examples
cargo run --locked -p phonebox-core --example approve
```

使用隔离测试账户。Windows 需要可用的用户 DPAPI 配置，macOS 需要钥匙串，Linux 需要已解锁的 Secret Service、/usr/bin/secret-tool 和支持默认输出查询的 /usr/bin/pactl。音频后端分别使用 Windows Core Audio、CoreAudio 主通道和 PulseAudio 兼容接口。无支持的输出时禁止写入。

另开受控终端运行 `cargo run --locked -p phonebox-core --example panel`。复制审批工具显示的邀请 JSON 到面板输入，切勿录屏、转发或记录终端。测试面板先验证证书指纹，再发送 hello。两端比较值相同时才在审批端输入 yes。观察快照和增量版本，在审批端按回车停止。示例不会保存面板恢复凭据，主机仍会保留绑定，测试后通过 C2 list 和 unpair 解除。

## 接口与代码追溯

见 [C1、C2、C3 样例及协商说明](../../contracts/README.md)。C1 缺项和空 memoryKind 仍需与采集端确认。C2 地址选择、指纹和失效通知扩展仍需与桌面端确认，能力不全时关闭新增配对。C3 客户端须安全保存 welcome 中的恢复凭据及主机身份，证书变化时中止恢复并重新核对。

| 故事 | 实现 | 自动验证 |
| --- | --- | --- |
| US1.1 启停 | runtime、supervisor、admin | admin/tests、tests/core |
| US1.2 配对 | trust、store、panel | trust/tests、store/tests、panel/tests |
| US2.1 指标 | model、session | model/tests、session/tests |
| US3.1 权限 | admin、trust、session | admin/tests、trust/tests、tests/core |
| US3.2 控制 | audio、platform | audio/tests、tests/core |
| US4.1 恢复 | panel、session | panel/tests、session/tests、tests/core |

## 联测与回退

自动测试覆盖回环 WSS、断管、会话隔离和模拟慢端。原生音频探针只读，允许环境无输出，请用 `cargo test -p phonebox-core native_read_only -- --nocapture` 核对具体状态。Windows 已实际读到默认输出，临时目录的 DPAPI 回环已通过。macOS、真实音频写入、父进程强杀和下述多设备指标仍待验证。

1. 三个桌面系统各联测 Android、iOS 和 iPadOS。连接 USB 和主机脱敏采集并校时，预热一分钟后观测十分钟。对齐会话临时代号、批次、请求和输出版本，用外部录像复核呈现。不得记录凭据或原始协议帧。
2. 每会话 1200 个计划批次至少呈现 1188，推送 P95 ≤ 200 ms。音量和静音各 100 次至少呈现 99 次，各自 P95 ≤ 500 ms。漏轮保留在分母，缺证据或误差跨越阈值时复测。
3. 另接四台面板，暂停一台读取再恢复，确认其余三台正常更新。撤权、换输出、断网恢复、结束父进程并重启，核对旧控制失效、每次重连首帧为完整状态。使用专用测试输出，结束后恢复音量和静音基线。
4. CI 独立构建的临时产物保留 14 天。按提交、架构、构建编号和摘要核对 U3 同包核心与实测二进制。异常时停服，回退到上一个已验证且存储兼容的整包，保留用户本地数据目录 PhoneBox 及系统密钥。核对原端口、证书和绑定，端口冲突、密钥不可用或身份不符时停止并排查，禁止清空身份绕过错误。
