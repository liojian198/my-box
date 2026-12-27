use serde::Serialize;
#[cfg(test)]
mod tests;
use std::collections::HashSet;

/// 避免 C3 接收端的整数精度丢失。
pub(crate) const MAX_SAFE: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Ord, PartialOrd)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    Cpu,
    Ram,
    NetUp,
    NetDown,
    DiskRead,
    DiskWrite,
    Gpu,
    Vram,
    CpuTemp,
    GpuTemp,
}
impl Metric {
    pub const BASIC: [Self; 6] = [
        Self::Cpu,
        Self::Ram,
        Self::NetUp,
        Self::NetDown,
        Self::DiskRead,
        Self::DiskWrite,
    ];
    pub fn unit(self) -> &'static str {
        match self {
            Self::Cpu | Self::Ram | Self::Gpu => "%",
            Self::Vram => "B",
            Self::CpuTemp | Self::GpuTemp => "°C",
            _ => "B/s",
        }
    }
    pub(crate) fn accepts(self, value: f64) -> bool {
        value.is_finite()
            && match self {
                Self::Cpu | Self::Ram | Self::Gpu => (0.0..=100.0).contains(&value),
                Self::CpuTemp | Self::GpuTemp => true,
                _ => value >= 0.0,
            }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Availability {
    Ok,
    Warming,
    Unsupported,
    Denied,
    Failed,
    Timeout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryKind {
    Shared,
    Dedicated,
}

/// C1 中的单次观察。沿用慢源读数时也沿用其标识和观察时间。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    pub sample_id: String,
    pub metric_name: Metric,
    pub source: String,
    pub sampled_at: u64,
    pub unit: &'static str,
    pub memory_kind: Option<MemoryKind>,
    pub availability: Availability,
    pub value: Option<f64>,
}

impl MetricSample {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.sample_id.trim().is_empty()
            || self.source.trim().is_empty()
            || self.sampled_at > MAX_SAFE
        {
            return Err("无效的标识或采样时间");
        }
        if self.unit != self.metric_name.unit() {
            return Err("指标单位不匹配");
        }
        if self.memory_kind.is_some() && self.metric_name != Metric::Vram {
            return Err("只有显存读数允许标注类型");
        }
        match (self.availability, self.value) {
            (Availability::Ok, Some(n))
                if self.metric_name.accepts(n)
                    && (self.metric_name != Metric::Vram || self.memory_kind.is_some()) =>
            {
                Ok(())
            }
            (Availability::Ok, _) | (_, Some(_)) => Err("数值与状态或显存类型不匹配"),
            (_, None) => Ok(()),
        }
    }
}

/// 通过共享只读引用交付。序号只在实际发布时增长。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub seq: u64,
    pub completed_at: u64,
    pub samples: Vec<MetricSample>,
}
impl Batch {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=MAX_SAFE).contains(&self.seq) || self.completed_at > MAX_SAFE {
            return Err("无效序号或批次时间");
        }
        let mut pairs = HashSet::new();
        let mut ids = HashSet::new();
        for sample in &self.samples {
            sample.validate()?;
            if !pairs.insert((&sample.source, sample.metric_name)) || !ids.insert(&sample.sample_id)
            {
                return Err("重复的来源指标或样本标识");
            }
        }
        if Metric::BASIC
            .iter()
            .any(|m| !self.samples.iter().any(|s| s.metric_name == *m))
        {
            return Err("缺少基础项");
        }
        Ok(())
    }
}
