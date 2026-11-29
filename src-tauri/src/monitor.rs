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
    #[cfg(not(windows))]
    {
        let _ = self_pid;
        empty_capture()
    }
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
