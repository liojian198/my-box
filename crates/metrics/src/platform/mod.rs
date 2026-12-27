//! 系统调用只返回固定错误类别。设备键只在进程内部使用。
use crate::{Availability, MemoryKind, Metric};
use std::collections::BTreeMap;
#[cfg(test)]
mod tests;
use Availability::{Failed, Unsupported};

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod native;

pub(crate) type Result<T> = std::result::Result<T, Availability>;
pub(crate) type Counters = BTreeMap<String, (u64, u64)>;
pub(crate) type Sensor = (f64, Option<MemoryKind>);

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Query {
    Cpu,
    Ram,
    Network,
    Disk,
    Cards,
    Sensor(Metric, String),
}

pub(crate) enum Reading {
    Pair(u64, u64),
    Devices(Counters),
    Cards(Vec<String>),
    Sensor(Sensor),
}

pub(crate) fn io_error(err: std::io::Error) -> Availability {
    match err.kind() {
        std::io::ErrorKind::PermissionDenied => Availability::Denied,
        std::io::ErrorKind::NotFound | std::io::ErrorKind::Unsupported => Unsupported,
        _ => Failed,
    }
}

fn connected(physical: bool, up: bool, virtual_link: bool) -> bool {
    physical && up && !virtual_link
}

fn distinct(mut cards: Vec<String>) -> Result<Vec<String>> {
    cards.sort_unstable();
    if cards.iter().any(String::is_empty) || cards.windows(2).any(|p| p[0] == p[1]) {
        Err(Failed)
    } else {
        Ok(cards)
    }
}

pub(crate) fn read(query: &Query) -> Result<Reading> {
    match query {
        Query::Cpu => native::cpu().map(|(a, b)| Reading::Pair(a, b)),
        Query::Ram => native::ram().map(|(a, b)| Reading::Pair(a, b)),
        Query::Network | Query::Disk => {
            let counters = if matches!(query, Query::Network) {
                native::network()?
            } else {
                native::disk()?
            };
            if counters.is_empty() {
                Err(Unsupported)
            } else {
                Ok(Reading::Devices(counters))
            }
        }
        Query::Cards => native::cards().and_then(distinct).map(Reading::Cards),
        Query::Sensor(metric, card) => native::sensor(*metric, card).map(Reading::Sensor),
    }
}
