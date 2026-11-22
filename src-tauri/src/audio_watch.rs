//! 系统音频输出设备监听。
//!
//! Windows 上通过 Core Audio（IMMDeviceEnumerator）轮询默认播放设备：
//! 当原设备（耳机 / 蓝牙耳机）被拔掉或断联、默认输出切换到其他设备时，
//! 向前端发送 `audio-output-lost` 事件，由前端自动暂停音乐。
//!
//! 只在「原设备已不再处于 ACTIVE 状态」时才判定为断联，
//! 用户手动在系统里切换输出设备不会误触发暂停。

use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

/// 轮询间隔：足够快地在耳机拔出后暂停，又不会造成明显开销。
const POLL_INTERVAL: Duration = Duration::from_millis(1000);

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OutputLostPayload {
    /// 被断开（不再 ACTIVE）的原输出设备 ID
    device_id: String,
    /// 当前接管播放的输出设备 ID（无可用设备时为 None）
    current_device_id: Option<String>,
    /// `removed` = 原设备断开；`no-output` = 系统已无可用输出设备
    reason: String,
}

pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("aria-audio-watch".to_string())
        .spawn(move || {
            #[cfg(target_os = "windows")]
            watch_windows(app);
            #[cfg(not(target_os = "windows"))]
            {
                let _ = app;
            }
        })
        .ok();
}

#[cfg(target_os = "windows")]
fn watch_windows(app: AppHandle) {
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
    }

    let enumerator: IMMDeviceEnumerator = match unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    } {
        Ok(en) => en,
        Err(_) => {
            unsafe { CoUninitialize() };
            return;
        }
    };

    let mut prev_id = current_default_id(&enumerator);
    // 已经上报过断开的设备，避免同一设备反复触发
    let mut reported_lost: Option<String> = None;

    loop {
        thread::sleep(POLL_INTERVAL);
        let current_id = current_default_id(&enumerator);

        let mut lost_id: Option<String> = None;
        match (&prev_id, &current_id) {
            (Some(prev), Some(cur)) if prev != cur => {
                // 默认设备发生变化：只有原设备真的消失（拔耳机 / 蓝牙断联）才暂停，
                // 用户主动切换设备时原设备仍为 ACTIVE，不打扰播放。
                if !device_is_active(&enumerator, prev) {
                    lost_id = Some(prev.clone());
                }
            }
            (Some(prev), None) => lost_id = Some(prev.clone()),
            (Some(prev), Some(_)) => {
                // 默认设备没变，但可能已经变为「未插入 / 已禁用」状态
                if !device_is_active(&enumerator, prev) {
                    lost_id = Some(prev.clone());
                }
            }
            (None, _) => {}
        }

        if let Some(id) = lost_id {
            if reported_lost.as_deref() != Some(id.as_str()) {
                let reason = if current_id.is_none() { "no-output" } else { "removed" };
                emit_lost(&app, &id, current_id.clone(), reason);
                reported_lost = Some(id);
            }
        } else if current_id.is_some() {
            // 输出设备恢复正常，允许下次再次上报
            reported_lost = None;
        }

        prev_id = current_id;
    }
}

#[cfg(target_os = "windows")]
fn current_default_id(enumerator: &windows::Win32::Media::Audio::IMMDeviceEnumerator) -> Option<String> {
    use windows::Win32::Media::Audio::{eConsole, eRender};
    use windows::Win32::System::Com::CoTaskMemFree;

    unsafe {
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let raw = device.GetId().ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const core::ffi::c_void));
        id
    }
}

#[cfg(target_os = "windows")]
fn device_is_active(
    enumerator: &windows::Win32::Media::Audio::IMMDeviceEnumerator,
    device_id: &str,
) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::Media::Audio::DEVICE_STATE_ACTIVE;

    let id = HSTRING::from(device_id);
    unsafe {
        match enumerator.GetDevice(&id) {
            Ok(device) => match device.GetState() {
                Ok(state) => (state.0 & DEVICE_STATE_ACTIVE.0) != 0,
                Err(_) => false,
            },
            // GetDevice 失败通常意味着设备已经从系统中移除
            Err(_) => false,
        }
    }
}

#[cfg(target_os = "windows")]
fn emit_lost(app: &AppHandle, device_id: &str, current: Option<String>, reason: &str) {
    let payload = OutputLostPayload {
        device_id: device_id.to_string(),
        current_device_id: current,
        reason: reason.to_string(),
    };
    let _ = app.emit("audio-output-lost", payload);
}
