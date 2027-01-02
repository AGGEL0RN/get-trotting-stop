//! Privilege detection and optional elevation for hardware features.
#[cfg(target_os = "windows")]
pub fn is_elevated() -> bool {
    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    unsafe { IsUserAnAdmin() != 0 }
}

#[cfg(target_os = "linux")]
pub fn is_elevated() -> bool {
    unsafe { geteuid() == 0 }
}

#[cfg(target_os = "linux")]
extern "C" {
    fn geteuid() -> u32;
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn is_elevated() -> bool {
    false
}

/// On Windows, ask UAC to restart GTS elevated. If the user declines, continue
/// in normal mode and let the UI explain which hardware features may be limited.
#[cfg(target_os = "windows")]
pub fn request_elevation() -> bool {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
    if is_elevated() {
        return true;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn quote_arg(arg: &OsStr) -> String {
        let value = arg.to_string_lossy();
        if !value.chars().any(|ch| ch == ' ' || ch == '\t' || ch == '"') {
            return value.into_owned();
        }

        let mut out = String::from("\"");
        let mut slashes = 0usize;
        for ch in value.chars() {
            if ch == '\\' {
                slashes += 1;
            } else if ch == '"' {
                out.push_str(&"\\\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            } else {
                out.push_str(&"\\\\".repeat(slashes));
                slashes = 0;
                out.push(ch);
            }
        }
        out.push_str(&"\\\\".repeat(slashes * 2));
        out.push('"');
        out
    }

    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(_) => return false,
    };
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| quote_arg(&arg))
        .collect::<Vec<_>>()
        .join(" ");
    let file = wide(executable.as_os_str());
    let params: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();

    let result = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            file.as_ptr(),
            if args.is_empty() {
                std::ptr::null()
            } else {
                params.as_ptr()
            },
            std::ptr::null(),
            1,
        )
    };
    result > 32
}

#[cfg(not(target_os = "windows"))]
pub fn request_elevation() -> bool {
    is_elevated()
}
