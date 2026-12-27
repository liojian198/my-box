## Review

**Verdict:** NOT-READY
**Reviewer:** aidlc-architecture-reviewer-agent
**Date:** 2026-12-27T09:50:16Z
**Iteration:** 1
**Verdict Dictated:** no

### Findings

| ID | Severity | Location | Finding | Required action | Status |
|---|---|---|---|---|---|
| R-01 | Critical | crates/core-service/src/panel.rs > stream 第 154–185 行，connection 第 210–220 行 | 解绑后旧连接仍可能收到新的主机数据。若桌面在 welcome 发送期间解绑，session.rs 第 208–217 行只移除会话并发送关闭通知。旧 Link 仍订阅共享批次，stream 在查看关闭通知前就读取并发送完整快照。后续关闭通知与指标同时就绪时也可能先发指标，违反 FR4 的立即停止订阅要求。 | 让解绑和会话接替立即取消旧连接的发送任务。在构造和发送快照、增量前校验当前会话，同时取消尚未完成的发送。加一道可控暂停，在 welcome 后解绑再发布新批次，验证旧端收不到状态、其他设备继续接收。 | New |
| R-02 | Major | crates/core-service/src/store.rs > Store::open 和 with_key 第 70–74、87–113 行 | 仅凭 identity.bin 不存在就判作首次安装。如果系统保护存储仍保留原密钥，platform/mod.rs 第 14–23、38–40、90–93 行会写入新密钥，随后生成新证书和空绑定。Windows 会覆盖原 master.dpapi，之后即使找回原身份文件也无法用原密钥恢复。main.rs 第 9 行还把启动故障统一报为 startupOrPipe，桌面无法区分身份异常和端口冲突。 | 首次初始化前检查原密钥记录。发现身份文件和密钥不配套时保留现有记录、停止启动并返回可区分的脱敏原因，交由用户核验后恢复。补测身份文件缺失但原密钥仍在、端口冲突及正常首次启动。 | New |
| R-03 | Major | crates/core-service/src/runtime.rs > supervised 第 138–146 行 | 停服时直接 abort 音频任务，随后就能发出 stopped。session.rs 第 318–332 行已经开始的 spawn_blocking 调用仍能运行，Linux 后端还会先等待查询默认输出再调用 pactl 写入。这使面板已离线、桌面已收到停服确认后仍可能改变音量，并丢失在途写入的读回。 | 先关闭新写入入口并取消未执行命令，在平台实际写入前再次检查停止状态。等已开始写入完成读回且后端结束后再发 stopped。给外部进程设置有界退出与回收路径，用暂停在设备查询阶段和写入阶段的模拟后端分别验证。 | New |
| R-04 | Major | crates/core-service/src/session.rs > Link::initial 第 34–43 行及 SessionHub::update 第 234–240 行 | 刷新只从共享通道取新批次，权限与输出取自 Link 的旧缓存。撤权或输出切换已提交但通知尚在队列时，panel.rs 第 164–184 行可能先处理 refresh，回送仍显示可写或旧输出的完整快照。移动端会据此结束恢复流程。 | 从当前有效会话、持久授权和最新读回生成一致快照，为已覆盖的待发变更划定版本边界，避免旧事件回写。测试撤权与切换输出后，故意延迟事件消费并立即刷新。 | New |
| R-05 | Major | crates/core-service/src/session.rs > attach 第 116、134–137 行，sent 第 173–179 行，result 第 282–299 行 | 诊断代号 alias 与 sessionId 分别随机生成。panel.rs 第 149–154 行仅将 sessionId 发给客户端，主机日志只记 alias，且缺少本轮主机标识。两台面板同时上报相同批次和 commandSeq 时无法按会话对照。重复请求复用结果时还会再次累计拒绝或失败次数，影响 BR2.13 的首次事件计数。 | 为两端提供可共同计算或协商的脱敏轮次、会话代号，按会话和请求序号只累计首次终态。用两台面板相同序号及重复请求，验证日志能唯一关联首次呈现且计数不翻倍。 | New |
| R-06 | Major | crates/core-service/tests/core.rs > supervision、four_slow、revoke、controls 第 171–214、255–346 行 | 现有集成测试不能证明计划中的多端写入与授权恢复。four_slow 直接调用 Link 并手工更新心跳，没有发送控制。revoke 中乙从未获权，仅刷新一次。controls 只用一个面板连续调音。supervision 每次用空的临时身份，未覆盖 C2 授权落盘前断管及落盘后丢回执。 | 增加两个独立获权的 WSS 面板并发调音、静音和读回断言，暂停一端指标时核查其他端心跳与回执，解绑甲后让乙继续写入并重连。用可重开的隔离存储在提交前后分别断管，验证重启 list 读到旧值和新值且无自动重发。 | New |
| R-07 | Major | crates/core-service/src/admin.rs > local、ready、execute 第 8–29、46–52、117–126 行 | 生产地址列表无条件加入 127.0.0.1。电脑没有可用局域网接口时它会成为首选地址，available 仍返回真，桌面可以显示手机无法使用的邀请。US1.2 要求此时提示检查网络并停止发码。 | 区分测试回环地址和可交给手机的实际监听地址。无可用局域网地址时禁止签发，给桌面返回明确的网络状态。测试无网卡、最后一个可用地址消失和回环测试模式。 | New |
| R-08 | Major | crates/core-service/src/audio.rs > reading 第 24–34 行 | 三个平台读回都经 reading 固定设置 writable 为 true。对可读但不可写的输出，客户端仍会收到可写状态。平台设置失败后再次读取也会恢复同样的可写标记，无法表达 FR8 要求的不可写状态。 | 在平台适配器检查控制能力，将读回值与可写性分别传入输出状态。检测到只读时保留实际值并返回 unavailable，验证此时不会调用写接口，切换到可写输出后可恢复。 | New |

### Validation Tool Results

| Tool | Result | Interpretation |
|---|---|---|
| cargo test --locked --package phonebox-core --all-targets | PASS，WSL Ubuntu，`43 passed; 0 failed`，`8 passed; 0 failed` | 43 项单元及 8 项集成测试通过。未实测 macOS、Windows 或真实音量写入。 |
| cargo llvm-cov --locked --package phonebox-core --lib --tests --fail-under-lines 80 | PASS，`1261 162 87.15%` | 覆盖 1099/1261 行，达到 80% 门槛。main.rs 与 platform/mod.rs 均为 0%，Linux 音频后端为 22.73%。 |
| required-sections | passed × 3 | 计划、测试说明及代码摘要的章节检查通过。 |
| traceability | passed | 追溯目标存在。多端测试的断言范围见上表。 |

### Summary

当前实现能通过 Linux 自动化检查，但解绑与状态发送之间存在竞态，旧连接可能在解绑后继续获取主机数据。优先验证解绑隔离、身份文件缺失时保留原密钥以及停服后的音频行为，再核对跨端测试证据。
