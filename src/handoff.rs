//! TermAI as the Windows 11 default terminal: console programs Windows starts
//! (cmd from Win+R, a double-clicked .bat, …) open in a TermAI tab, the way they
//! open in Windows Terminal.
//!
//! How Windows does it: the inbox console host reads `HKCU\Console\%%Startup`
//! `DelegationConsole` and hands the new console session to that console host
//! (IConsoleHandoff). That host runs headless and hands the session's VT pipes to
//! the `DelegationTerminal` class through ITerminalHandoff3 (microsoft/terminal
//! src/host/proxy/ITerminalHandoff.idl). If either value is the inbox console
//! host's CLSID, Windows never hands off (src/propslib/DelegationConfig.cpp), so
//! TermAI borrows Windows Terminal's OpenConsole as the console half; Windows
//! Terminal's package also registers the marshalling proxy for ITerminalHandoff3.
//!
//! The terminal half is TermAI's COM class [`CLSID`]. The installer registers it
//! as a local server (per-user installs under HKCU, per-machine under HKLM):
//!
//! ```text
//! HKCU\Software\Classes\CLSID\{6E1C7D2B-3F4A-4B8E-9C1D-7A5E2F8B0C41}
//!     (Default) = "TermAI terminal handoff"
//! HKCU\Software\Classes\CLSID\{6E1C7D2B-3F4A-4B8E-9C1D-7A5E2F8B0C41}\LocalServer32
//!     (Default) = "C:\...\termai.exe"
//! ```
//!
//! COM appends `-Embedding` itself (a value already ending in it is harmless: the
//! process just sees it twice). It starts `termai.exe -Embedding`, which registers the class object
//! ([`startup`]) and opens a tab for every handoff it receives (`handoff_tick`).
//! The window stays open, and the class registered, while its tabs live; later
//! handoffs reach the same process.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use eframe::egui;

use crate::app::{Active, App, Session};
use crate::session::SessionHandle;

/// Started by COM (`-Embedding`) to receive handed-off console sessions.
static EMBEDDED: AtomicBool = AtomicBool::new(false);
/// Handed-off sessions waiting for the window to open their tabs.
static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());
/// The window's context, to wake it when a handoff arrives.
static CTX: OnceLock<egui::Context> = OnceLock::new();

#[cfg_attr(not(windows), allow(dead_code))]
struct Pending {
    handle: SessionHandle,
    /// The program's name, e.g. "cmd".
    name: String,
}

/// Whether COM started this process to receive console sessions; it then opens no
/// shell of its own.
pub fn embedded() -> bool {
    EMBEDDED.load(Ordering::Relaxed)
}

impl App {
    /// Opens a tab for each console session handed over since the last frame.
    pub(crate) fn handoff_tick(&mut self, ctx: &egui::Context) {
        CTX.get_or_init(|| {
            #[cfg(windows)]
            std::thread::spawn(repair_default);
            ctx.clone()
        });
        let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()));
        if pending.is_empty() {
            return;
        }
        for p in pending {
            let id = self.new_id();
            let mut s = Session::new(id, format!("Local · {}", p.name), None, std::env::consts::OS.to_string(), true, p.handle, self.vault.settings.scrollback);
            s.handoff = true;
            s.agent_mode = self.vault.settings.ai.default_agent_mode;
            self.sessions.push(s);
            self.active = Active::Session(id);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

#[cfg(windows)]
pub use imp::{can_be_default, is_default, repair_default, set_default, startup};

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};

    use windows_sys::core::{BOOL, BSTR, GUID, HRESULT};
    use windows_sys::Win32::Foundation::{
        DuplicateHandle, SysStringLen, CLASS_E_NOAGGREGATION, DUPLICATE_SAME_ACCESS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, E_NOINTERFACE, E_POINTER, HANDLE, STILL_ACTIVE, S_OK,
    };
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoRegisterClassObject, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, REGCLS_MULTIPLEUSE};
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteKeyValueW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
        RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    use super::{Pending, CTX, EMBEDDED, PENDING};
    use crate::session::{SessionCmd, SessionEvent, SessionHandle};

    /// TermAI's terminal handoff class (the installer registers it, see the module docs).
    const CLSID: GUID = GUID::from_u128(0x6E1C7D2B_3F4A_4B8E_9C1D_7A5E2F8B0C41);
    const CLSID_STR: &str = "{6E1C7D2B-3F4A-4B8E-9C1D-7A5E2F8B0C41}";
    /// "Let Windows decide", what `--unset-default-terminal` puts back.
    const CLSID_DEFAULT: &str = "{00000000-0000-0000-0000-000000000000}";
    /// Windows Terminal's OpenConsole (IConsoleHandoff): Stable, then Preview.
    const CONSOLE_HOSTS: [&str; 2] = ["{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}", "{06EC847C-C0A5-46B8-92CB-7C92F6E35CD5}"];
    const STARTUP_KEY: &str = r"Console\%%Startup";

    const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_C000_000000000046);
    const IID_ICLASSFACTORY: GUID = GUID::from_u128(0x00000001_0000_0000_C000_000000000046);
    const IID_ITERMINALHANDOFF3: GUID = GUID::from_u128(0x6F23DA90_15C5_4203_9DB0_64E73F1B1B00);

    /// ConPTY signal pipe messages (microsoft/terminal src/winconpty/winconpty.h).
    const PTY_SIGNAL_SHOWHIDE_WINDOW: u16 = 1;
    const PTY_SIGNAL_RESIZE_WINDOW: u16 = 8;

    /// `--set-default-terminal` / `--unset-default-terminal` run and return the exit
    /// code; `-Embedding` starts the handoff server and returns None (the window opens).
    pub fn startup() -> Option<i32> {
        // A link (from the ssh:// protocol handler) comes from a web page and may smuggle
        // extra arguments: with one present, none of these switches apply (see parse_args).
        if crate::launch::is_link_launch(&std::env::args().skip(1).collect::<Vec<_>>()) {
            return None;
        }
        for a in std::env::args().skip(1) {
            let set = match a.as_str() {
                "--set-default-terminal" => true,
                "--unset-default-terminal" => false,
                a if a.eq_ignore_ascii_case("-Embedding") || a.eq_ignore_ascii_case("/Embedding") => {
                    EMBEDDED.store(true, Ordering::Relaxed);
                    serve();
                    return None;
                }
                _ => continue,
            };
            return Some(match set_default(set) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("termai: {e}");
                    1
                }
            });
        }
        None
    }

    // ----- Default terminal setting -----

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn startup_value(name: &str) -> Option<String> {
        let mut buf = [0u16; 64];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(STARTUP_KEY).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
        };
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]))
    }

    fn set_startup_value(name: &str, value: &str) -> std::io::Result<()> {
        let data = wide(value);
        let r = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(STARTUP_KEY).as_ptr(), wide(name).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
        };
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(r as i32))
        }
    }

    fn key_exists(root: HKEY, path: &str) -> bool {
        let mut key: HKEY = std::ptr::null_mut();
        let ok = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) } == ERROR_SUCCESS;
        if ok {
            unsafe { RegCloseKey(key) };
        }
        ok
    }

    /// The installed Windows Terminal console host that can hand sessions to TermAI.
    fn console_host() -> Option<&'static str> {
        CONSOLE_HOSTS.into_iter().find(|c| key_exists(HKEY_CLASSES_ROOT, &format!(r"PackagedCom\ClassIndex\{c}")))
    }

    /// Whether TermAI can become the default terminal (Windows Terminal is installed).
    fn console_host_available() -> bool {
        console_host().is_some()
    }

    /// Whether TermAI is the default terminal now.
    pub fn is_default() -> bool {
        startup_value("DelegationTerminal").is_some_and(|v| v.eq_ignore_ascii_case(CLSID_STR))
    }

    /// The program the installer registered for [`CLSID`] (HKCR merges the per-user and
    /// per-machine registrations), without quotes or `-Embedding`.
    fn registered_server() -> Option<std::path::PathBuf> {
        let mut buf = vec![0u16; 2048];
        let mut bytes = (buf.len() * 2) as u32;
        let key = wide(&format!(r"CLSID\{CLSID_STR}\LocalServer32"));
        let r = unsafe {
            RegGetValueW(HKEY_CLASSES_ROOT, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
        };
        if r != ERROR_SUCCESS {
            return None;
        }
        server_path(&String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]))
    }

    /// The program of a LocalServer32 command line.
    fn server_path(cmd: &str) -> Option<std::path::PathBuf> {
        let cmd = cmd.trim();
        let path = if let Some(rest) = cmd.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else {
            let lower = cmd.to_ascii_lowercase();
            ["-embedding", "/embedding"].iter().find(|s| lower.ends_with(&format!(" {s}"))).map_or(cmd, |s| cmd[..cmd.len() - s.len() - 1].trim_end())
        };
        (!path.is_empty()).then(|| std::path::PathBuf::from(path))
    }

    fn same_exe(registered: &std::path::Path, current: &std::path::Path) -> bool {
        let (Ok(a), Ok(b)) = (registered.canonicalize(), current.canonicalize()) else {
            return false;
        };
        a.is_file() && (a == b || a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()))
    }

    /// Whether Windows can start TermAI's handoff class: it is registered and its
    /// program matches this executable (not a portable zip, a different install, or a
    /// hijacked LocalServer32 entry).
    fn class_registered() -> bool {
        let Ok(exe) = std::env::current_exe() else { return false };
        registered_server().is_some_and(|p| same_exe(&p, &exe))
    }

    /// Whether TermAI can become the default terminal: Windows Terminal's console host
    /// is installed and TermAI's handoff class is registered.
    pub fn can_be_default() -> bool {
        class_registered() && console_host_available()
    }

    /// Puts "Let Windows decide" back when the default terminal is TermAI's class but
    /// Windows can't start it (uninstalled, or set from a copy that never registered
    /// it): console programs would otherwise fail to open.
    pub fn repair_default() {
        if is_default() && !class_registered() {
            let _ = set_default(false);
        }
    }

    /// A value under the startup key: Ok(None) when it isn't there; an error when it
    /// can't be read (nothing is changed then).
    fn startup_value_checked(name: &str) -> std::io::Result<Option<String>> {
        let mut buf = vec![0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(STARTUP_KEY).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
        };
        match r {
            ERROR_SUCCESS => Ok(Some(String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]))),
            ERROR_FILE_NOT_FOUND => Ok(None),
            r => Err(std::io::Error::from_raw_os_error(r as i32)),
        }
    }

    /// Puts a startup value back as it was: `prev`, or deleted when there was none.
    fn restore_startup_value(name: &str, prev: Option<&str>) {
        match prev {
            Some(v) => {
                let _ = set_startup_value(name, v);
            }
            None => unsafe {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(STARTUP_KEY).as_ptr(), wide(name).as_ptr());
            },
        }
    }

    /// Sets both delegation values, or neither: when the second write fails the first
    /// is put back.
    fn set_delegation(console: &str, terminal: &str) -> std::io::Result<()> {
        let prev = startup_value_checked("DelegationConsole")?;
        set_startup_value("DelegationConsole", console)?;
        if let Err(e) = set_startup_value("DelegationTerminal", terminal) {
            restore_startup_value("DelegationConsole", prev.as_deref());
            return Err(e);
        }
        Ok(())
    }

    /// Makes TermAI the default terminal, or stops it being one ("Let Windows decide";
    /// left alone when another terminal was chosen since).
    pub fn set_default(on: bool) -> std::io::Result<()> {
        if on {
            if !class_registered() {
                return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "TermAI's default terminal component isn't installed"));
            }
            let host = console_host().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "TermAI needs Windows Terminal installed to become the default terminal (it uses its console host)")
            })?;
            set_delegation(host, CLSID_STR)
        } else if is_default() {
            set_delegation(CLSID_DEFAULT, CLSID_DEFAULT)
        } else {
            Ok(())
        }
    }

    // ----- COM server -----

    #[repr(C)]
    struct StartupInfo {
        title: BSTR,
        icon_path: BSTR,
        icon_index: i32,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_count_chars: u32,
        y_count_chars: u32,
        fill_attribute: u32,
        flags: u32,
        show_window: u16,
    }

    #[repr(C)]
    struct HandoffVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        establish_pty_handoff:
            unsafe extern "system" fn(*mut c_void, *mut HANDLE, *mut HANDLE, HANDLE, HANDLE, HANDLE, HANDLE, *const StartupInfo) -> HRESULT,
    }

    #[repr(C)]
    struct FactoryVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        create_instance: unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        lock_server: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    }

    /// A stateless COM object: a pointer to its vtable. Both objects live for the
    /// whole process, so reference counts are not kept.
    #[repr(C)]
    struct ComObject<V: 'static> {
        vtbl: &'static V,
    }

    static HANDOFF: ComObject<HandoffVtbl> = ComObject {
        vtbl: &HandoffVtbl { query_interface: handoff_qi, add_ref: static_ref, release: static_ref, establish_pty_handoff },
    };
    static FACTORY: ComObject<FactoryVtbl> = ComObject {
        vtbl: &FactoryVtbl { query_interface: factory_qi, add_ref: static_ref, release: static_ref, create_instance, lock_server },
    };

    fn guid_eq(a: &GUID, b: &GUID) -> bool {
        (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
    }

    unsafe fn query(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void, iid: &GUID) -> HRESULT {
        if ppv.is_null() || riid.is_null() {
            return E_POINTER;
        }
        if guid_eq(&*riid, &IID_IUNKNOWN) || guid_eq(&*riid, iid) {
            *ppv = this;
            S_OK
        } else {
            *ppv = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn handoff_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
        query(this, riid, ppv, &IID_ITERMINALHANDOFF3)
    }

    unsafe extern "system" fn factory_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
        query(this, riid, ppv, &IID_ICLASSFACTORY)
    }

    unsafe extern "system" fn static_ref(_: *mut c_void) -> u32 {
        1
    }

    unsafe extern "system" fn create_instance(_: *mut c_void, outer: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
        if !outer.is_null() {
            return CLASS_E_NOAGGREGATION;
        }
        handoff_qi(&HANDOFF as *const _ as *mut c_void, riid, ppv)
    }

    unsafe extern "system" fn lock_server(_: *mut c_void, _: BOOL) -> HRESULT {
        S_OK
    }

    /// Registers the class object from a multithreaded apartment: handoff calls arrive
    /// on COM's own threads, independent of the window's event loop.
    fn serve() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
            let mut cookie = 0;
            let hr = if hr < 0 {
                hr
            } else {
                unsafe { CoRegisterClassObject(&CLSID, &FACTORY as *const _ as *mut c_void, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE as u32, &mut cookie) }
            };
            let _ = tx.send(hr);
            // The apartment, and with it the registration, lasts as long as this thread.
            loop {
                std::thread::park();
            }
        });
        // Register before the window opens: the console host waits on it.
        if let Ok(hr) = rx.recv() {
            if hr < 0 {
                eprintln!("termai: could not register the terminal handoff class (0x{hr:08X})");
            }
        }
    }

    fn last_hr() -> HRESULT {
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        ((e & 0xFFFF) | 0x8007_0000) as HRESULT
    }

    fn pipe() -> Result<(OwnedHandle, OwnedHandle), HRESULT> {
        let (mut read, mut write): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
        if unsafe { CreatePipe(&mut read, &mut write, std::ptr::null(), 128 * 1024) } == 0 {
            return Err(last_hr());
        }
        Ok(unsafe { (OwnedHandle::from_raw_handle(read), OwnedHandle::from_raw_handle(write)) })
    }

    /// Our own copy of a handle COM lent us for the call.
    fn duplicate(h: HANDLE, access: u32) -> Result<OwnedHandle, HRESULT> {
        let mut out: HANDLE = std::ptr::null_mut();
        let opts = if access == 0 { DUPLICATE_SAME_ACCESS } else { 0 };
        let ok = unsafe { DuplicateHandle(GetCurrentProcess(), h, GetCurrentProcess(), &mut out, access, 0, opts) };
        if ok == 0 {
            return Err(last_hr());
        }
        Ok(unsafe { OwnedHandle::from_raw_handle(out) })
    }

    /// The file name of a process's program, without ".exe".
    fn program_name(process: &OwnedHandle) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        if unsafe { QueryFullProcessImageNameW(process.as_raw_handle(), PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } == 0 {
            return None;
        }
        program_stem(&String::from_utf16_lossy(&buf[..len as usize]))
    }

    fn program_stem(path: &str) -> Option<String> {
        std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty())
    }

    /// ITerminalHandoff3::EstablishPtyHandoff. `input`/`output` are ours to create:
    /// the console host reads keystrokes from `*input` and writes VT output to
    /// `*output`. The other handles are lent for the call.
    unsafe extern "system" fn establish_pty_handoff(
        _this: *mut c_void,
        input: *mut HANDLE,
        output: *mut HANDLE,
        signal: HANDLE,
        _reference: HANDLE,
        _server: HANDLE,
        client: HANDLE,
        startup: *const StartupInfo,
    ) -> HRESULT {
        if input.is_null() || output.is_null() {
            return E_POINTER;
        }
        let title = startup.as_ref().filter(|s| !s.title.is_null()).map(|s| {
            let len = SysStringLen(s.title) as usize;
            String::from_utf16_lossy(std::slice::from_raw_parts(s.title, len))
        });
        match accept(signal, client, title) {
            Ok((host_in, host_out)) => {
                *input = host_in.into_raw_handle();
                *output = host_out.into_raw_handle();
                S_OK
            }
            Err(hr) => hr,
        }
    }

    /// Attaches a session to the handed-off console; returns the console host's ends
    /// of the input and output pipes.
    fn accept(signal: HANDLE, client: HANDLE, title: Option<String>) -> Result<(OwnedHandle, OwnedHandle), HRESULT> {
        let (host_in, input) = pipe()?;
        let (output, host_out) = pipe()?;
        let signal = duplicate(signal, 0)?;
        let client = duplicate(client, PROCESS_QUERY_LIMITED_INFORMATION).ok();
        let name = client
            .as_ref()
            .and_then(program_name)
            .or_else(|| title.as_deref().and_then(program_stem))
            .unwrap_or_else(|| "Console".into());
        let handle = attach(File::from(input), File::from(output), File::from(signal), client);
        PENDING.lock().unwrap_or_else(|e| e.into_inner()).push(Pending { handle, name });
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
        Ok((host_in, host_out))
    }

    fn signal_packet(signal: &mut File, words: &[u16]) {
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let _ = signal.write_all(&bytes);
    }

    /// A session over the console host's pipes: keystrokes go to `input`, VT output
    /// comes from `output`, and size changes go over the ConPTY signal pipe.
    fn attach(mut input: File, mut output: File, mut signal: File, client: Option<OwnedHandle>) -> SessionHandle {
        let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::unbounded_channel::<SessionCmd>();
        let (ev_tx, ev_rx) = std::sync::mpsc::channel();
        // The console host starts hidden at its own size: tell it the tab shows it, at
        // the size of a new session's terminal (Session::new); the view resizes it later.
        signal_packet(&mut signal, &[PTY_SIGNAL_SHOWHIDE_WINDOW, 1]);
        signal_packet(&mut signal, &[PTY_SIGNAL_RESIZE_WINDOW, 120, 32]);
        let _ = ev_tx.send(SessionEvent::Connected);
        let cmd_close = cmd_tx.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            // Output ends when the console host exits, after its last program has.
            while let Ok(n @ 1..) = output.read(&mut buf) {
                let _ = ev_tx.send(SessionEvent::Output(buf[..n].to_vec()));
                if let Some(ctx) = CTX.get() {
                    ctx.request_repaint();
                }
            }
            // Signal the writer thread immediately so `input` and `signal` handles close
            // as soon as the console host exits instead of lingering until tab close.
            let _ = cmd_close.send(SessionCmd::Close);
            let mut code = 0u32;
            let exited = client.is_some_and(|c| unsafe { GetExitCodeProcess(c.as_raw_handle(), &mut code) } != 0);
            let msg = if exited && code != 0 && code != STILL_ACTIVE as u32 {
                format!("The program exited with code {}", code as i32)
            } else {
                "The program exited".into()
            };
            let _ = ev_tx.send(SessionEvent::Closed(msg));
            if let Some(ctx) = CTX.get() {
                ctx.request_repaint();
            }
        });
        std::thread::spawn(move || {
            while let Some(cmd) = cmd_rx.blocking_recv() {
                match cmd {
                    SessionCmd::Data(d) => {
                        if input.write_all(&d).is_err() {
                            break;
                        }
                    }
                    SessionCmd::Secret(mut d) => {
                        let res = input.write_all(&d);
                        crate::credentials::wipe_bytes(&mut d);
                        if res.is_err() {
                            break;
                        }
                    }
                    SessionCmd::Resize(c, r) => signal_packet(&mut signal, &[PTY_SIGNAL_RESIZE_WINDOW, c, r]),
                    SessionCmd::Close => break,
                }
            }
            // Closing the signal pipe closes the console, like closing its window.
        });
        SessionHandle { cmd: cmd_tx, events: ev_rx, ssh: Arc::new(Mutex::new(None)), remote_forwards: Arc::new(Mutex::new(HashMap::new())) }
    }

    #[cfg(test)]
    mod tests {
        use super::{attach, pipe, same_exe, server_path};
        use std::fs::File;
        use std::io::Read;
        use std::path::PathBuf;

        #[test]
        fn server_path_strips_quotes_and_embedding() {
            assert_eq!(server_path(r#""C:\Program Files\TermAI\termai.exe" -Embedding"#), Some(PathBuf::from(r"C:\Program Files\TermAI\termai.exe")));
            assert_eq!(server_path(r"C:\Program Files\TermAI\termai.exe -Embedding"), Some(PathBuf::from(r"C:\Program Files\TermAI\termai.exe")));
            assert_eq!(server_path(r"C:\TermAI\termai.exe /EMBEDDING"), Some(PathBuf::from(r"C:\TermAI\termai.exe")));
            assert_eq!(server_path(r"C:\TermAI\termai.exe"), Some(PathBuf::from(r"C:\TermAI\termai.exe")));
            assert_eq!(server_path("  "), None);
        }

        #[test]
        fn same_exe_matches_canonical_case_insensitive_and_rejects_other_files() {
            let dir = std::env::temp_dir().join(format!("termai-handoff-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("TermAI.exe");
            let other = dir.join("Other.exe");
            std::fs::write(&exe, b"exe").unwrap();
            std::fs::write(&other, b"other").unwrap();
            let upper = PathBuf::from(exe.to_string_lossy().to_ascii_uppercase());
            assert!(same_exe(&exe, &exe));
            assert!(same_exe(&upper, &exe));
            assert!(!same_exe(&other, &exe));
            assert!(!same_exe(&dir.join("missing.exe"), &exe));
            let _ = std::fs::remove_dir_all(&dir);
        }

        #[test]
        fn attach_closes_writer_handles_when_output_eofs() {
            let (host_in, input) = pipe().unwrap();
            let (output, host_out) = pipe().unwrap();
            let (sig_read, sig_write) = pipe().unwrap();
            let _handle = attach(File::from(input), File::from(output), File::from(sig_write), None);
            // Simulate the console host exiting (closes its write end of `output`).
            drop(host_out);
            // Both `input` and `signal` write ends must now close promptly even while `_handle` is kept alive.
            let mut in_rd = File::from(host_in);
            let mut buf = Vec::new();
            assert_eq!(in_rd.read_to_end(&mut buf).unwrap(), 0);
            let mut sig_rd = File::from(sig_read);
            let mut sig_buf = Vec::new();
            // Initial show+resize packets were written; read_to_end only finishes once `signal` closes.
            assert!(sig_rd.read_to_end(&mut sig_buf).unwrap() >= 10);
        }
    }
}
