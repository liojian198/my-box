use super::*;
use plist::{Dictionary, Value};
use std::{
    mem::{size_of, zeroed},
    process::Command,
    ptr::{null_mut, read_unaligned},
};

extern "C" {
    fn mach_host_self() -> libc::mach_port_t;
    static mach_task_self_: libc::mach_port_t;
    fn mach_port_deallocate(task: libc::mach_port_t, name: libc::mach_port_t) -> i32;
}
pub(super) fn cpu() -> Result<(u64, u64)> {
    // SAFETY: host_statistics 写入四个 CPU 状态，使用后释放 host 的发送权。
    unsafe {
        let host = mach_host_self();
        let mut ticks = [0u32; 4];
        let mut n = 4;
        let rc = libc::host_statistics(
            host,
            libc::HOST_CPU_LOAD_INFO,
            ticks.as_mut_ptr().cast(),
            &mut n,
        );
        mach_port_deallocate(mach_task_self_, host);
        if rc != 0 || n != 4 {
            return Err(Failed);
        }
        let total = ticks.iter().copied().map(u64::from).sum::<u64>();
        Ok((
            total - u64::from(ticks[libc::CPU_STATE_IDLE as usize]),
            total,
        ))
    }
}
pub(super) fn ram() -> Result<(u64, u64)> {
    // SAFETY: 提供实际结构大小，所需字段位于旧版结构的起始处。
    unsafe {
        let mut total = 0u64;
        let mut bytes = size_of::<u64>();
        if libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut total).cast(),
            &mut bytes,
            null_mut(),
            0,
        ) != 0
        {
            return Err(io_error(std::io::Error::last_os_error()));
        }
        let mut stats: libc::vm_statistics64 = zeroed();
        let mut n = libc::HOST_VM_INFO64_COUNT;
        let host = mach_host_self();
        let rc =
            libc::host_statistics64(host, libc::HOST_VM_INFO64, (&raw mut stats).cast(), &mut n);
        mach_port_deallocate(mach_task_self_, host);
        if rc != 0 || n < 3 {
            return Err(Failed);
        }
        let pages = u64::from(stats.free_count) + u64::from(stats.inactive_count);
        Ok((
            total,
            pages.checked_mul(libc::vm_page_size as u64).ok_or(Failed)?,
        ))
    }
}
pub(super) fn network() -> Result<Counters> {
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
    let mut bytes = 0;
    // SAFETY: 先取长度，再读入该长度的缓冲区；每条记录读取前检查剩余大小和偏移。
    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 6, null_mut(), &mut bytes, null_mut(), 0) != 0 {
            return Err(Failed);
        }
        let mut data = vec![0u8; bytes];
        if libc::sysctl(
            mib.as_mut_ptr(),
            6,
            data.as_mut_ptr().cast(),
            &mut bytes,
            null_mut(),
            0,
        ) != 0
        {
            return Err(Failed);
        }
        let mut out = Counters::new();
        let mut buf = data.get(..bytes).ok_or(Failed)?;
        while !buf.is_empty() {
            if buf.len() < 4 {
                return Err(Failed);
            }
            let len = u16::from_ne_bytes([buf[0], buf[1]]) as usize;
            if len < 4 || len > buf.len() {
                return Err(Failed);
            }
            if buf[3] as i32 == libc::RTM_IFINFO2 {
                let h = size_of::<libc::if_msghdr2>();
                if len < h + 8 {
                    return Err(Failed);
                }
                let msg = read_unaligned(buf.as_ptr().cast::<libc::if_msghdr2>());
                let name = buf
                    .get(h + 8..h + 8 + usize::from(buf[h + 5]))
                    .ok_or(Failed)?;
                let flags = msg.ifm_flags;
                let up = flags & libc::IFF_UP != 0 && flags & libc::IFF_RUNNING != 0;
                if connected(
                    name.starts_with(b"en"),
                    up,
                    flags & (libc::IFF_LOOPBACK | libc::IFF_POINTOPOINT) != 0,
                ) {
                    out.insert(
                        msg.ifm_index.to_string(),
                        (msg.ifm_data.ifi_obytes, msg.ifm_data.ifi_ibytes),
                    );
                }
            }
            buf = &buf[len..];
        }
        Ok(out)
    }
}
// 仅使用系统固定路径和固定类别，不接受外部命令或路径。
fn registry(class: &str) -> Result<Vec<Dictionary>> {
    let output = Command::new("/usr/sbin/ioreg")
        .args(["-a", "-r", "-c", class, "-d", "1"])
        .output()
        .map_err(io_error)?;
    if !output.status.success() {
        return Err(Failed);
    }
    if output.stdout.is_empty() {
        return Ok(vec![]);
    }
    plist::from_bytes(&output.stdout).map_err(|_| Failed)
}
fn id(dict: &Dictionary) -> Result<String> {
    dict.get("IORegistryEntryID")
        .and_then(Value::as_unsigned_integer)
        .map(|i| i.to_string())
        .ok_or(Failed)
}
fn field(d: &Dictionary, key: &str) -> Result<u64> {
    d.get(key)
        .and_then(Value::as_unsigned_integer)
        .ok_or(Unsupported)
}
pub(super) fn disk() -> Result<Counters> {
    let mut out = Counters::new();
    for d in registry("IOBlockStorageDriver")? {
        let Some(stats) = d.get("Statistics").and_then(Value::as_dictionary) else {
            return Err(Failed);
        };
        out.insert(
            id(&d)?,
            (
                field(stats, "Bytes (Read)")?,
                field(stats, "Bytes (Write)")?,
            ),
        );
    }
    Ok(out)
}
pub(super) fn cards() -> Result<Vec<String>> {
    registry("IOAccelerator")?.iter().map(id).collect()
}
pub(super) fn sensor(m: Metric, card: &str) -> Result<Sensor> {
    if m == Metric::CpuTemp {
        for entry in registry("IOHWSensor")? {
            if entry
                .get("location")
                .and_then(Value::as_string)
                .is_some_and(|v| v.contains("CPU"))
                && entry.get("type").and_then(Value::as_string) == Some("temperature")
            {
                return Ok((field(&entry, "current-value")? as f64 / 65536., None));
            }
        }
        return Err(Unsupported);
    }
    for d in registry("IOAccelerator")? {
        if id(&d)? != card {
            continue;
        }
        let stats = d
            .get("PerformanceStatistics")
            .and_then(Value::as_dictionary)
            .ok_or(Unsupported)?;
        return match m {
            Metric::Gpu => Ok((field(stats, "Device Utilization %")? as f64, None)),
            Metric::GpuTemp => Ok((field(stats, "Temperature(C)")? as f64, None)),
            Metric::Vram => Ok((
                field(stats, "In use system memory")? as f64,
                Some(MemoryKind::Shared),
            )),
            _ => Err(Unsupported),
        };
    }
    Err(Unsupported)
}
