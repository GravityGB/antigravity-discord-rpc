use crate::win32::*;
use crate::{AppShared, TrayCommand};
use std::ffi::c_void;
use std::ptr;
use std::sync::{Arc, OnceLock};

pub const WM_TRAYICON: UINT = WM_APP + 1;
pub const WM_REFRESH_UI: UINT = WM_APP + 2;

const TRAY_ICON_ID: UINT = 1001;
const PANEL_W: i32 = 348;
const PANEL_H: i32 = 412;

const CMD_OPEN_PANEL: usize = 2001;
const CMD_TOGGLE_RPC: usize = 2002;
const CMD_SHOW_PROJ: usize = 2003;
const CMD_SHOW_CONV: usize = 2004;
const CMD_STARTUP: usize = 2005;
const CMD_OPEN_LOG: usize = 2006;
const CMD_EXIT: usize = 2007;

// Hitboxes matching C# ControlPanelForm
const RC_CLOSE: RECT = RECT::new(308, 11, 28, 28);
const RC_POWER: RECT = RECT::new(16, 152, 316, 38);
const RC_CHK_PROJ: RECT = RECT::new(30, 232, 286, 24);
const RC_CHK_CONV: RECT = RECT::new(30, 274, 286, 24);
const RC_CHK_STARTUP: RECT = RECT::new(30, 334, 286, 24);
const RC_BTN_LOG: RECT = RECT::new(16, 374, 96, 28);
const RC_BTN_HIDE: RECT = RECT::new(122, 374, 96, 28);
const RC_BTN_EXIT: RECT = RECT::new(228, 374, 104, 28);

#[derive(Clone, Copy, PartialEq, Eq)]
enum HoverTarget {
    None,
    Close,
    Power,
    ChkProj,
    ChkConv,
    ChkStartup,
    BtnLog,
    BtnHide,
    BtnExit,
}

struct UiContext {
    shared: Arc<AppShared>,
    tray_hwnd: HWND,
    panel_hwnd: HWND,
    icon_on: HICON,
    icon_off: HICON,
    hover: HoverTarget,
    tracking_mouse: bool,
    font_title: HFONT,
    font_badge: HFONT,
    font_small_bold: HFONT,
    font_card_title: HFONT,
    font_body: HFONT,
    font_hint: HFONT,
    font_btn: HFONT,
}

// Single-threaded UI state accessed only on the Win32 UI thread
static UI_CTX: OnceLock<usize> = OnceLock::new();

unsafe fn get_ui_ctx() -> Option<&'static mut UiContext> {
    UI_CTX.get().map(|&p| &mut *(p as *mut UiContext))
}

pub fn run_ui_loop(shared: Arc<AppShared>) {
    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let icon_on = create_tray_icon(true);
        let icon_off = create_tray_icon(false);

        let tray_class = to_wide("AntigravityRPCTrayWindowRust");
        let panel_class = to_wide("AntigravityRPCPanelWindowRust");

        let wc_tray = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon_on,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: tray_class.as_ptr(),
            hIconSm: icon_on,
        };
        RegisterClassExW(&wc_tray);

        let wc_panel = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(panel_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon_on,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: panel_class.as_ptr(),
            hIconSm: icon_on,
        };
        RegisterClassExW(&wc_panel);

        let title_w = to_wide("Antigravity Discord RPC");
        let tray_hwnd = CreateWindowExW(
            0,
            tray_class.as_ptr(),
            title_w.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );

        let panel_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            panel_class.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            0,
            0,
            PANEL_W,
            PANEL_H,
            tray_hwnd,
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );

        shared.set_ui_hwnd(tray_hwnd as usize);

        let segoe = to_wide("Segoe UI");
        let ctx = Box::new(UiContext {
            shared: Arc::clone(&shared),
            tray_hwnd,
            panel_hwnd,
            icon_on,
            icon_off,
            hover: HoverTarget::None,
            tracking_mouse: false,
            font_title: make_font(&segoe, -15, FW_BOLD),
            font_badge: make_font(&segoe, -11, FW_BOLD),
            font_small_bold: make_font(&segoe, -10, FW_BOLD),
            font_card_title: make_font(&segoe, -13, FW_BOLD),
            font_body: make_font(&segoe, -12, FW_SEMIBOLD),
            font_hint: make_font(&segoe, -10, FW_NORMAL),
            font_btn: make_font(&segoe, -12, FW_BOLD),
        });
        let raw_ptr = Box::into_raw(ctx) as usize;
        let _ = UI_CTX.set(raw_ptr);

        add_tray_icon(tray_hwnd, icon_on, "Antigravity Discord RPC");
        refresh_tray_and_panel();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Cleanup
        remove_tray_icon(tray_hwnd);
        if let Some(c) = get_ui_ctx() {
            DeleteObject(c.font_title);
            DeleteObject(c.font_badge);
            DeleteObject(c.font_small_bold);
            DeleteObject(c.font_card_title);
            DeleteObject(c.font_body);
            DeleteObject(c.font_hint);
            DeleteObject(c.font_btn);
            DestroyIcon(c.icon_on);
            DestroyIcon(c.icon_off);
        }
    }
}

unsafe fn make_font(face: &[u16], height: i32, weight: i32) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        DEFAULT_PITCH,
        face.as_ptr(),
    )
}

unsafe fn add_tray_icon(hwnd: HWND, icon: HICON, tip: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = icon;
    copy_wide_fixed(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn modify_tray_icon(hwnd: HWND, icon: HICON, tip: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = icon;
    copy_wide_fixed(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn copy_wide_fixed(dst: &mut [u16], src: &str) {
    dst.fill(0);
    for (i, u) in src.encode_utf16().take(dst.len().saturating_sub(1)).enumerate() {
        dst[i] = u;
    }
}

unsafe fn refresh_tray_and_panel() {
    let Some(ctx) = get_ui_ctx() else {
        return;
    };
    let snap = ctx.shared.snapshot();
    let icon = if snap.rpc_enabled {
        ctx.icon_on
    } else {
        ctx.icon_off
    };
    let tip = if snap.rpc_enabled {
        format!(
            "Antigravity RPC (ON)\n{}",
            crate::detector::truncate(&snap.last_details, 38)
        )
    } else {
        "Antigravity RPC (OFF)".to_string()
    };
    modify_tray_icon(ctx.tray_hwnd, icon, &tip);
    if IsWindowVisible(ctx.panel_hwnd) != 0 {
        InvalidateRect(ctx.panel_hwnd, ptr::null(), 0);
    }
}

unsafe fn toggle_panel(force_show: bool) {
    let Some(ctx) = get_ui_ctx() else {
        return;
    };
    let visible = IsWindowVisible(ctx.panel_hwnd) != 0;
    if visible && !force_show {
        ShowWindow(ctx.panel_hwnd, SW_HIDE);
    } else {
        let mut wa = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut wa as *mut RECT) as *mut c_void, 0);
        let x = wa.right - PANEL_W - 12;
        let y = wa.bottom - PANEL_H - 12;
        SetWindowPos(
            ctx.panel_hwnd,
            HWND_TOPMOST,
            x,
            y,
            PANEL_W,
            PANEL_H,
            0,
        );
        ShowWindow(ctx.panel_hwnd, SW_SHOW);
        SetForegroundWindow(ctx.panel_hwnd);
        InvalidateRect(ctx.panel_hwnd, ptr::null(), 0);
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let Some(ctx) = get_ui_ctx() else {
        return;
    };
    let snap = ctx.shared.snapshot();
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }

    let status_txt = if snap.rpc_enabled {
        "Antigravity RPC: ON"
    } else {
        "Antigravity RPC: OFF"
    };
    let activity_txt = if snap.last_state.is_empty() {
        crate::detector::truncate(&snap.last_details, 48)
    } else {
        crate::detector::truncate(&format!("{} \u{2014} {}", snap.last_details, snap.last_state), 48)
    };
    let toggle_txt = if snap.rpc_enabled {
        "Turn RPC Off"
    } else {
        "Turn RPC On"
    };

    append_menu(menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, status_txt);
    append_menu(menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, &activity_txt);
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    append_menu(menu, MF_STRING, CMD_OPEN_PANEL, "Open Control Panel");
    SetMenuDefaultItem(menu, CMD_OPEN_PANEL as UINT, 0);
    append_menu(menu, MF_STRING, CMD_TOGGLE_RPC, toggle_txt);
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    append_menu(
        menu,
        MF_STRING | if snap.show_project { MF_CHECKED } else { 0 },
        CMD_SHOW_PROJ,
        "Show Project Name",
    );
    append_menu(
        menu,
        MF_STRING | if snap.show_conv { MF_CHECKED } else { 0 },
        CMD_SHOW_CONV,
        "Show Conversation Name",
    );
    append_menu(
        menu,
        MF_STRING | if snap.startup_enabled { MF_CHECKED } else { 0 },
        CMD_STARTUP,
        "Start with Windows",
    );
    append_menu(menu, MF_STRING, CMD_OPEN_LOG, "Open Log");
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    append_menu(menu, MF_STRING, CMD_EXIT, "Exit");

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, ptr::null());
    DestroyMenu(menu);
}

unsafe fn append_menu(menu: HMENU, flags: UINT, id: usize, text: &str) {
    let w = to_wide(text);
    AppendMenuW(menu, flags, id, w.as_ptr());
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAYICON => {
            let ev = (lparam & 0xFFFF) as UINT;
            if ev == WM_LBUTTONUP {
                toggle_panel(false);
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd);
            }
            0
        }
        WM_REFRESH_UI => {
            refresh_tray_and_panel();
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            if let Some(ctx) = get_ui_ctx() {
                match cmd {
                    CMD_OPEN_PANEL => toggle_panel(true),
                    CMD_TOGGLE_RPC => {
                        ctx.shared.handle_command(TrayCommand::ToggleRpc);
                        refresh_tray_and_panel();
                    }
                    CMD_SHOW_PROJ => {
                        ctx.shared.handle_command(TrayCommand::ToggleShowProject);
                        refresh_tray_and_panel();
                    }
                    CMD_SHOW_CONV => {
                        ctx.shared.handle_command(TrayCommand::ToggleShowConv);
                        refresh_tray_and_panel();
                    }
                    CMD_STARTUP => {
                        ctx.shared.handle_command(TrayCommand::ToggleStartup);
                        refresh_tray_and_panel();
                    }
                    CMD_OPEN_LOG => ctx.shared.handle_command(TrayCommand::OpenLog),
                    CMD_EXIT => {
                        ctx.shared.handle_command(TrayCommand::Exit);
                        DestroyWindow(ctx.panel_hwnd);
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn hit_test(x: i32, y: i32) -> HoverTarget {
    if RC_CLOSE.contains(x, y) {
        HoverTarget::Close
    } else if RC_POWER.contains(x, y) {
        HoverTarget::Power
    } else if RC_CHK_PROJ.contains(x, y) {
        HoverTarget::ChkProj
    } else if RC_CHK_CONV.contains(x, y) {
        HoverTarget::ChkConv
    } else if RC_CHK_STARTUP.contains(x, y) {
        HoverTarget::ChkStartup
    } else if RC_BTN_LOG.contains(x, y) {
        HoverTarget::BtnLog
    } else if RC_BTN_HIDE.contains(x, y) {
        HoverTarget::BtnHide
    } else if RC_BTN_EXIT.contains(x, y) {
        HoverTarget::BtnExit
    } else {
        HoverTarget::None
    }
}

unsafe extern "system" fn panel_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            if let Some(ctx) = get_ui_ctx() {
                if !ctx.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let target = hit_test(x, y);
                if target != ctx.hover {
                    ctx.hover = target;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(ctx) = get_ui_ctx() {
                ctx.tracking_mouse = false;
                if ctx.hover != HoverTarget::None {
                    ctx.hover = HoverTarget::None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            if let Some(ctx) = get_ui_ctx() {
                let cursor = if ctx.hover != HoverTarget::None {
                    LoadCursorW(ptr::null_mut(), IDC_HAND)
                } else {
                    LoadCursorW(ptr::null_mut(), IDC_ARROW)
                };
                SetCursor(cursor);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            if let Some(ctx) = get_ui_ctx() {
                match hit_test(x, y) {
                    HoverTarget::Close | HoverTarget::BtnHide => {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                    HoverTarget::Power => {
                        ctx.shared.handle_command(TrayCommand::ToggleRpc);
                        refresh_tray_and_panel();
                    }
                    HoverTarget::ChkProj => {
                        ctx.shared.handle_command(TrayCommand::ToggleShowProject);
                        refresh_tray_and_panel();
                    }
                    HoverTarget::ChkConv => {
                        ctx.shared.handle_command(TrayCommand::ToggleShowConv);
                        refresh_tray_and_panel();
                    }
                    HoverTarget::ChkStartup => {
                        ctx.shared.handle_command(TrayCommand::ToggleStartup);
                        refresh_tray_and_panel();
                    }
                    HoverTarget::BtnLog => {
                        ctx.shared.handle_command(TrayCommand::OpenLog);
                    }
                    HoverTarget::BtnExit => {
                        ctx.shared.handle_command(TrayCommand::Exit);
                        DestroyWindow(hwnd);
                        DestroyWindow(ctx.tray_hwnd);
                    }
                    HoverTarget::None => {}
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ctx) = get_ui_ctx() {
                paint_panel(ctx, hwnd, hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_panel(ctx: &UiContext, hwnd: HWND, hdc: HDC) {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let w = client.right - client.left;
    let h = client.bottom - client.top;

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp);
    SetBkMode(mem_dc, TRANSPARENT);

    let snap = ctx.shared.snapshot();

    // Main background + outer border
    fill_rect_border(mem_dc, RECT::new(0, 0, w, h), rgb(11, 18, 32), rgb(56, 120, 168));

    // Header
    fill_solid(mem_dc, RECT::new(1, 1, w - 2, 52), rgb(15, 24, 42));
    draw_text(
        mem_dc,
        ctx.font_title,
        rgb(236, 245, 255),
        RECT::new(16, 14, 196, 24),
        "Antigravity Discord RPC",
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let (badge_text, badge_color) = if snap.rpc_enabled {
        ("\u{25CF} ACTIVE", rgb(74, 222, 156))
    } else {
        ("\u{25CF} PAUSED", rgb(244, 122, 138))
    };
    draw_text(
        mem_dc,
        ctx.font_badge,
        badge_color,
        RECT::new(212, 16, 88, 20),
        badge_text,
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );

    if ctx.hover == HoverTarget::Close {
        fill_solid(mem_dc, RC_CLOSE, rgb(30, 46, 74));
    }
    draw_text(
        mem_dc,
        ctx.font_btn,
        rgb(148, 172, 198),
        RC_CLOSE,
        "\u{2715}",
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Status Preview Card
    fill_rect_border(mem_dc, RECT::new(16, 66, 316, 74), rgb(17, 28, 46), rgb(34, 54, 82));
    draw_text(
        mem_dc,
        ctx.font_small_bold,
        rgb(100, 140, 175),
        RECT::new(28, 75, 290, 15),
        "CURRENT DISCORD STATUS",
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let line1 = if snap.last_details.is_empty() {
        "Waiting..."
    } else {
        &snap.last_details
    };
    draw_text(
        mem_dc,
        ctx.font_card_title,
        rgb(232, 244, 255),
        RECT::new(28, 93, 292, 20),
        line1,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        mem_dc,
        ctx.font_body,
        rgb(132, 185, 215),
        RECT::new(28, 113, 292, 18),
        &snap.last_state,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Main Power Toggle Button
    let (pwr_bg, pwr_fg, pwr_border, pwr_text) = if snap.rpc_enabled {
        let bg = if ctx.hover == HoverTarget::Power {
            rgb(28, 68, 90)
        } else {
            rgb(22, 54, 72)
        };
        (bg, rgb(126, 232, 242), rgb(56, 160, 190), "Turn RPC Off")
    } else {
        let bg = if ctx.hover == HoverTarget::Power {
            rgb(28, 82, 64)
        } else {
            rgb(22, 66, 52)
        };
        (bg, rgb(110, 238, 180), rgb(62, 178, 132), "Turn RPC On")
    };
    fill_rect_border(mem_dc, RC_POWER, pwr_bg, pwr_border);
    draw_text(
        mem_dc,
        ctx.font_btn,
        pwr_fg,
        RC_POWER,
        pwr_text,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Privacy Card
    fill_rect_border(mem_dc, RECT::new(16, 202, 316, 114), rgb(17, 28, 46), rgb(34, 54, 82));
    draw_text(
        mem_dc,
        ctx.font_small_bold,
        rgb(100, 140, 175),
        RECT::new(28, 212, 290, 15),
        "PRIVACY OPTIONS",
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    draw_checkbox(
        mem_dc,
        ctx.font_body,
        RC_CHK_PROJ,
        snap.show_project,
        ctx.hover == HoverTarget::ChkProj,
        "Show Project Name",
    );
    draw_text(
        mem_dc,
        ctx.font_hint,
        rgb(124, 150, 176),
        RECT::new(47, 255, 276, 16),
        "Off (Private) hides project name as \"Working on a project\"",
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    draw_checkbox(
        mem_dc,
        ctx.font_body,
        RC_CHK_CONV,
        snap.show_conv,
        ctx.hover == HoverTarget::ChkConv,
        "Show Conversation Name",
    );
    draw_text(
        mem_dc,
        ctx.font_hint,
        rgb(124, 150, 176),
        RECT::new(47, 297, 276, 16),
        "Off (Private) hides your chat / conversation title",
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Startup Card
    fill_rect_border(mem_dc, RECT::new(16, 326, 316, 38), rgb(17, 28, 46), rgb(34, 54, 82));
    draw_checkbox(
        mem_dc,
        ctx.font_body,
        RC_CHK_STARTUP,
        snap.startup_enabled,
        ctx.hover == HoverTarget::ChkStartup,
        "Start with Windows",
    );

    // Footer buttons
    let log_bg = if ctx.hover == HoverTarget::BtnLog {
        rgb(32, 48, 76)
    } else {
        rgb(22, 34, 54)
    };
    fill_rect_border(mem_dc, RC_BTN_LOG, log_bg, rgb(38, 58, 86));
    draw_text(
        mem_dc,
        ctx.font_btn,
        rgb(184, 210, 232),
        RC_BTN_LOG,
        "Open Log",
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let hide_bg = if ctx.hover == HoverTarget::BtnHide {
        rgb(32, 48, 76)
    } else {
        rgb(22, 34, 54)
    };
    fill_rect_border(mem_dc, RC_BTN_HIDE, hide_bg, rgb(38, 58, 86));
    draw_text(
        mem_dc,
        ctx.font_btn,
        rgb(184, 210, 232),
        RC_BTN_HIDE,
        "Hide",
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let exit_bg = if ctx.hover == HoverTarget::BtnExit {
        rgb(78, 30, 44)
    } else {
        rgb(56, 24, 34)
    };
    fill_rect_border(mem_dc, RC_BTN_EXIT, exit_bg, rgb(92, 44, 58));
    draw_text(
        mem_dc,
        ctx.font_btn,
        rgb(248, 150, 162),
        RC_BTN_EXIT,
        "Quit RPC",
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);
}

unsafe fn fill_solid(hdc: HDC, rc: RECT, color: COLORREF) {
    let br = CreateSolidBrush(color);
    FillRect(hdc, &rc, br);
    DeleteObject(br);
}

unsafe fn fill_rect_border(hdc: HDC, rc: RECT, bg: COLORREF, border: COLORREF) {
    let br = CreateSolidBrush(bg);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_br = SelectObject(hdc, br);
    let old_pen = SelectObject(hdc, pen);
    Rectangle(hdc, rc.left, rc.top, rc.right, rc.bottom);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_checkbox(
    hdc: HDC,
    font: HFONT,
    rc: RECT,
    checked: bool,
    hovered: bool,
    label: &str,
) {
    let box_rc = RECT::new(rc.left, rc.top + 4, 15, 15);
    let bg = if checked {
        rgb(40, 148, 178)
    } else if hovered {
        rgb(28, 44, 70)
    } else {
        rgb(15, 24, 42)
    };
    let border = if checked || hovered {
        rgb(86, 206, 232)
    } else {
        rgb(64, 92, 128)
    };
    fill_rect_border(hdc, box_rc, bg, border);

    if checked {
        let pen = CreatePen(PS_SOLID, 2, rgb(240, 250, 255));
        let old = SelectObject(hdc, pen);
        MoveToEx(hdc, box_rc.left + 3, box_rc.top + 7, ptr::null_mut());
        LineTo(hdc, box_rc.left + 6, box_rc.top + 11);
        LineTo(hdc, box_rc.left + 12, box_rc.top + 4);
        SelectObject(hdc, old);
        DeleteObject(pen);
    }

    let text_rc = RECT::new(rc.left + 22, rc.top, (rc.right - rc.left) - 22, rc.bottom - rc.top);
    draw_text(
        hdc,
        font,
        rgb(228, 240, 252),
        text_rc,
        label,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn draw_text(
    hdc: HDC,
    font: HFONT,
    color: COLORREF,
    mut rc: RECT,
    text: &str,
    flags: UINT,
) {
    let old = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let w = to_wide(text);
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old);
}

// Programmatic 32x32 supersampled RGBA tray icon matching the C# Antigravity icon
unsafe fn create_tray_icon(active: bool) -> HICON {
    let bg_col = if active { (14.0, 24.0, 38.0) } else { (46.0, 50.0, 56.0) };
    let ring_col = if active { (69.0, 201.0, 214.0) } else { (120.0, 126.0, 134.0) };
    let arch_col = if active { (96.0, 224.0, 245.0) } else { (165.0, 170.0, 176.0) };
    let dot_col = if active { (74.0, 222.0, 156.0) } else { (244.0, 122.0, 138.0) };

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as DWORD;
    bmi.bmiHeader.biWidth = 32;
    bmi.bmiHeader.biHeight = -32; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut c_void = ptr::null_mut();
    let screen_dc = GetDC(ptr::null_mut());
    let color_bmp = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    ReleaseDC(ptr::null_mut(), screen_dc);

    if !color_bmp.is_null() && !bits.is_null() {
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, 32 * 32 * 4);
        for py in 0..32 {
            for px in 0..32 {
                let mut acc_r = 0.0f32;
                let mut acc_g = 0.0f32;
                let mut acc_b = 0.0f32;
                let mut acc_a = 0.0f32;

                // 4x4 supersampling for smooth anti-aliasing
                for sy in 0..4 {
                    for sx in 0..4 {
                        let x = px as f32 + (sx as f32 + 0.5) * 0.25;
                        let y = py as f32 + (sy as f32 + 0.5) * 0.25;

                        let dx = x - 16.0;
                        let dy = y - 16.0;
                        let dist = (dx * dx + dy * dy).sqrt();

                        let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                        if dist <= 15.0 {
                            col = (bg_col.0, bg_col.1, bg_col.2, 1.0);
                        }
                        if (dist - 14.0).abs() <= 1.15 {
                            col = (ring_col.0, ring_col.1, ring_col.2, 1.0);
                        }

                        // "A" arch from (9.5, 23) -> (16, 8.5) -> (22.5, 23)
                        let d1 = dist_seg(x, y, 9.5, 23.0, 16.0, 8.5);
                        let d2 = dist_seg(x, y, 16.0, 8.5, 22.5, 23.0);
                        if d1.min(d2) <= 1.75 {
                            col = (arch_col.0, arch_col.1, arch_col.2, 1.0);
                        }

                        // Status dot centered at (26, 26), radius 4.0
                        let ddx = x - 26.0;
                        let ddy = y - 26.0;
                        if (ddx * ddx + ddy * ddy).sqrt() <= 4.0 {
                            col = (dot_col.0, dot_col.1, dot_col.2, 1.0);
                        }

                        acc_r += col.0 * col.3;
                        acc_g += col.1 * col.3;
                        acc_b += col.2 * col.3;
                        acc_a += col.3;
                    }
                }

                let a = acc_a / 16.0;
                let idx = (py * 32 + px) * 4;
                if a > 0.001 {
                    let r = (acc_r / acc_a).clamp(0.0, 255.0) as u8;
                    let g = (acc_g / acc_a).clamp(0.0, 255.0) as u8;
                    let b = (acc_b / acc_a).clamp(0.0, 255.0) as u8;
                    let alpha = (a * 255.0).clamp(0.0, 255.0) as u8;
                    pixels[idx] = b;
                    pixels[idx + 1] = g;
                    pixels[idx + 2] = r;
                    pixels[idx + 3] = alpha;
                } else {
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 0;
                }
            }
        }
    }

    let mask_bmp = CreateBitmap(32, 32, 1, 1, ptr::null());
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(color_bmp);
    DeleteObject(mask_bmp);
    hicon
}

fn dist_seg(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let wx = px - x1;
    let wy = py - y1;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 0.0 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = x1 + t * vx;
    let cy = y1 + t * vy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}
