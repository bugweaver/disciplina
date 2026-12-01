use crate::engine::WindowSample;

pub struct Captured {
    pub idle_ms: u64,
    pub foreground: WindowSample,
}

pub fn capture(self_pid: u32) -> Captured {
    #[cfg(windows)]
    {
        capture_windows(self_pid)
    }
    #[cfg(target_os = "macos")]
    {
        capture_macos(self_pid)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = self_pid;
        empty_capture()
    }
}

/// Asks for Accessibility once, so window titles can be read. Process names do not need it.
pub fn prepare() {
    #[cfg(target_os = "macos")]
    request_accessibility();
}

fn empty_capture() -> Captured {
    Captured {
        idle_ms: 0,
        foreground: WindowSample {
            exe: String::new(),
            title: String::new(),
            is_self: false,
        },
    }
}

#[cfg(windows)]
fn capture_windows(self_pid: u32) -> Captured {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    let idle_ms = idle_milliseconds();
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return Captured {
            idle_ms,
            foreground: empty_capture().foreground,
        };
    }

    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
    }
    let mut title_buf = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
    let title = if title_len > 0 {
        String::from_utf16_lossy(&title_buf[..title_len as usize])
    } else {
        String::new()
    };

    Captured {
        idle_ms,
        foreground: WindowSample {
            exe: process_name(pid),
            title,
            is_self: pid != 0 && pid == self_pid,
        },
    }
}

#[cfg(windows)]
fn idle_milliseconds() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime) as u64
    }
}

#[cfg(windows)]
fn process_name(pid: u32) -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    if pid == 0 {
        return String::new();
    }
    unsafe {
        let snapshot = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(handle) => handle,
            Err(_) => return String::new(),
        };
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut name = String::new();
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID == pid {
                    name = utf16_null(&entry.szExeFile);
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        name
    }
}

#[cfg(windows)]
fn utf16_null(buf: &[u16]) -> String {
    let end = buf.iter().position(|unit| *unit == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

#[cfg(target_os = "macos")]
fn capture_macos(self_pid: u32) -> Captured {
    use objc2_app_kit::NSWorkspace;

    let idle_ms = idle_milliseconds();
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return Captured {
            idle_ms,
            foreground: empty_capture().foreground,
        };
    };
    let pid = app.processIdentifier();
    Captured {
        idle_ms,
        foreground: WindowSample {
            exe: executable_name(&app),
            title: window_title(pid),
            is_self: pid > 0 && pid as u32 == self_pid,
        },
    }
}

#[cfg(target_os = "macos")]
fn idle_milliseconds() -> u64 {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

    // kCGAnyInputEventType is ~0. It shares bits with the last CGEventType value.
    let seconds = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::HIDSystemState,
        CGEventType(u32::MAX),
    );
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let millis = seconds * 1_000.0;
    if millis >= u64::MAX as f64 {
        u64::MAX
    } else {
        millis as u64
    }
}

#[cfg(target_os = "macos")]
fn executable_name(app: &objc2_app_kit::NSRunningApplication) -> String {
    if let Some(url) = app.executableURL() {
        if let Some(name) = url.lastPathComponent() {
            let name = name.to_string();
            if !name.is_empty() {
                return name;
            }
        }
    }
    app.localizedName()
        .map(|name| name.to_string())
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn window_title(pid: i32) -> String {
    use objc2_application_services::{AXIsProcessTrusted, AXUIElement};
    use objc2_core_foundation::CFString;

    if pid <= 0 || !unsafe { AXIsProcessTrusted() } {
        return String::new();
    }
    let element = unsafe { AXUIElement::new_application(pid) };
    let _ = unsafe { element.set_messaging_timeout(0.25) };
    let Some(window) = copy_attribute(&element, "AXFocusedWindow") else {
        return String::new();
    };
    let Some(window) = window.downcast_ref::<AXUIElement>() else {
        return String::new();
    };
    copy_attribute(window, "AXTitle")
        .as_ref()
        .and_then(|value| value.downcast_ref::<CFString>())
        .map(|title| title.to_string())
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn copy_attribute(
    element: &objc2_application_services::AXUIElement,
    name: &'static str,
) -> Option<objc2_core_foundation::CFRetained<objc2_core_foundation::CFType>> {
    use std::ptr::NonNull;

    use objc2_application_services::AXError;
    use objc2_core_foundation::{CFRetained, CFString, CFType};

    let attribute = CFString::from_static_str(name);
    let mut raw: *const CFType = std::ptr::null();
    let status = unsafe { element.copy_attribute_value(&attribute, NonNull::from(&mut raw)) };
    let ptr = NonNull::new(raw.cast_mut())?;
    let value = unsafe { CFRetained::from_raw(ptr) };
    (status == AXError::Success).then_some(value)
}

#[cfg(target_os = "macos")]
fn request_accessibility() {
    use objc2_application_services::AXIsProcessTrustedWithOptions;
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};

    let key = CFString::from_static_str("AXTrustedCheckOptionPrompt");
    let prompt = CFBoolean::new(true);
    let options = CFDictionary::<CFType, CFType>::from_slices(&[key.as_ref()], &[prompt.as_ref()]);
    let trusted = unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
    if !trusted {
        eprintln!(
            "нет доступа к Универсальному доступу: заголовки окон недоступны, имена приложений читаются"
        );
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::capture;

    #[test]
    fn capture_reads_the_frontmost_app() {
        let captured = capture(std::process::id());
        assert!(captured.idle_ms < 86_400_000);
        assert!(!captured.foreground.exe.is_empty());
    }
}
