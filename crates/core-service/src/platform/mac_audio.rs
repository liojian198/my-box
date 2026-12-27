use super::{reading, Action, Outcome, OutputState};
use crate::store::hash;
use std::ffi::c_void;
#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}
#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyData(
        id: u32,
        addr: *const Address,
        len: u32,
        q: *const c_void,
        size: *mut u32,
        out: *mut c_void,
    ) -> i32;
    fn AudioObjectSetPropertyData(
        id: u32,
        addr: *const Address,
        len: u32,
        q: *const c_void,
        size: u32,
        input: *const c_void,
    ) -> i32;
}
fn prop(id: u32, code: [u8; 4], write: Option<u32>) -> Outcome<u32> {
    let addr = Address {
        selector: u32::from_be_bytes(code),
        scope: u32::from_be_bytes(if id == 1 { *b"glob" } else { *b"outp" }),
        element: 0,
    };
    let mut size = 4u32;
    let mut value = 0u32;
    // 仅访问固定宽度的 AudioDeviceID、Float32 和 UInt32 属性。
    unsafe {
        if let Some(x) = write {
            if AudioObjectSetPropertyData(
                id,
                &addr,
                0,
                std::ptr::null(),
                4,
                (&x as *const u32).cast(),
            ) != 0
            {
                return Err("failed");
            }
        }
        if AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&mut value as *mut u32).cast(),
        ) != 0
            || size != 4
        {
            return Err("unavailable");
        }
    }
    Ok(value)
}
pub fn access(write: Option<(&str, Action)>) -> Outcome<OutputState> {
    let device = prop(1, *b"dOut", None)?;
    if device == 0 {
        return Err("unavailable");
    }
    let key = hash(&device.to_be_bytes());
    if let Some((target, action)) = write {
        if target != key {
            return Err("changed");
        }
        match action {
            Action::Volume(x) => prop(device, *b"volm", Some(((x / 100.) as f32).to_bits()))?,
            Action::Mute(m) => prop(device, *b"mute", Some(m as u32))?,
        };
    }
    let value = f32::from_bits(prop(device, *b"volm", None)?) as f64 * 100.;
    let mute = prop(device, *b"mute", None)? != 0;
    if prop(1, *b"dOut", None)? != device {
        return Err("changed");
    }
    reading(&key, value, mute)
}
