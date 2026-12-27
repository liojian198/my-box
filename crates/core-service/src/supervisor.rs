use crate::model::{object, LIMIT};
use anyhow::{ensure, Result};
use std::{
    fs::File,
    io::{BufRead, Read},
    path::Path,
};

pub fn acquire(dir: &Path) -> Result<File> {
    std::fs::create_dir_all(dir)?;
    let f = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("core.lock"))?;
    f.try_lock()?;
    Ok(f)
}
pub fn frame(r: &mut impl BufRead) -> Result<serde_json::Value> {
    let mut bytes = Vec::new();
    r.take((LIMIT + 1) as u64).read_until(b'\n', &mut bytes)?;
    ensure!(bytes.pop() == Some(b'\n'), "管道断开或帧过大");
    object(&bytes).map_err(anyhow::Error::msg)
}
#[cfg(unix)]
pub fn parent() -> Result<impl Fn() -> bool + Send> {
    let pid = unsafe { libc::getppid() };
    ensure!(pid > 1, "父进程无效");
    Ok(move || unsafe { libc::getppid() == pid })
}
#[cfg(windows)]
pub fn parent() -> Result<impl Fn() -> bool + Send> {
    use windows::Win32::{
        Foundation::*,
        System::{Diagnostics::ToolHelp::*, Threading::*},
    };
    struct Handle(HANDLE);
    // 仅执行等待或关闭，拥有独立的进程句柄引用。
    unsafe impl Send for Handle {}
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    impl Handle {
        fn alive(&self) -> bool {
            unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
        }
    }
    unsafe {
        let snap = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut item = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(snap.0, &mut item)?;
        while item.th32ProcessID != std::process::id() {
            Process32NextW(snap.0, &mut item)?
        }
        let h = Handle(OpenProcess(
            PROCESS_SYNCHRONIZE,
            false,
            item.th32ParentProcessID,
        )?);
        ensure!(h.alive(), "父进程已退出");
        Ok(move || h.alive())
    }
}
