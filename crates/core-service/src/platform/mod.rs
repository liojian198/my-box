use crate::model::random;
use anyhow::{ensure, Result};
use std::path::Path;
use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
pub fn key(dir: &Path, new: bool) -> Result<Zeroizing<Vec<u8>>> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let name = crate::store::hash(dir.as_os_str().as_encoded_bytes());
    let args = ["application", "PhoneBox", "directory", &name];
    if new {
        let mut child = Command::new("/usr/bin/secret-tool")
            .args(["store", "--label=PhoneBox"])
            .args(args)
            .stdin(Stdio::piped())
            .spawn()?;
        let key = Zeroizing::new(hex::encode(random::<32>()));
        child.stdin.take().unwrap().write_all(key.as_bytes())?;
        ensure!(child.wait()?.success(), "系统密钥环不可写");
    }
    let out = Command::new("/usr/bin/secret-tool")
        .arg("lookup")
        .args(args)
        .output()?;
    ensure!(out.status.success(), "系统密钥环不可用");
    let text = Zeroizing::new(out.stdout);
    Ok(Zeroizing::new(hex::decode(
        std::str::from_utf8(&text)?.trim(),
    )?))
}
#[cfg(target_os = "macos")]
pub fn key(dir: &Path, new: bool) -> Result<Zeroizing<Vec<u8>>> {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    let name = crate::store::hash(dir.as_os_str().as_encoded_bytes());
    if new {
        set_generic_password("PhoneBox", &name, &random::<32>())?;
    }
    let bytes = Zeroizing::new(get_generic_password("PhoneBox", &name)?);
    ensure!(bytes.len() == 32, "钥匙串数据错误");
    Ok(bytes)
}
#[cfg(windows)]
pub fn key(dir: &Path, new: bool) -> Result<Zeroizing<Vec<u8>>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::*,
        },
    };
    fn dpapi(input: &[u8], protect: bool) -> Result<Zeroizing<Vec<u8>>> {
        let data = CRYPT_INTEGER_BLOB {
            cbData: input.len().try_into()?,
            pbData: input.as_ptr().cast_mut(),
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // DPAPI 在成功时返回 LocalAlloc 内存；复制后清零并释放。
        unsafe {
            if protect {
                CryptProtectData(
                    &data,
                    PCWSTR::null(),
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )?
            } else {
                CryptUnprotectData(
                    &data,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )?
            }
            let slice = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let value = Zeroizing::new(slice.to_vec());
            slice.fill(0);
            let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
            Ok(value)
        }
    }
    let path = dir.join("master.dpapi");
    if new {
        std::fs::write(&path, dpapi(&random::<32>(), true)?.as_slice())?;
    }
    ensure!(path.metadata()?.len() < 16384, "无效密钥");
    dpapi(&std::fs::read(path)?, false)
}
