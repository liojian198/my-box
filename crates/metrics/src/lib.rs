//! PhoneBox 本机指标采集库。
//!
//! # C1 订阅
//!
//! ```no_run
//! # async fn consume() {
//! use phonebox_metrics::MetricCollector;
//! let mut collector = MetricCollector::new();
//! let mut subscription = collector.subscribe();
//! if let Some(batch) = subscription.recv().await {
//!     assert!(batch.validate().is_ok());
//! }
//! collector.stop().await;
//! # }
//! ```
//!
//! 首次订阅立即进入采集，后续订阅共用最新批次。消费者应同时检查
//! [Availability]、采样时间和单位。缺失值不得按零处理。C1 中无显卡的
//! 缺项暂用空值和空显存类型，需与 U2 核对后再作兼容性判断。
//!
//! # 本机验证
//!
//! 从工作区运行 `cargo run --locked -p phonebox-metrics --example sample`。
//! 增加 `--release` 并在命令末尾添加 `-- --verify`，可预热 60 秒后
//! 观察固定 600 秒，计划 1200 轮。这只核对本机发布与接收，不能证明
//! 网络交付、面板呈现率或端到端时延。必须另与系统工具同窗对照。
//!
//! # 平台边界
//!
//! - Windows 使用 GetSystemTimes、物理可用内存、IP Helper、磁盘性能
//!   控制码和 PDH。GPU 取最忙引擎的进程负载之和，温度仅接受可关联热区。
//! - Linux 读取 procfs 的 MemAvailable、CPU 时间与 sysfs 的整盘、网卡、
//!   DRM 和 hwmon 统计。驱动未暴露的属性不会由机器总量推算。
//! - macOS 通过 Mach 取得 CPU 和内存，可用内存按空闲页加非活跃页计算。
//!   网络使用路由表计数，磁盘及扩展读数依赖 IORegistry 提供的统计。
//!
//! 所有读取沿用进程权限。永久阻塞的原生调用只能在宿主进程退出时清除。
//! 调用 [MetricCollector::stop] 可立即释放订阅，未释放的同一槽不会再次启动。
//!
//! # US2.1 验证索引
//!
//! - FR5、BR1.1–1.3 对应平台计数器及差分测试。FR6、BR1.4–1.5
//!   对应逐卡探测、缺项和模型校验。BR1.6 与 NFR1、NFR5 对应定时、
//!   迟到结果、阻塞恢复和多订阅测试。NFR4 对应匿名来源和权限错误映射。
//! - 2026-12-27 本地 Windows x64 预热 60 秒后，固定 600 秒内计划、
//!   发布及本机接收均为 1200 批，基础项缺失批次为 0。两张卡有读数，
//!   CPU 和 GPU 温度不可用。本次未完成精度对照、跨设备联测或其余平台实机验证。
mod model;
pub use model::*;
mod calculate;
mod collector;
mod platform;
pub use collector::{Diagnostics, MetricCollector, Subscription};
