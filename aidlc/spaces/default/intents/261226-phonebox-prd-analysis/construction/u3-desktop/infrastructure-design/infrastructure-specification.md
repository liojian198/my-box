# U3 桌面端基础设施规格

依据[问卷 Q1 A、Q2 A](infrastructure-design-questions.md)、[组件目录](../../../inception/domain-design/components.md)、[逻辑组件](../nfr-design/logical-components.md)与[本机接口 C2](../../../inception/contract-design/contract-summary.md)。仅设计内部联测环境，尚未部署。

## Deployment

| Facet | Choice | Rationale |
|---|---|---|
| 计算模型 NFR3.3 | Flutter DesktopConsole 由当前用户启动，先取得单实例锁，再从包内固定相对路径启动一个 U2 子进程。重复启动聚焦旧窗口。 | 统一交付、监督与退出，无常驻系统服务。 |
| 平台边界 NFR4.1 | Windows x64 使用安装目录内 core 子目录与作业对象，Linux x64 使用应用目录内 core 子目录与父进程死亡通知，macOS arm64 使用应用包 Contents/Helpers 与父进程退出观察。均结合专用管道 EOF，监督建立后复核父进程仍存活。 | 路径为建议布局，构建与启动共用清单。解析符号链接后越界、缺件、监督失败均停止，无 PATH 回退。 |
| 网络 NFR4.5 | U3 无入站端口，管理仅走继承的专用标准流。U2 独占局域网监听。stdin 发 Admin，stdout 收 Service，stderr 独立排空。LF 分隔 UTF-8 JSON 对象，解析前限制每帧 1 MiB。 | 限制句柄继承范围，字段和类型验证失败则拒绝，无法关联则断管。无需 VPC 或公网入口。 |
| 存储 NFR4.4 | 桌面内存仅保留本轮展示数据，关闭清除，敏感邀请在切址、失效、超时后立即遮蔽。核心独占身份、凭据与权限存储。 | 界面配置和日志均不保存秘密。 |
| 环境 | 开发用模拟核心与临时测试身份，候选包用隔离局域网和真实核心，内部测试人员从受限渠道获取同一已验包。无公开生产发布。 | 开发与验收保持相同进程边界，模拟结果分列。 |
| 自动化 | 将构建矩阵、锁定依赖、包目录清单和验收脚本纳入版本控制。 | 无新增云端资源，无需云基础设施模板。 |
| 容量与成本 | 三种目标各一份安装包，每主机一个窗口进程和一个核心，四面板共用核心。按平台实测峰值内存、CPU 与占盘。 | 新增云运行费用为零。构建预算按各平台作业分钟乘适用单价及制品存储量核算，另记签名与设备成本，未实测前不承诺固定容量。 |

## Infrastructure Services

| Service | Role | Configuration | Notes |
|---|---|---|---|
| 本机设备视图 | 缓存 | 每次新运行先 list，关闭销毁，按 pairingId 和 revision 更新 | U3 不另建数据库或复制授权事实 |
| 子进程管道 | 消息通道 | 按 runId、requestId、响应类型匹配，终态清理，过期和重复回执丢弃 | 不引入消息代理 |
| 受限构建库 | 制品分发 | 指定人员只读，构建任务写入，按提交和架构隔离 | 无应用侧搜索、CDN、DNS 或负载均衡需求 |

## Shared Infrastructure

| Shared Resource | Owner Unit | Consumer Units | Access Boundary |
|---|---|---|---|
| 核心二进制和构建清单 | U2 | U3 | 按构建编号只读获取，校验来源与摘要 |
| C2 规格与脱敏样例 | U2 | U3 | 同包版本联验，新动作先协商 |
| 测试局域网与会话 | U2 | U3、U4 | 桌面只管理本机核心，面板只通过认证会话访问 |
