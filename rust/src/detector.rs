use crate::win32::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

pub const IMG_WORK: &str =
    "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-active.gif";
pub const IMG_FLOAT: &str =
    "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-home.gif";
pub const IMG_SLEEP: &str =
    "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-idle.gif";

pub const IDLE_THRESHOLD_MINUTES: f64 = 5.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityInfo {
    pub details: String,
    pub state: Option<String>,
    pub large_image: &'static str,
}

struct ConvAnnotation {
    id: String,
    title: String,
    view_sec: u64,
}

pub struct Detector {
    user_profile: PathBuf,
    conv_project_id_cache: HashMap<String, String>,
    session_initialized: bool,
    last_user_activity: Instant,
    last_input_tick: u32,
    last_raw_title: Option<String>,
}

impl Detector {
    pub fn new() -> Self {
        let user_profile = std::env::var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        Self {
            user_profile,
            conv_project_id_cache: HashMap::new(),
            session_initialized: false,
            last_user_activity: Instant::now(),
            last_input_tick: 0,
            last_raw_title: None,
        }
    }

    pub fn reset_session(&mut self) {
        self.session_initialized = false;
        self.last_raw_title = None;
    }

    pub fn find_antigravity_pids() -> Vec<u32> {
        let mut pids = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return pids;
            }
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as DWORD;
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let name = from_wide_null(&pe.szExeFile);
                    if name.eq_ignore_ascii_case("Antigravity.exe") {
                        pids.push(pe.th32ProcessID);
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        pids
    }

    fn find_main_window_title(pids: &[u32]) -> String {
        struct EnumCtx {
            pids: HashSet<u32>,
            title: String,
        }
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam as *mut EnumCtx);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut pid: DWORD = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if !ctx.pids.contains(&pid) {
                return 1;
            }
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let t = String::from_utf16_lossy(&buf[..len as usize]).trim().to_string();
                if !t.is_empty() {
                    ctx.title = t;
                    return 0; // stop enumerating
                }
            }
            1
        }

        let mut ctx = EnumCtx {
            pids: pids.iter().copied().collect(),
            title: String::new(),
        };
        unsafe {
            EnumWindows(enum_proc, (&mut ctx as *mut EnumCtx) as LPARAM);
        }
        ctx.title
    }

    fn update_user_activity(&mut self, pids: &[u32], raw_title: &str) {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as UINT,
            dwTime: 0,
        };
        let got_input = unsafe { GetLastInputInfo(&mut lii) != 0 };

        if !self.session_initialized {
            self.session_initialized = true;
            self.last_user_activity = Instant::now();
            self.last_raw_title = Some(raw_title.to_string());
            if got_input {
                self.last_input_tick = lii.dwTime;
            }
            return;
        }

        if let Some(ref prev) = self.last_raw_title {
            if prev != raw_title {
                self.last_user_activity = Instant::now();
            }
        }
        self.last_raw_title = Some(raw_title.to_string());

        if got_input && lii.dwTime != self.last_input_tick {
            unsafe {
                let fg = GetForegroundWindow();
                if !fg.is_null() {
                    let mut fg_pid: DWORD = 0;
                    GetWindowThreadProcessId(fg, &mut fg_pid);
                    if pids.contains(&fg_pid) {
                        self.last_user_activity = Instant::now();
                    }
                }
            }
            self.last_input_tick = lii.dwTime;
        }
    }

    fn is_idle(&self, focused_conv_id: Option<&str>) -> bool {
        let user_age = self.last_user_activity.elapsed().as_secs_f64() / 60.0;
        let chat_age = self.get_last_chat_or_agent_activity_age_minutes(focused_conv_id);
        user_age.min(chat_age) >= IDLE_THRESHOLD_MINUTES
    }

    pub fn detect(&mut self, pids: &[u32], show_proj: bool, show_conv: bool) -> ActivityInfo {
        let raw_title = Self::find_main_window_title(pids);
        self.update_user_activity(pids, &raw_title);
        let clean_title = clean_window_title(&raw_title);

        // 1. Special app screens
        if clean_title.is_empty()
            || clean_title == "Antigravity"
            || clean_title == "Home"
            || clean_title == "New Chat"
            || clean_title == "New chat"
        {
            let idle = self.is_idle(None);
            return ActivityInfo {
                details: "On Home Screen".to_string(),
                state: Some(if idle { "Idling..." } else { "In Antigravity" }.to_string()),
                large_image: if idle { IMG_SLEEP } else { IMG_FLOAT },
            };
        }

        if matches!(
            clean_title.as_str(),
            "Settings" | "Customizations" | "Plugins" | "Marketplace" | "Extensions"
        ) {
            let idle = self.is_idle(None);
            return ActivityInfo {
                details: "Configuring Antigravity".to_string(),
                state: Some(if idle { "Idling...".to_string() } else { clean_title }),
                large_image: if idle { IMG_SLEEP } else { IMG_FLOAT },
            };
        }

        let projects_map = self.get_projects_map();

        // 2. Direct Project view
        for proj in projects_map.values() {
            if proj == &clean_title || (clean_title.chars().count() >= 4 && proj.starts_with(&clean_title)) {
                let idle = self.is_idle(None);
                if idle && !show_proj {
                    return ActivityInfo {
                        details: "Idling...".to_string(),
                        state: None,
                        large_image: IMG_SLEEP,
                    };
                }
                return ActivityInfo {
                    details: if show_proj {
                        format!("Project: {}", truncate(proj, 110))
                    } else {
                        "Working on a project".to_string()
                    },
                    state: Some(if idle { "Idling..." } else { "Active Session" }.to_string()),
                    large_image: if idle { IMG_SLEEP } else { IMG_WORK },
                };
            }
        }

        // 3. Conversation view
        let annotations = self.get_annotations();
        let mut matched: Option<&ConvAnnotation> = None;
        for a in &annotations {
            let dash_prefix = format!("{} -", a.title);
            let emdash_prefix = format!("{} \u{2014}", a.title);
            if a.title == clean_title
                || (clean_title.chars().count() >= 6 && a.title.starts_with(&clean_title))
                || clean_title.starts_with(&dash_prefix)
                || clean_title.starts_with(&emdash_prefix)
            {
                if matched.map_or(true, |m| a.view_sec > m.view_sec) {
                    matched = Some(a);
                }
            }
        }

        if let Some(m) = matched {
            let idle = self.is_idle(Some(&m.id));
            let proj_name = self.get_project_for_conversation(&m.id, &projects_map);
            let has_proj = proj_name.as_deref().map_or(false, |s| !s.is_empty());

            let (details, state) = if has_proj && show_proj && show_conv {
                (
                    format!("Project: {}", truncate(proj_name.as_deref().unwrap_or(""), 110)),
                    Some(if idle {
                        "Idling...".to_string()
                    } else {
                        format!("Chat: {}", truncate(&m.title, 110))
                    }),
                )
            } else if has_proj && show_proj {
                (
                    format!("Project: {}", truncate(proj_name.as_deref().unwrap_or(""), 110)),
                    Some(if idle { "Idling..." } else { "Active Session" }.to_string()),
                )
            } else if show_conv {
                (
                    format!("Chat: {}", truncate(&m.title, 110)),
                    Some(if idle { "Idling..." } else { "Active Session" }.to_string()),
                )
            } else if idle {
                ("Idling...".to_string(), None)
            } else {
                ("Working on a project".to_string(), Some("Active Session".to_string()))
            };

            return ActivityInfo {
                details,
                state,
                large_image: if idle { IMG_SLEEP } else { IMG_WORK },
            };
        }

        // 4. Fallback
        if self.is_idle(None) {
            ActivityInfo {
                details: "Idling...".to_string(),
                state: None,
                large_image: IMG_SLEEP,
            }
        } else {
            ActivityInfo {
                details: "Working on a project".to_string(),
                state: Some("Active Session".to_string()),
                large_image: IMG_WORK,
            }
        }
    }

    fn get_projects_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let dir = self.user_profile.join(r".gemini\config\projects");
        let Ok(entries) = fs::read_dir(dir) else {
            return map;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            if raw.contains("\"sidecar\"") {
                continue;
            }
            if let (Some(id), Some(name)) = (
                extract_json_string_field(&raw, "id"),
                extract_json_string_field(&raw, "name"),
            ) {
                if !id.is_empty() && !name.is_empty() {
                    map.insert(id, name);
                }
            }
        }
        map
    }

    fn get_annotations(&self) -> Vec<ConvAnnotation> {
        let mut list = Vec::new();
        let dir = self.user_profile.join(r".gemini\antigravity\annotations");
        let Ok(entries) = fs::read_dir(dir) else {
            return list;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("pbtxt") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let Some(title) = extract_pbtxt_string(&raw, "title") else {
                continue;
            };
            let view_sec = extract_pbtxt_view_seconds(&raw).unwrap_or(0);
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if !id.is_empty() {
                list.push(ConvAnnotation { id, title, view_sec });
            }
        }
        list
    }

    fn scan_file_for_project(
        path: &Path,
        projects_map: &HashMap<String, String>,
    ) -> (Option<String>, bool) {
        let Ok(mut f) = OpenOptions::new().read(true).share_mode(0x7).open(path) else {
            return (None, false);
        };
        let mut buf = vec![0u8; 524_288];
        let Ok(n) = f.read(&mut buf) else {
            return (None, false);
        };
        buf.truncate(n);

        let mut best_idx = usize::MAX;
        let mut best_id: Option<String> = None;
        let mut saw_outside = false;

        if let Some(idx) = find_bytes(&buf, b"outside-of-project") {
            best_idx = idx;
            saw_outside = true;
        }

        for id in projects_map.keys() {
            if let Some(idx) = find_bytes(&buf, id.as_bytes()) {
                if idx < best_idx {
                    best_idx = idx;
                    best_id = Some(id.clone());
                }
            }
        }
        (best_id, saw_outside)
    }

    fn get_project_for_conversation(
        &mut self,
        conv_id: &str,
        projects_map: &HashMap<String, String>,
    ) -> Option<String> {
        if conv_id.is_empty() || projects_map.is_empty() {
            return None;
        }
        if let Some(cached_id) = self.conv_project_id_cache.get(conv_id) {
            if cached_id.is_empty() {
                return None;
            }
            return projects_map.get(cached_id).cloned();
        }

        let db_path = self
            .user_profile
            .join(format!(r".gemini\antigravity\conversations\{}.db", conv_id));
        let wal_path = self
            .user_profile
            .join(format!(r".gemini\antigravity\conversations\{}.db-wal", conv_id));

        let (mut best_id, saw_outside_db) = Self::scan_file_for_project(&db_path, projects_map);
        let mut saw_outside_wal = false;
        if best_id.is_none() && !saw_outside_db {
            let (wal_id, wal_out) = Self::scan_file_for_project(&wal_path, projects_map);
            best_id = wal_id;
            saw_outside_wal = wal_out;
        }

        if let Some(id) = best_id {
            self.conv_project_id_cache.insert(conv_id.to_string(), id.clone());
            return projects_map.get(&id).cloned();
        }

        if saw_outside_db || saw_outside_wal {
            self.conv_project_id_cache
                .insert(conv_id.to_string(), String::new());
        }
        None
    }

    fn get_last_chat_or_agent_activity_age_minutes(&self, focused_conv_id: Option<&str>) -> f64 {
        let mut latest: Option<SystemTime> = None;

        if let Some(cid) = focused_conv_id {
            update_latest(&mut latest, self.get_conv_last_activity_time(cid));
        }

        let conv_dir = self.user_profile.join(r".gemini\antigravity\conversations");
        if let Ok(entries) = fs::read_dir(conv_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(".db") || name.ends_with(".db-wal") {
                    update_latest(&mut latest, file_mtime(&path));
                }
            }
        }

        let brain_root = self.user_profile.join(r".gemini\antigravity\brain");
        if let Ok(entries) = fs::read_dir(brain_root) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if dir.is_dir() {
                    update_latest(
                        &mut latest,
                        file_mtime(&dir.join(r".system_generated\logs\transcript.jsonl")),
                    );
                    update_latest(&mut latest, file_mtime(&dir.join("task.md")));
                }
            }
        }

        match latest {
            Some(t) => SystemTime::now()
                .duration_since(t)
                .map(|d| d.as_secs_f64() / 60.0)
                .unwrap_or(0.0),
            None => 999.0,
        }
    }

    fn get_conv_last_activity_time(&self, conv_id: &str) -> Option<SystemTime> {
        let mut latest: Option<SystemTime> = None;
        let brain_dir = self
            .user_profile
            .join(format!(r".gemini\antigravity\brain\{}", conv_id));
        update_latest(
            &mut latest,
            file_mtime(&brain_dir.join(r".system_generated\logs\transcript.jsonl")),
        );
        update_latest(&mut latest, file_mtime(&brain_dir.join("task.md")));

        let conv_dir = self.user_profile.join(r".gemini\antigravity\conversations");
        update_latest(&mut latest, file_mtime(&conv_dir.join(format!("{}.db-wal", conv_id))));
        update_latest(&mut latest, file_mtime(&conv_dir.join(format!("{}.db", conv_id))));
        latest
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

fn update_latest(latest: &mut Option<SystemTime>, candidate: Option<SystemTime>) {
    if let Some(c) = candidate {
        if latest.map_or(true, |l| c > l) {
            *latest = Some(c);
        }
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn clean_window_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.ends_with("...") {
        s.truncate(s.len() - 3);
        s = s.trim_end().to_string();
    } else if s.ends_with('\u{2026}') {
        let last_len = '\u{2026}'.len_utf8();
        s.truncate(s.len() - last_len);
        s = s.trim_end().to_string();
    }

    // Strip full or truncated " - Antigravity" or " — Antigravity" suffix (including bare " -")
    let suffix_target = "Antigravity";
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    for i in (0..chars.len()).rev() {
        let (byte_idx, ch) = chars[i];
        if (ch == '-' || ch == '\u{2014}') && i > 0 && chars[i - 1].1.is_whitespace() {
            let after_dash = s[byte_idx + ch.len_utf8()..].trim_start();
            if after_dash.is_empty() || suffix_target.starts_with(after_dash) {
                s = s[..byte_idx].trim_end().to_string();
                break;
            }
        }
    }
    s.trim().to_string()
}

pub fn truncate(text: &str, max_chars: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max_chars {
        return t.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let mut out: String = t.chars().take(keep).collect();
    out.push_str("...");
    out
}

fn extract_json_string_field(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut search_from = 0;
    while let Some(pos) = raw[search_from..].find(&needle) {
        let abs = search_from + pos + needle.len();
        let rest = raw[abs..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let after_colon = after_colon.trim_start();
            if let Some(after_quote) = after_colon.strip_prefix('"') {
                return parse_escaped_string(after_quote);
            }
        }
        search_from = abs;
    }
    None
}

fn extract_pbtxt_string(raw: &str, key: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(pos) = raw[search_from..].find(key) {
        let abs = search_from + pos;
        let boundary_ok = abs == 0
            || !raw[..abs]
                .chars()
                .next_back()
                .map_or(false, |c| c.is_alphanumeric() || c == '_');
        let after_key = abs + key.len();
        if boundary_ok {
            let rest = raw[after_key..].trim_start();
            if let Some(after_colon) = rest.strip_prefix(':') {
                let after_colon = after_colon.trim_start();
                if let Some(after_quote) = after_colon.strip_prefix('"') {
                    return parse_escaped_string(after_quote);
                }
            }
        }
        search_from = after_key;
    }
    None
}

fn extract_pbtxt_view_seconds(raw: &str) -> Option<u64> {
    let pos = raw.find("last_user_view_time")?;
    let rest = &raw[pos..];
    let sec_pos = rest.find("seconds")?;
    let after_sec = rest[sec_pos + "seconds".len()..].trim_start();
    let after_colon = after_sec.strip_prefix(':')?.trim_start();
    let digits: String = after_colon.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn parse_escaped_string(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_window_title_cases() {
        assert_eq!(clean_window_title("Antigravity Discord RPC -..."), "Antigravity Discord RPC");
        assert_eq!(clean_window_title("Antigravity RPC - Antigra..."), "Antigravity RPC");
        assert_eq!(clean_window_title("Aquaponics Project - Anti..."), "Aquaponics Project");
        assert_eq!(clean_window_title("Gitgoodgut - Antigravity"), "Gitgoodgut");
        assert_eq!(clean_window_title("Home \u{2014} Antigravity"), "Home");
        assert_eq!(clean_window_title("Antigravity"), "Antigravity");
        assert_eq!(clean_window_title("Creating Project From Goo..."), "Creating Project From Goo");
        assert_eq!(clean_window_title("My-Hyphenated-App - Ant..."), "My-Hyphenated-App");
    }

    #[test]
    fn test_extract_json_and_pbtxt() {
        let j = r#"{"id": "b86cc932-588e", "name": "Gitgoodgut"}"#;
        assert_eq!(extract_json_string_field(j, "id").as_deref(), Some("b86cc932-588e"));
        assert_eq!(extract_json_string_field(j, "name").as_deref(), Some("Gitgoodgut"));

        let pb = r#"title:"Antigravity Discord RPC"  last_user_view_time:{seconds:1798811021  nanos:716000000}"#;
        assert_eq!(extract_pbtxt_string(pb, "title").as_deref(), Some("Antigravity Discord RPC"));
        assert_eq!(extract_pbtxt_view_seconds(pb), Some(1798811021));
    }
}
