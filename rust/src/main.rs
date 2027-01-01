#![windows_subsystem = "windows"]

mod detector;
mod discord;
mod ui;
mod win32;

use detector::Detector;
use discord::{DiscordPipe, CLIENT_ID};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ui::WM_REFRESH_UI;
use win32::*;

const STARTUP_REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_VALUE_NAME: &str = "AntigravityDiscordRPC";

pub enum TrayCommand {
    ToggleRpc,
    ToggleShowProject,
    ToggleShowConv,
    ToggleStartup,
    OpenLog,
    Exit,
}

pub struct UiSnapshot {
    pub rpc_enabled: bool,
    pub show_project: bool,
    pub show_conv: bool,
    pub startup_enabled: bool,
    pub last_details: String,
    pub last_state: String,
}

struct SettingsState {
    rpc_enabled: bool,
    show_project: bool,
    show_conv: bool,
    last_details: String,
    last_state: String,
}

pub struct AppShared {
    exe_path: PathBuf,
    log_path: PathBuf,
    settings_path: PathBuf,
    running: AtomicBool,
    ui_hwnd: AtomicUsize,
    state: Mutex<SettingsState>,
    wake_lock: Mutex<bool>,
    wake_cv: Condvar,
}

impl AppShared {
    fn new() -> Self {
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("AntigravityRPC-Rust.exe"));
        let base_dir = exe_path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let log_path = base_dir.join("rpc.log");
        let settings_path = base_dir.join("settings.ini");

        let mut rpc_enabled = true;
        let mut show_project = true;
        let mut show_conv = false;

        if let Ok(raw) = fs::read_to_string(&settings_path) {
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim().to_ascii_lowercase();
                    let v = v.trim().to_ascii_lowercase();
                    let bv = matches!(v.as_str(), "true" | "1" | "yes");
                    match k.as_str() {
                        "rpcenabled" => rpc_enabled = bv,
                        "showprojectname" => show_project = bv,
                        "showconversationname" => show_conv = bv,
                        _ => {}
                    }
                }
            }
        }

        Self {
            exe_path,
            log_path,
            settings_path,
            running: AtomicBool::new(true),
            ui_hwnd: AtomicUsize::new(0),
            state: Mutex::new(SettingsState {
                rpc_enabled,
                show_project,
                show_conv,
                last_details: "Connecting to Discord...".to_string(),
                last_state: String::new(),
            }),
            wake_lock: Mutex::new(false),
            wake_cv: Condvar::new(),
        }
    }

    pub fn set_ui_hwnd(&self, hwnd: usize) {
        self.ui_hwnd.store(hwnd, Ordering::SeqCst);
    }

    pub fn notify_ui(&self) {
        let h = self.ui_hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                PostMessageW(h as HWND, WM_REFRESH_UI, 0, 0);
            }
        }
    }

    pub fn wake_worker(&self) {
        if let Ok(mut guard) = self.wake_lock.lock() {
            *guard = true;
            self.wake_cv.notify_all();
        }
    }

    fn wait_or_wake(&self, ms: u64) {
        if let Ok(mut guard) = self.wake_lock.lock() {
            if !*guard {
                if let Ok((g, _)) = self.wake_cv.wait_timeout(guard, Duration::from_millis(ms)) {
                    guard = g;
                } else {
                    return;
                }
            }
            *guard = false;
        }
    }

    pub fn snapshot(&self) -> UiSnapshot {
        let g = self.state.lock().unwrap();
        UiSnapshot {
            rpc_enabled: g.rpc_enabled,
            show_project: g.show_project,
            show_conv: g.show_conv,
            startup_enabled: self.is_startup_enabled(),
            last_details: g.last_details.clone(),
            last_state: g.last_state.clone(),
        }
    }

    fn update_status(&self, details: &str, state: &str) {
        if let Ok(mut g) = self.state.lock() {
            g.last_details = details.to_string();
            g.last_state = state.to_string();
        }
        self.notify_ui();
    }

    fn save_settings(&self) {
        let (rpc, proj, conv) = {
            let g = self.state.lock().unwrap();
            (g.rpc_enabled, g.show_project, g.show_conv)
        };
        let content = format!(
            "rpcEnabled={}\r\nshowProjectName={}\r\nshowConversationName={}\r\n",
            rpc, proj, conv
        );
        let _ = fs::write(&self.settings_path, content);
    }

    pub fn write_log(&self, msg: &str) {
        let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe {
            GetLocalTime(&mut st);
        }
        let line = format!(
            "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] {}\r\n",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, msg
        );
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }

    pub fn handle_command(&self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::ToggleRpc => {
                let on = {
                    let mut g = self.state.lock().unwrap();
                    g.rpc_enabled = !g.rpc_enabled;
                    g.rpc_enabled
                };
                self.save_settings();
                self.write_log(&format!("User toggled RPC -> {}", if on { "ON" } else { "OFF" }));
                self.update_status(
                    if on { "Connecting..." } else { "Paused (RPC Off)" },
                    if on { "" } else { "Discord presence hidden" },
                );
                self.wake_worker();
            }
            TrayCommand::ToggleShowProject => {
                let show = {
                    let mut g = self.state.lock().unwrap();
                    g.show_project = !g.show_project;
                    g.show_project
                };
                self.save_settings();
                self.write_log(&format!("Privacy setting: ShowProjectName -> {}", show));
                self.wake_worker();
            }
            TrayCommand::ToggleShowConv => {
                let show = {
                    let mut g = self.state.lock().unwrap();
                    g.show_conv = !g.show_conv;
                    g.show_conv
                };
                self.save_settings();
                self.write_log(&format!("Privacy setting: ShowConversationName -> {}", show));
                self.wake_worker();
            }
            TrayCommand::ToggleStartup => {
                let next = !self.is_startup_enabled();
                self.set_startup_enabled(next);
                self.write_log(&format!(
                    "Auto-start with Windows -> {}",
                    if self.is_startup_enabled() {
                        "Enabled"
                    } else {
                        "Disabled"
                    }
                ));
            }
            TrayCommand::OpenLog => {
                if !self.log_path.exists() {
                    let _ = fs::write(&self.log_path, "");
                }
                let _ = Command::new("notepad.exe").arg(&self.log_path).spawn();
            }
            TrayCommand::Exit => {
                self.write_log("Exiting Antigravity Discord RPC (Rust) tray app.");
                self.running.store(false, Ordering::SeqCst);
                self.wake_worker();
            }
        }
    }

    pub fn is_startup_enabled(&self) -> bool {
        let subkey = to_wide(STARTUP_REG_KEY);
        let val_name = to_wide(STARTUP_VALUE_NAME);
        unsafe {
            let mut hkey: HKEY = ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return false;
            }
            let mut reg_type: DWORD = 0;
            let mut size: DWORD = 0;
            let res = RegQueryValueExW(
                hkey,
                val_name.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                ptr::null_mut(),
                &mut size,
            );
            RegCloseKey(hkey);
            res == 0 && size > 2
        }
    }

    fn set_startup_enabled(&self, enable: bool) {
        let subkey = to_wide(STARTUP_REG_KEY);
        let val_name = to_wide(STARTUP_VALUE_NAME);
        unsafe {
            let mut hkey: HKEY = ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
                self.write_log("Startup registry open failed.");
                return;
            }
            if enable {
                let quoted = format!("\"{}\"", self.exe_path.display());
                let wide = to_wide(&quoted);
                let byte_len = (wide.len() * 2) as DWORD;
                let res = RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                );
                if res != 0 {
                    self.write_log(&format!("Startup registry write error: {}", res));
                }
            } else {
                RegDeleteValueW(hkey, val_name.as_ptr());
            }
            RegCloseKey(hkey);
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn worker_loop(shared: Arc<AppShared>) {
    let mut detector = Detector::new();
    let mut pipe: Option<DiscordPipe> = None;
    let mut start_unix: u64 = 0;
    let mut last_key = String::new();
    let mut last_send = Instant::now() - Duration::from_secs(120);
    let mut logged_first = false;
    let mut nonce_counter: u64 = 0;
    let my_pid = unsafe { GetCurrentProcessId() };

    while shared.running.load(Ordering::SeqCst) {
        let (rpc_enabled, show_proj, show_conv) = {
            let g = shared.state.lock().unwrap();
            (g.rpc_enabled, g.show_project, g.show_conv)
        };

        if !rpc_enabled {
            if pipe.is_some() {
                pipe = None;
                last_key.clear();
                logged_first = false;
                shared.write_log("RPC turned OFF; disconnected from Discord.");
            }
            shared.update_status("Paused (RPC Off)", "Discord presence hidden");
            shared.wait_or_wake(2000);
            continue;
        }

        let agy_pids = Detector::find_antigravity_pids();
        if agy_pids.is_empty() {
            detector.reset_session();
            if pipe.is_some() {
                pipe = None;
                last_key.clear();
                logged_first = false;
                shared.write_log("Antigravity closed; disconnected from Discord.");
            }
            shared.update_status(
                "Waiting for Antigravity...",
                "Open Antigravity App to show status",
            );
            shared.wait_or_wake(4000);
            continue;
        }

        if pipe.is_none() {
            let log_cb = |msg: &str| shared.write_log(msg);
            pipe = DiscordPipe::connect(&log_cb);
            if pipe.is_none() {
                shared.update_status(
                    "Waiting for Discord...",
                    "Make sure Discord desktop is running",
                );
                shared.wait_or_wake(5000);
                continue;
            }
            start_unix = now_unix();
            last_key.clear();
            logged_first = false;
        }

        let act = detector.detect(&agy_pids, show_proj, show_conv);
        let state_str = act.state.as_deref().unwrap_or("");
        let key = format!("{}|{}|{}", act.details, state_str, act.large_image);
        let elapsed = last_send.elapsed().as_secs_f64();

        if key != last_key || elapsed >= 60.0 {
            nonce_counter = nonce_counter.wrapping_add(1);
            let nonce = format!("agy-rust-{}-{}-{}", my_pid, now_unix(), nonce_counter);
            if let Some(ref mut p) = pipe {
                match p.set_activity(
                    my_pid,
                    &act.details,
                    act.state.as_deref(),
                    act.large_image,
                    start_unix,
                    &nonce,
                ) {
                    Ok(resp) => {
                        last_key = key;
                        last_send = Instant::now();
                        shared.update_status(&act.details, state_str);
                        if !logged_first {
                            shared.write_log(&format!("SET_ACTIVITY response: {}", resp));
                            logged_first = true;
                        } else {
                            shared.write_log(&format!(
                                "Updated activity -> [{}] | [{}]",
                                act.details, state_str
                            ));
                        }
                    }
                    Err(e) => {
                        shared.write_log(&format!("IPC error: {}. Reconnecting...", e));
                        pipe = None;
                        last_key.clear();
                        logged_first = false;
                        shared.update_status("Reconnecting to Discord...", "");
                    }
                }
            }
        }

        shared.wait_or_wake(4000);
    }
}

fn main() {
    let mutex_name = to_wide(r"Global\AntigravityDiscordRPC_TrayApp");
    let mutex_handle = unsafe { CreateMutexW(ptr::null_mut(), 1, mutex_name.as_ptr()) };
    if mutex_handle.is_null() {
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            CloseHandle(mutex_handle);
        }
        return;
    }

    let shared = Arc::new(AppShared::new());
    let snap = shared.snapshot();
    let pid = unsafe { GetCurrentProcessId() };
    shared.write_log(&format!(
        "Antigravity Discord RPC (Rust) tray app started (PID: {}, ClientId: {}, ShowProject: {}, ShowConv: {})",
        pid, CLIENT_ID, snap.show_project, snap.show_conv
    ));

    let worker_shared = Arc::clone(&shared);
    let worker = thread::spawn(move || worker_loop(worker_shared));

    ui::run_ui_loop(Arc::clone(&shared));

    shared.running.store(false, Ordering::SeqCst);
    shared.wake_worker();
    let _ = worker.join();

    unsafe {
        ReleaseMutex(mutex_handle);
        CloseHandle(mutex_handle);
    }
}
