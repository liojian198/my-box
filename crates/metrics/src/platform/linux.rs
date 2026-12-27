use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn read_text(path: impl AsRef<Path>) -> Result<String> {
    fs::read_to_string(path).map_err(io_error)
}
fn n(s: &str) -> Result<u64> {
    s.trim().parse().map_err(|_| Failed)
}
fn num(path: impl AsRef<Path>) -> Result<u64> {
    n(&read_text(path)?)
}
fn dirs(path: impl AsRef<Path>) -> Result<Vec<PathBuf>> {
    fs::read_dir(path)
        .map_err(io_error)?
        .map(|r| r.map(|e| e.path()).map_err(io_error))
        .collect()
}
pub(super) fn cpu() -> Result<(u64, u64)> {
    let data = read_text("/proc/stat")?;
    let fields: Vec<_> = data
        .lines()
        .next()
        .ok_or(Failed)?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(n)
        .collect::<Result<_>>()?;
    if fields.len() < 5 {
        return Err(Failed);
    }
    // guest 已计入 user 和 nice，iowait 不计入忙时。
    let total = fields
        .iter()
        .try_fold(0u64, |a, b| a.checked_add(*b))
        .ok_or(Failed)?;
    Ok((total - fields[3] - fields[4], total))
}
pub(super) fn ram() -> Result<(u64, u64)> {
    let data = read_text("/proc/meminfo")?;
    let field = |k: &str| {
        n(data
            .lines()
            .find_map(|s| s.strip_prefix(k))
            .and_then(|s| s.split_whitespace().next())
            .ok_or(Failed)?)
    };
    Ok((field("MemTotal:")?, field("MemAvailable:")?))
}
pub(super) fn network() -> Result<Counters> {
    let mut out = Counters::new();
    for p in dirs("/sys/class/net")? {
        if !p.join("device").try_exists().map_err(io_error)? {
            continue;
        }
        let index = num(p.join("ifindex"))?;
        let up = read_text(p.join("operstate"))?.trim() == "up";
        if connected(true, up, index != num(p.join("iflink"))?) {
            let tx = num(p.join("statistics/tx_bytes"))?;
            let rx = num(p.join("statistics/rx_bytes"))?;
            out.insert(index.to_string(), (tx, rx));
        }
    }
    Ok(out)
}
pub(super) fn disk() -> Result<Counters> {
    let mut out = Counters::new();
    for p in dirs("/sys/block")? {
        let real = p.canonicalize().map_err(io_error)?;
        if !p.join("device").try_exists().map_err(io_error)?
            || real.starts_with("/sys/devices/virtual")
            || real.to_string_lossy().contains("/session")
        {
            continue;
        }
        let data = read_text(p.join("stat"))?;
        let mut f = data.split_whitespace();
        let mut bytes = || n(f.nth(2).ok_or(Failed)?)?.checked_mul(512).ok_or(Failed);
        let r = bytes()?;
        let w = n(f.nth(3).ok_or(Failed)?)?.checked_mul(512).ok_or(Failed)?;
        let id = if p.join("diskseq").try_exists().map_err(io_error)? {
            num(p.join("diskseq"))?.to_string()
        } else {
            read_text(p.join("dev"))?
        };
        out.insert(id, (r, w));
    }
    Ok(out)
}
pub(super) fn cards() -> Result<Vec<String>> {
    dirs("/sys/class/drm")?
        .into_iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?;
            name.strip_prefix("card")?.parse::<u32>().ok()?;
            Some(
                p.join("device")
                    .canonicalize()
                    .map(|p| p.to_string_lossy().into_owned())
                    .map_err(io_error),
            )
        })
        .collect()
}
fn temp(root: &str, cpu: bool) -> Result<Sensor> {
    for hw in dirs(root)? {
        if cpu
            && !matches!(
                read_text(hw.join("name"))?.trim(),
                "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "x86_pkg_temp"
            )
        {
            continue;
        }
        if hw.join("temp1_input").try_exists().map_err(io_error)? {
            let t = read_text(hw.join("temp1_input"))?
                .trim()
                .parse::<i64>()
                .map_err(|_| Failed)?;
            return Ok((t as f64 / 1000., None));
        }
    }
    Err(Unsupported)
}
pub(super) fn sensor(m: Metric, card: &str) -> Result<Sensor> {
    let p = Path::new(card);
    match m {
        Metric::CpuTemp => temp("/sys/class/hwmon", true),
        Metric::GpuTemp => temp(&format!("{card}/hwmon"), false),
        Metric::Gpu => Ok((num(p.join("gpu_busy_percent"))? as f64, None)),
        // 仅对可独立归属的设备内存给出类型，避免将系统 RAM 当显存。
        Metric::Vram => {
            let used = num(p.join("mem_info_vram_used"))?;
            let total = num(p.join("mem_info_vram_total"))?;
            if used > total {
                return Err(Failed);
            }
            if total == 0 {
                return Err(Unsupported);
            }
            let driver = p.join("driver").read_link().map_err(io_error)?;
            if !driver.ends_with("amdgpu") {
                return Err(Unsupported);
            }
            Ok((used as f64, Some(amd_memory_kind(p)?)))
        }
        _ => Err(Unsupported),
    }
}

// APU 也有 mem_info_vram_used，不能仅按驱动名认定是独立显存。
// ABI 参考 https://github.com/torvalds/linux/blob/master/include/uapi/drm/amdgpu_drm.h
#[cfg(target_arch = "x86_64")]
fn amd_memory_kind(card: &Path) -> Result<MemoryKind> {
    use std::os::{fd::AsRawFd, unix::fs::MetadataExt};
    extern "C" {
        fn ioctl(fd: i32, request: u64, ...) -> i32;
    }
    let render = dirs(card.join("drm"))?
        .into_iter()
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix("renderD"))
                .is_some_and(|n| n.parse::<u32>().is_ok())
        })
        .ok_or(Unsupported)?;
    let node = fs::File::open(Path::new("/dev/dri").join(render.file_name().ok_or(Failed)?))
        .map_err(io_error)?;
    let dev = node.metadata().map_err(io_error)?.rdev();
    if dev >> 8 != 226 || read_text(render.join("dev"))?.trim() != format!("226:{}", dev & 255) {
        return Err(Failed);
    }
    const DRM_IOCTL_AMDGPU_INFO: u64 = 0x4020_6445;
    const AMDGPU_INFO_DEV_INFO: u32 = 0x16;
    const FUSION: u64 = 1;
    let mut info = [0u64; 18];
    let mut query = [0u64; 4];
    query[0] = info.as_mut_ptr() as u64;
    query[1] = (u64::from(AMDGPU_INFO_DEV_INFO) << 32) | std::mem::size_of_val(&info) as u64;
    // SAFETY: 只读设备信息请求。32 字节输入和截至 ids_flags 的输出在调用期间均有效。
    if unsafe { ioctl(node.as_raw_fd(), DRM_IOCTL_AMDGPU_INFO, query.as_ptr()) } != 0 {
        return Err(io_error(std::io::Error::last_os_error()));
    }
    Ok(if info[17] & FUSION != 0 {
        MemoryKind::Shared
    } else {
        MemoryKind::Dedicated
    })
}
#[cfg(not(target_arch = "x86_64"))]
fn amd_memory_kind(_: &Path) -> Result<MemoryKind> {
    Err(Unsupported)
}
