//! Windows-only system calls: the taskbar identity, restart after updates, group policy
//! values and the TermAI entries in the Windows Credential Manager.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};

/// The AppUserModelID the installer's shortcuts carry too, so the taskbar groups the
/// running window with its pinned shortcut.
pub const APP_USER_MODEL_ID: &str = "TermAI.TermAI";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Gives the process TermAI's AppUserModelID; call before any window exists.
pub fn set_app_user_model_id() {
    let id = wide(APP_USER_MODEL_ID);
    // SAFETY: `id` is a NUL-terminated UTF-16 string that outlives the call.
    unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

/// The argument of the child that checks Mesa can make an OpenGL context (see `choose_opengl`).
pub const GL_PROBE_ARG: &str = "--gl-probe";

/// With the installer's "Software rendering" option, Mesa's opengl32.dll sits next to
/// termai.exe and Windows loads it instead of the system one before any of our code runs
/// (glutin imports opengl32 statically), so there is no falling back to the GPU driver.
/// Pins Mesa to llvmpipe: on a machine with a GPU it otherwise picks d3d12, which ends the
/// process on the first texture upload. Mesa kills the process rather than returning an
/// error, so a hidden child (`--gl-probe`) draws first; if it dies, the person is told why
/// instead of the window flashing and vanishing. The verdict is kept until the Mesa files
/// or the driver change. Call before any window exists.
pub fn choose_opengl() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) else { return };
    let Ok(mesa) = std::fs::metadata(dir.join("libgallium_wgl.dll")) else { return };
    if std::env::var_os("GALLIUM_DRIVER").is_none() {
        std::env::set_var("GALLIUM_DRIVER", "llvmpipe");
    }
    let mtime = mesa.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let print = format!("{} {} {}", mesa.len(), mtime, std::env::var("GALLIUM_DRIVER").unwrap_or_default());
    let cache = directories::ProjectDirs::from("org", "TermAI", "TermAI").map(|d| d.data_local_dir().join("software-gl.txt"));
    let saved = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok());
    let works = match saved.as_deref().and_then(|s| s.split_once(' ')) {
        Some((verdict, p)) if p == print => verdict == "ok",
        _ => {
            let works = mesa_makes_context();
            if let Some(c) = &cache {
                let _ = std::fs::create_dir_all(c.parent().unwrap_or(&dir));
                let _ = std::fs::write(c, format!("{} {print}", if works { "ok" } else { "off" }));
            }
            works
        }
    };
    if !works {
        software_rendering_failed();
    }
}

fn software_rendering_failed() -> ! {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text = wide("TermAI can't draw its window with Software rendering on this PC.\n\nReinstall TermAI without the Software rendering option.");
    let title = wide("TermAI");
    // SAFETY: both are NUL-terminated UTF-16 strings that outlive the call; no owner window.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
    std::process::exit(1)
}

/// Runs `termai.exe --gl-probe`, which exits 0 once its hidden window has a context.
fn mesa_makes_context() -> bool {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
    let Ok(exe) = std::env::current_exe() else { return true };
    let Ok(mut child) = std::process::Command::new(exe).arg(GL_PROBE_ARG).creation_flags(CREATE_NO_WINDOW).spawn() else { return true };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

/// The argument TermAI is restarted with after an update or a reboot (accepted and ignored:
/// the saved threads are in the sidebar to resume).
pub const RESTORED_ARG: &str = "--restored";

/// Asks Windows to start TermAI again when an installer (Restart Manager) or a reboot for
/// updates closes it; never after a crash or a hang.
pub fn register_restart() {
    use windows_sys::Win32::System::Recovery::{RegisterApplicationRestart, RESTART_NO_CRASH, RESTART_NO_HANG};
    let args = wide(RESTORED_ARG);
    // SAFETY: `args` is a NUL-terminated UTF-16 string; Windows copies it.
    unsafe {
        RegisterApplicationRestart(args.as_ptr(), RESTART_NO_CRASH | RESTART_NO_HANG);
    }
}

const POLICY_KEY: &str = r"Software\Policies\TermAI";

fn reg_dword(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (key, name) = (wide(key), wide(name));
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the strings are NUL-terminated; `value`/`size` describe a 4-byte buffer.
    let r = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut size) };
    (r == ERROR_SUCCESS).then_some(value)
}

fn reg_string(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut size: u32 = 0;
    // SAFETY: a null buffer asks for the size in bytes (terminator included).
    let r = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
    if r != ERROR_SUCCESS || size < 2 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: `buf` holds `size` bytes; RegGetValueW NUL-terminates REG_SZ data.
    let r = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if r != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// A DWORD policy value: the machine's (HKLM) wins over the user's (HKCU).
pub fn policy_dword(name: &str) -> Option<u32> {
    reg_dword(HKEY_LOCAL_MACHINE, POLICY_KEY, name).or_else(|| reg_dword(HKEY_CURRENT_USER, POLICY_KEY, name))
}

/// A string policy value: the machine's (HKLM) wins over the user's (HKCU).
pub fn policy_string(name: &str) -> Option<String> {
    reg_string(HKEY_LOCAL_MACHINE, POLICY_KEY, name).or_else(|| reg_string(HKEY_CURRENT_USER, POLICY_KEY, name))
}

/// Every account name TermAI stored in the Credential Manager: the keyring crate saves
/// generic credentials as target `"{account}.{service}"` with user name `account`.
pub fn credential_accounts(service: &str) -> Vec<String> {
    use windows_sys::Win32::Security::Credentials::{CredEnumerateW, CredFree, CREDENTIALW, CRED_TYPE_GENERIC};
    let mut count: u32 = 0;
    let mut list: *mut *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: a null filter enumerates all of this user's credentials; freed below.
    if unsafe { CredEnumerateW(std::ptr::null(), 0, &mut count, &mut list) } == 0 {
        return vec![];
    }
    let suffix = format!(".{service}");
    let mut out = vec![];
    for i in 0..count as usize {
        // SAFETY: CredEnumerateW returned `count` valid credential pointers.
        let c = unsafe { &**list.add(i) };
        if c.Type != CRED_TYPE_GENERIC || c.TargetName.is_null() || c.UserName.is_null() {
            continue;
        }
        // SAFETY: both are NUL-terminated UTF-16 strings owned by `list`.
        let (target, user) = unsafe { (from_wide(c.TargetName), from_wide(c.UserName)) };
        if target.strip_suffix(&suffix) == Some(user.as_str()) {
            out.push(user);
        }
    }
    // SAFETY: `list` came from CredEnumerateW.
    unsafe { CredFree(list.cast()) };
    out
}

/// Closes every other TermAI process of this user (same exe name and account), so none
/// saves its settings or threads after `--purge-data` deletes them: their windows are
/// asked to close (they save on the way out), and any still running after `grace` are
/// terminated. Repeats a few times to catch one started meanwhile.
pub fn close_other_instances(grace: std::time::Duration) {
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{TerminateProcess, WaitForSingleObject};
    for _ in 0..3 {
        let procs = other_instances();
        if procs.is_empty() {
            return;
        }
        let pids: Vec<u32> = procs.iter().map(|p| p.0).collect();
        post_close(&pids);
        let deadline = Instant::now() + grace;
        for &(_, h) in &procs {
            let left = deadline.saturating_duration_since(Instant::now()).as_millis().min(u32::MAX as u128) as u32;
            // SAFETY: `h` is an open process handle with SYNCHRONIZE and PROCESS_TERMINATE.
            unsafe {
                if WaitForSingleObject(h, left) == WAIT_TIMEOUT {
                    TerminateProcess(h, 1);
                    // One still exiting after this is found again by the next round.
                    WaitForSingleObject(h, 5000);
                }
                CloseHandle(h);
            }
        }
    }
}

/// Other running processes with this exe's file name that belong to this user, as
/// (pid, handle) with SYNCHRONIZE | PROCESS_TERMINATE access. The caller closes the handles.
fn other_instances() -> Vec<(u32, windows_sys::Win32::Foundation::HANDLE)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
    let Some(exe) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { return vec![] };
    let me = std::process::id();
    let Some(my_sid) = process_user(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() }) else { return vec![] };
    let mut out = vec![];
    // SAFETY: a process snapshot, walked with a correctly sized entry and closed below.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            if e.th32ProcessID != me && name.eq_ignore_ascii_case(&exe) {
                let h = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    if process_user(h).is_some_and(|sid| sid == my_sid) {
                        out.push((e.th32ProcessID, h));
                    } else {
                        CloseHandle(h);
                    }
                }
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// The account a process runs as, as the bytes of its SID (comparable with `==`).
fn process_user(process: windows_sys::Win32::Foundation::HANDLE) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetLengthSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::OpenProcessToken;
    // SAFETY: the token is queried into a buffer of the size it reports, then closed.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        // u64s keep TOKEN_USER aligned.
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) != 0;
        CloseHandle(token);
        if !ok {
            return None;
        }
        let sid = (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid;
        let n = GetLengthSid(sid) as usize;
        Some(std::slice::from_raw_parts(sid as *const u8, n).to_vec())
    }
}

/// Posts WM_CLOSE to the visible top-level windows of these processes.
fn post_close(pids: &[u32]) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER, WM_CLOSE};
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the `&[u32]` passed to EnumWindows below, alive for the call.
        let pids = unsafe { &*(lparam as *const &[u32]) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pids.contains(&pid) && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    // SAFETY: the callback only reads `pids` during the call.
    unsafe { EnumWindows(Some(each), &pids as *const &[u32] as LPARAM) };
}

/// # Safety
/// `p` must point to a NUL-terminated UTF-16 string.
unsafe fn from_wide(p: *const u16) -> String {
    let mut len = 0;
    while *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}
