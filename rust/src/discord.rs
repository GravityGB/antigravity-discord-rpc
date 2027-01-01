use crate::win32::*;
use std::ffi::c_void;
use std::ptr;

pub const CLIENT_ID: &str = "1579529336346771537";

pub struct DiscordPipe {
    handle: HANDLE,
}

impl DiscordPipe {
    pub fn connect(log: &dyn Fn(&str)) -> Option<Self> {
        for i in 0..=9 {
            let pipe_name = format!(r"\\.\pipe\discord-ipc-{}", i);
            let wide = to_wide(&pipe_name);
            unsafe {
                if WaitNamedPipeW(wide.as_ptr(), 300) == 0 {
                    // Pipe may still be connectable directly if already listening; try CreateFileW anyway
                }
                let h = CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                );
                if h.is_null() || h == INVALID_HANDLE_VALUE {
                    continue;
                }
                let mut pipe = DiscordPipe { handle: h };
                let hs = format!("{{\"v\":1,\"client_id\":\"{}\"}}", CLIENT_ID);
                if pipe.send_frame(0, &hs).is_ok() {
                    if let Ok((op, resp)) = pipe.read_frame() {
                        if op == 1 {
                            log(&format!("Connected to discord-ipc-{} (opcode 1)", i));
                            return Some(pipe);
                        }
                        log(&format!(
                            "Handshake rejected on discord-ipc-{} (opcode {}): {}",
                            i, op, resp
                        ));
                    }
                }
            }
        }
        None
    }

    pub fn send_frame(&mut self, opcode: i32, json: &str) -> Result<(), String> {
        let body = json.as_bytes();
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend_from_slice(&opcode.to_le_bytes());
        frame.extend_from_slice(&(body.len() as i32).to_le_bytes());
        frame.extend_from_slice(body);

        let mut written_total = 0usize;
        while written_total < frame.len() {
            let mut written: DWORD = 0;
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    frame[written_total..].as_ptr() as *const c_void,
                    (frame.len() - written_total) as DWORD,
                    &mut written,
                    ptr::null_mut(),
                )
            };
            if ok == 0 || written == 0 {
                return Err("WriteFile failed on Discord IPC pipe".to_string());
            }
            written_total += written as usize;
        }
        unsafe {
            FlushFileBuffers(self.handle);
        }
        Ok(())
    }

    pub fn read_frame(&mut self) -> Result<(i32, String), String> {
        let mut header = [0u8; 8];
        self.read_exact(&mut header)?;
        let op = i32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = i32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if !(0..=1_048_576).contains(&len) {
            return Err(format!("Invalid IPC frame length: {}", len));
        }
        let mut body = vec![0u8; len as usize];
        self.read_exact(&mut body)?;
        Ok((op, String::from_utf8_lossy(&body).into_owned()))
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String> {
        let mut offset = 0usize;
        while offset < buf.len() {
            let mut n: DWORD = 0;
            let ok = unsafe {
                ReadFile(
                    self.handle,
                    buf[offset..].as_mut_ptr() as *mut c_void,
                    (buf.len() - offset) as DWORD,
                    &mut n,
                    ptr::null_mut(),
                )
            };
            if ok == 0 || n == 0 {
                return Err("Pipe closed while reading".to_string());
            }
            offset += n as usize;
        }
        Ok(())
    }

    pub fn set_activity(
        &mut self,
        pid: u32,
        details: &str,
        state: Option<&str>,
        large_image: &str,
        start_unix: u64,
        nonce: &str,
    ) -> Result<String, String> {
        let state_part = match state {
            Some(s) if !s.is_empty() => format!(",\"state\":\"{}\"", json_escape(s)),
            _ => String::new(),
        };
        let payload = format!(
            "{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{},\"activity\":{{\"details\":\"{}\"{},\"timestamps\":{{\"start\":{}}},\"assets\":{{\"large_image\":\"{}\",\"large_text\":\"Google Antigravity\"}},\"instance\":false}}}},\"nonce\":\"{}\"}}",
            pid,
            json_escape(details),
            state_part,
            start_unix,
            json_escape(large_image),
            json_escape(nonce)
        );
        self.send_frame(1, &payload)?;
        let (_op, resp) = self.read_frame()?;
        Ok(resp)
    }
}

impl Drop for DiscordPipe {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.handle);
            }
            self.handle = ptr::null_mut();
        }
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}
