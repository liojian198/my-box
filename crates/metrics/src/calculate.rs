use crate::{
    platform::{Counters, Result},
    Availability::{Failed, Warming},
};
use tokio::time::Instant;
#[cfg(test)]
mod tests;

pub(super) fn ram(total: u64, available: u64) -> Result<f64> {
    if total == 0 || available > total {
        return Err(Failed);
    }
    Ok(100. * (total - available) as f64 / total as f64)
}

#[derive(Default)]
pub(super) struct Cpu(Option<(u64, u64)>);

impl Cpu {
    pub fn update(&mut self, busy: u64, total: u64) -> Result<f64> {
        if busy > total {
            self.0 = None;
            return Err(Failed);
        }
        let (old_busy, old_total) = self.0.replace((busy, total)).ok_or(Warming)?;
        let delta = total.checked_sub(old_total).ok_or(Warming)?;
        let used = busy.checked_sub(old_busy).ok_or(Warming)?;
        if delta == 0 || used > delta {
            return Err(Failed);
        }
        Ok(100. * used as f64 / delta as f64)
    }
}

#[derive(Default)]
pub(super) struct Rates(Option<(Instant, Counters)>);

impl Rates {
    /// 合计各成员增量。任一成员变化都会让整个方向重新预热。
    pub fn update(&mut self, now: Instant, current: Counters) -> [Result<f64>; 2] {
        let Some((before, old)) = self.0.replace((now, current)) else {
            return [Err(Warming); 2];
        };
        let current = &self.0.as_ref().unwrap().1;
        if now <= before || current.keys().ne(old.keys()) {
            return [Err(Warming); 2];
        }
        let dt = now.duration_since(before).as_secs_f64();
        let rate = |field: fn(&(u64, u64)) -> u64| {
            let sum = old
                .values()
                .zip(current.values())
                .try_fold(0u64, |a, (old, new)| {
                    a.checked_add(field(new).checked_sub(field(old)).ok_or(Warming)?)
                        .ok_or(Failed)
                })?;
            Ok(sum as f64 / dt)
        };
        [rate(|x| x.0), rate(|x| x.1)]
    }
}
