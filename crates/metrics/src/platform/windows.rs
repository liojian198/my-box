use super::*;
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2},
    Storage::FileSystem::*,
    System::{
        Ioctl::*,
        Performance::*,
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
        IO::DeviceIoControl,
    },
};

fn error() -> Availability {
    io_error(std::io::Error::last_os_error())
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(super) fn cpu() -> Result<(u64, u64)> {
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // SAFETY: 传入三个独立可写的 FILETIME，成功后读取。
    unsafe {
        let (mut idle, mut kernel, mut user) = (zeroed(), zeroed(), zeroed());
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return Err(error());
        }
        let total = ticks(kernel).checked_add(ticks(user)).ok_or(Failed)?;
        Ok((total.checked_sub(ticks(idle)).ok_or(Failed)?, total))
    }
}
pub(super) fn ram() -> Result<(u64, u64)> {
    // SAFETY: 缓冲区包含调用所需的大小字段。
    unsafe {
        let mut data: MEMORYSTATUSEX = zeroed();
        data.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut data) == 0 {
            return Err(error());
        }
        Ok((data.ullTotalPhys, data.ullAvailPhys))
    }
}
pub(super) fn network() -> Result<Counters> {
    let mut out = Counters::new();
    // SAFETY: GetIfTable2 成功时返回包含 NumEntries 项的变长表，复制后统一释放。
    unsafe {
        let mut table = null_mut();
        let code = GetIfTable2(&mut table);
        if code != 0 {
            return Err(io_error(std::io::Error::from_raw_os_error(code as i32)));
        }
        for row in std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
        {
            let hardware = row.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if connected(
                hardware,
                row.OperStatus == 1 && row.MediaConnectState == 1,
                matches!(row.Type, 24 | 131),
            ) {
                out.insert(
                    row.InterfaceLuid.Value.to_string(),
                    (row.OutOctets, row.InOctets),
                );
            }
        }
        FreeMibTable(table.cast());
    }
    Ok(out)
}

struct Disk(HANDLE);
impl Drop for Disk {
    fn drop(&mut self) {
        // SAFETY: Disk 独占成功打开的句柄。
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub(super) fn disk() -> Result<Counters> {
    let mut names = vec![0u16; 65536];
    // SAFETY: 使用完整的 UTF-16 缓冲区，返回值是已写入的字符数。
    let count = unsafe { QueryDosDeviceW(null(), names.as_mut_ptr(), names.len() as u32) };
    if count == 0 {
        return Err(error());
    }
    let mut out = Counters::new();
    for raw in names[..count as usize].split(|c| *c == 0) {
        let name = String::from_utf16_lossy(raw);
        if name
            .strip_prefix("PhysicalDrive")
            .and_then(|s| s.parse::<u32>().ok())
            .is_none()
        {
            continue;
        }
        // SAFETY: 只申请查询权限。同步调用期间输入输出均存活且大小匹配。
        unsafe {
            let h = CreateFileW(
                wide(&format!(r"\\.\{name}")).as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return Err(error());
            }
            let disk = Disk(h);
            let query = STORAGE_PROPERTY_QUERY {
                PropertyId: StorageDeviceProperty,
                QueryType: PropertyStandardQuery,
                AdditionalParameters: [0],
            };
            let mut desc: STORAGE_DEVICE_DESCRIPTOR = zeroed();
            let mut bytes = 0;
            if DeviceIoControl(
                disk.0,
                IOCTL_STORAGE_QUERY_PROPERTY,
                (&raw const query).cast(),
                size_of::<STORAGE_PROPERTY_QUERY>() as u32,
                (&raw mut desc).cast(),
                size_of::<STORAGE_DEVICE_DESCRIPTOR>() as u32,
                &mut bytes,
                null_mut(),
            ) == 0
            {
                return Err(error());
            }
            if bytes < 32 {
                return Err(Failed);
            }
            if [
                BusTypeiScsi,
                BusTypeVirtual,
                BusTypeFileBackedVirtual,
                BusTypeSpaces,
            ]
            .contains(&desc.BusType)
            {
                continue;
            }
            let mut perf: DISK_PERFORMANCE = zeroed();
            if DeviceIoControl(
                disk.0,
                IOCTL_DISK_PERFORMANCE,
                null(),
                0,
                (&raw mut perf).cast(),
                size_of::<DISK_PERFORMANCE>() as u32,
                &mut bytes,
                null_mut(),
            ) == 0
            {
                return Err(error());
            }
            if bytes as usize != size_of::<DISK_PERFORMANCE>() {
                return Err(Failed);
            }
            out.insert(
                name,
                (
                    perf.BytesRead.try_into().map_err(|_| Failed)?,
                    perf.BytesWritten.try_into().map_err(|_| Failed)?,
                ),
            );
        }
    }
    Ok(out)
}

struct Pdh(isize);
impl Drop for Pdh {
    fn drop(&mut self) {
        // SAFETY: 每次查询只关闭一次，关联的计数器一并释放。
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}

fn status(s: u32) -> Result<()> {
    match s {
        0 => Ok(()),
        PDH_CSTATUS_NO_OBJECT | PDH_CSTATUS_NO_COUNTER | PDH_CSTATUS_NO_INSTANCE | PDH_NO_DATA => {
            Err(Unsupported)
        }
        5 | PDH_ACCESS_DENIED => Err(Availability::Denied),
        _ => Err(Failed),
    }
}
fn values(path: &str, rate: bool) -> Result<Vec<(String, f64)>> {
    let mut out = Vec::new();
    // SAFETY: PDH 要求的 8 字节对齐由 u64 保证。指针和字符串不得超出结果缓冲区。
    unsafe {
        let (mut query, mut counter) = (0, 0);
        status(PdhOpenQueryW(null(), 0, &mut query))?;
        let q = Pdh(query);
        status(PdhAddEnglishCounterW(
            q.0,
            wide(path).as_ptr(),
            0,
            &mut counter,
        ))?;
        status(PdhCollectQueryData(q.0))?;
        if rate {
            std::thread::sleep(std::time::Duration::from_millis(100));
            status(PdhCollectQueryData(q.0))?;
        }
        let (mut bytes, mut n) = (0, 0);
        let code =
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, null_mut());
        if code != PDH_MORE_DATA {
            status(code)?;
            return Err(Unsupported);
        }
        if bytes > 16 * 1024 * 1024 {
            return Err(Failed);
        }
        let mut data = vec![0u64; (bytes as usize).div_ceil(8)];
        let ptr = data.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        status(PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut n,
            ptr,
        ))?;
        if n as usize > data.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() {
            return Err(Failed);
        }
        let words = std::slice::from_raw_parts(data.as_ptr().cast::<u16>(), data.len() * 4);
        for item in std::slice::from_raw_parts(ptr, n as usize) {
            if item.FmtValue.CStatus > 1 {
                continue;
            }
            let off = (item.szName as usize)
                .checked_sub(data.as_ptr() as usize)
                .ok_or(Failed)?;
            let tail = words.get(off / 2..).ok_or(Failed)?;
            let end = tail.iter().position(|c| *c == 0).ok_or(Failed)?;
            out.push((
                String::from_utf16_lossy(&tail[..end]),
                item.FmtValue.Anonymous.doubleValue,
            ));
        }
    }
    Ok(out)
}
const DEDICATED: &str = r"\GPU Adapter Memory(*)\Dedicated Usage";
pub(super) fn cards() -> Result<Vec<String>> {
    Ok(values(DEDICATED, false)?.into_iter().map(|v| v.0).collect())
}
pub(super) fn sensor(m: Metric, card: &str) -> Result<Sensor> {
    match m {
        Metric::Gpu => {
            let mut engines = BTreeMap::new();
            for (name, value) in values(r"\GPU Engine(*)\Utilization Percentage", true)? {
                if let Some((_, engine)) = name.split_once(&format!("_{card}_eng_")) {
                    *engines.entry(engine.to_owned()).or_insert(0.0) += value;
                }
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|v| (v, None))
                .ok_or(Unsupported)
        }
        Metric::Vram => {
            let usage = |path: &str| {
                values(path, false)?
                    .into_iter()
                    .find_map(|(id, v)| (id == card).then_some(v))
                    .ok_or(Unsupported)
            };
            let local = usage(DEDICATED)?;
            if local > 0. {
                Ok((local, Some(MemoryKind::Dedicated)))
            } else {
                Ok((
                    usage(r"\GPU Adapter Memory(*)\Shared Usage")?,
                    Some(MemoryKind::Shared),
                ))
            }
        }
        Metric::CpuTemp | Metric::GpuTemp => {
            let zone = if m == Metric::CpuTemp { "cpu" } else { card };
            values(r"\Thermal Zone Information(*)\Temperature", false)?
                .into_iter()
                .find_map(|(id, v)| {
                    id.to_lowercase()
                        .contains(zone)
                        .then_some((v - 273.15, None))
                })
                .ok_or(Unsupported)
        }
        _ => Err(Unsupported),
    }
}
