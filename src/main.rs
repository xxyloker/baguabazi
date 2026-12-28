#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    #[cfg(all(windows, not(debug_assertions)))]
    if !is_gui_command() {
        attach_parent_console();
    }
    baguabazi::cli::run()
}

/// release 版以 GUI 子系统启动，不会自动附带控制台；
/// 只有 `gui` 以外的 CLI 子命令才需要重新挂到父控制台。
#[cfg(all(windows, not(debug_assertions)))]
fn is_gui_command() -> bool {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--dsn" {
            args.next();
        } else if !arg.starts_with('-') {
            return arg == "gui";
        }
    }
    false
}

#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console() {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
        fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
        fn SetStdHandle(n_std_handle: u32, h_handle: *mut c_void) -> i32;
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *mut c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: *mut c_void,
        ) -> *mut c_void;
    }

    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4;
    const GENERIC_READ_WRITE: u32 = 0xC000_0000;
    const FILE_SHARE_READ_WRITE: u32 = 0x3;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    fn is_valid(handle: *mut c_void) -> bool {
        !handle.is_null() && handle != INVALID_HANDLE_VALUE
    }

    unsafe {
        // 已被管道或文件重定向的标准句柄保持原样
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        let err = GetStdHandle(STD_ERROR_HANDLE);
        if is_valid(out) && is_valid(err) {
            return;
        }
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        let conout: Vec<u16> = OsStr::new("CONOUT$")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let handle = CreateFileW(
            conout.as_ptr(),
            GENERIC_READ_WRITE,
            FILE_SHARE_READ_WRITE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if !is_valid(handle) {
            return;
        }
        if !is_valid(out) {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
        }
        if !is_valid(err) {
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
}
