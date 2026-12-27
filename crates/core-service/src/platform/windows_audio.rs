use super::{reading, Action, Outcome, OutputState};
use crate::store::hash;
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, *},
    System::Com::*,
};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

unsafe fn device(e: &IMMDeviceEnumerator) -> Outcome<(String, IMMDevice)> {
    let d = e
        .GetDefaultAudioEndpoint(eRender, eMultimedia)
        .map_err(|_| "unavailable")?;
    let raw = d.GetId().map_err(|_| "failed")?;
    let name = raw.to_string();
    CoTaskMemFree(Some(raw.0.cast()));
    Ok((hash(name.map_err(|_| "failed")?.as_bytes()), d))
}
pub fn access(write: Option<(&str, Action)>) -> Outcome<OutputState> {
    // 同一音频线程初始化 COM 并在所有接口释放后配对清理。
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| "unavailable")?;
        let _apt = Apartment;
        let e: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| "unavailable")?;
        let (key, d) = device(&e)?;
        let endpoint: IAudioEndpointVolume =
            d.Activate(CLSCTX_ALL, None).map_err(|_| "unavailable")?;
        if let Some((target, action)) = write {
            if target != key || device(&e)?.0 != key {
                return Err("changed");
            }
            match action {
                Action::Volume(x) => {
                    endpoint.SetMasterVolumeLevelScalar((x / 100.0) as f32, std::ptr::null())
                }
                Action::Mute(m) => endpoint.SetMute(m, std::ptr::null()),
            }
            .map_err(|_| "failed")?;
        }
        let x = endpoint
            .GetMasterVolumeLevelScalar()
            .map_err(|_| "failed")?;
        let m = endpoint.GetMute().map_err(|_| "failed")?.as_bool();
        if device(&e)?.0 != key {
            return Err("changed");
        }
        reading(&key, x as f64 * 100.0, m)
    }
}
