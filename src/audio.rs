// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

use windows::Win32::Foundation::{CloseHandle, HWND, S_OK};
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl, IAudioSessionControl2,
    IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};
use windows::core::{Interface, PWSTR};

pub struct Session {
    pub pid: u32,
    pub key: String,
    pub path: String,
    pub instance: String,
    volume: ISimpleAudioVolume,
}

impl Session {
    pub fn set_muted(&self, muted: bool) {
        let _ = unsafe { self.volume.SetMute(muted, std::ptr::null()) };
    }

    pub fn is_muted(&self) -> bool {
        unsafe { self.volume.GetMute() }.is_ok_and(windows::core::BOOL::as_bool)
    }

    pub fn set_volume(&self, level: f32) {
        let _ = unsafe {
            self.volume
                .SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null())
        };
    }

    pub fn volume(&self) -> Option<f32> {
        unsafe { self.volume.GetMasterVolume() }.ok()
    }

    pub fn file_name(&self) -> &str {
        file_name(&self.key)
    }
}

pub struct Mixer {
    devices: IMMDeviceEnumerator,
}

impl Mixer {
    pub fn new() -> Option<Self> {
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        Some(Self { devices })
    }

    pub fn sessions(&self) -> Vec<Session> {
        let mut out = Vec::new();
        unsafe {
            let Ok(list) = self
                .devices
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            else {
                return out;
            };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(device) = list.Item(i) else { continue };
                let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    continue;
                };
                let Ok(iter) = manager.GetSessionEnumerator() else {
                    continue;
                };
                for j in 0..iter.GetCount().unwrap_or(0) {
                    if let Ok(control) = iter.GetSession(j)
                        && let Some(session) = read_session(&control)
                    {
                        out.push(session);
                    }
                }
            }
        }
        out
    }
}

pub struct Foreground {
    pub pid: u32,
    pub title: String,
}

pub fn foreground() -> Option<Foreground> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then(|| Foreground {
        pid,
        title: window_title(hwnd),
    })
}

pub fn process_file_name(pid: u32) -> Option<String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
        while ok {
            if entry.th32ProcessID == pid {
                found = Some(utf16_to_string(&entry.szExeFile).to_lowercase());
                break;
            }
            ok = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

pub fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

unsafe fn read_session(control: &IAudioSessionControl) -> Option<Session> {
    unsafe {
        if control.GetState().ok()? == AudioSessionStateExpired {
            return None;
        }
        let control2: IAudioSessionControl2 = control.cast().ok()?;
        if control2.IsSystemSoundsSession() == S_OK {
            return None;
        }
        let pid = control2.GetProcessId().ok()?;
        if pid == 0 {
            return None;
        }
        let path = exe_path(&take_string(control2.GetSessionIdentifier().ok()?))?;
        let instance = take_string(control2.GetSessionInstanceIdentifier().ok()?);
        let volume = control.cast().ok()?;
        Some(Session {
            pid,
            key: path.to_lowercase(),
            path,
            instance,
            volume,
        })
    }
}

unsafe fn take_string(value: PWSTR) -> String {
    if value.is_null() {
        return String::new();
    }
    unsafe {
        let text = value.to_string().unwrap_or_default();
        CoTaskMemFree(Some(value.0 as *const _));
        text
    }
}

fn exe_path(identifier: &str) -> Option<String> {
    let rest = &identifier[identifier.find('|')? + 1..];
    let path = &rest[..rest.find("%b").unwrap_or(rest.len())];
    (!path.is_empty() && !path.starts_with('#')).then(|| path.to_owned())
}

fn window_title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    let title = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
    let title = title.trim();
    if title.chars().count() > 60 {
        title.chars().take(57).chain("...".chars()).collect()
    } else {
        title.to_owned()
    }
}

fn utf16_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
